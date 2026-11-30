//! Background preparation of transcription/GPS catalogs after a collection begins loading.
use super::*;
use crate::domain::tags::LibraryFile;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

const MEDIA_BATCH_SIZE: usize = 1024;
const MAX_BATCHES_PER_TICK: usize = 4;

#[derive(Clone, PartialEq, Eq)]
struct Target {
    root: PathBuf,
    comments: Vec<(LibraryFile, LibraryFile)>,
}
impl Target {
    fn new(root: &Path, comments: &CommentCatalog) -> Self {
        let mut links = comments
            .entries()
            .values()
            .map(|comment| (comment.audio().clone(), comment.photo().clone()))
            .collect::<Vec<_>>();
        links.sort();
        Self {
            root: root.into(),
            comments: links,
        }
    }
}

enum Command {
    Batch(Vec<Media>, usize),
    Finish(usize),
}

struct Worker {
    target: Target,
    cancel: Arc<AtomicBool>,
    handle: thread::JoinHandle<()>,
    commands: mpsc::SyncSender<Command>,
    result: mpsc::Receiver<Result<Inventory, String>>,
    progress: mpsc::Receiver<InventoryProgress>,
    submitted_items: usize,
    finish_submitted: bool,
    refresh_audio: bool,
}
impl Worker {
    fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Keeps worker generations, progress and the last published catalog for one library.
pub struct Revision {
    root: PathBuf,
    published_target: Option<Target>,
    published_items: usize,
    scan_in_progress: bool,
    worker: Option<Worker>,
    progress: InventoryProgress,
    error: Option<(Target, String)>,
}
impl Revision {
    fn new(root: &Path) -> Self {
        Self {
            root: root.into(),
            published_target: None,
            published_items: 0,
            scan_in_progress: false,
            worker: None,
            progress: InventoryProgress::default(),
            error: None,
        }
    }
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    pub fn pending(&self) -> bool {
        self.scan_in_progress || self.worker.is_some()
    }
    pub fn progress(&self) -> &InventoryProgress {
        &self.progress
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_ref().map(|(_, error)| error.as_str())
    }
}
impl Drop for Revision {
    fn drop(&mut self) {
        if let Some(worker) = &self.worker {
            worker.cancel();
        }
    }
}

pub struct InventorySync<'a> {
    pub previous: &'a mut Option<Revision>,
    pub audio: &'a mut crate::audio_library::Session,
    pub geo: &'a mut crate::geo_sweep::Session,
    pub queue: &'a mut QueueSession,
}
impl InventorySync<'_> {
    /// Feed bounded snapshots to a worker; publish only when a complete inventory is ready.
    pub fn sync(
        &mut self,
        root: &Path,
        items: &[Media],
        comments: &CommentCatalog,
        complete: bool,
    ) -> Result<bool, String> {
        if self
            .previous
            .as_ref()
            .is_none_or(|revision| revision.root != root)
        {
            if let Some(revision) = self.previous.take() {
                drop(revision);
            }
            self.queue.sync(root, Vec::new(), false);
            *self.previous = Some(Revision::new(root));
        }
        let target = Target::new(root, comments);
        let revision = self.previous.as_mut().unwrap();

        if !complete {
            if !revision.scan_in_progress {
                if let Some(worker) = &revision.worker {
                    worker.cancel();
                }
                self.queue.sync(root, Vec::new(), false);
                revision.scan_in_progress = true;
                revision.error = None;
                revision.progress = InventoryProgress::default();
            }
        } else if !revision.scan_in_progress
            && revision.published_target.as_ref() == Some(&target)
            && revision.published_items == items.len()
        {
            return Ok(true);
        }

        if revision
            .error
            .as_ref()
            .is_some_and(|(failed, _)| failed == &target)
        {
            return Err(revision.error.as_ref().unwrap().1.clone());
        }

        if let Some(worker) = &revision.worker {
            if worker.target != target
                || worker.submitted_items > items.len()
                || (!complete && worker.finish_submitted)
            {
                worker.cancel();
            }
            for progress in worker.progress.try_iter() {
                if worker.target == target {
                    revision.progress = progress;
                }
            }
            if !worker.handle.is_finished() {
                if !complete {
                    return Ok(false);
                }
                // A completed scan cannot publish work computed from a stale target. Wait for
                // the cancelled worker to exit before admitting the replacement generation.
                if worker.target != target || worker.cancel.load(Ordering::Relaxed) {
                    return Ok(false);
                }
            }
            if worker.handle.is_finished() {
                let worker = revision.worker.take().unwrap();
                let joined = worker.handle.join().is_ok();
                let cancelled = worker.cancel.load(Ordering::Relaxed);
                if worker.target == target && !cancelled && worker.finish_submitted {
                    let result = if joined {
                        worker.result.try_recv().unwrap_or_else(|_| {
                            Err("Bestandsabgleich ohne Ergebnis beendet".into())
                        })
                    } else {
                        Err("Bestandsabgleich unerwartet beendet".into())
                    };
                    match result {
                        Ok(inventory) => {
                            // Progress messages are intentionally lossy. Publish a definitive
                            // terminal value when the complete result is accepted so the UI can
                            // never retain the last intermediate count after the worker exits.
                            revision.progress = InventoryProgress {
                                checked: items.len(),
                                total: items.len(),
                                current: None,
                            };
                            if worker.refresh_audio {
                                self.audio.retry();
                            }
                            self.queue.sync(root, inventory.transcriptions, true);
                            self.geo.sync_prepared(root, inventory.photos);
                            revision.published_target = Some(target);
                            revision.published_items = items.len();
                            revision.scan_in_progress = false;
                            revision.error = None;
                            return Ok(true);
                        }
                        Err(error) => {
                            revision.error = Some((target, error.clone()));
                            revision.scan_in_progress = false;
                            return Err(error);
                        }
                    }
                }
            }
        }

        if revision.worker.is_none() {
            self.queue.sync(root, Vec::new(), false);
            let previous_complete = revision.published_target.is_some();
            let refresh_audio = previous_complete
                && (revision.scan_in_progress
                    || revision.published_target.as_ref() != Some(&target)
                    || revision.published_items != items.len());
            let cancel = Arc::new(AtomicBool::new(false));
            let worker_cancel = cancel.clone();
            let worker_target = target.clone();
            let comments = comments.clone();
            let (commands_tx, commands_rx) = mpsc::sync_channel(8);
            let (result_tx, result_rx) = mpsc::sync_channel(1);
            let (progress_tx, progress_rx) = mpsc::sync_channel(1);
            let handle = thread::spawn(move || {
                let mut photos = BTreeSet::new();
                let mut transcriptions = BTreeMap::new();
                let mut checked = 0;
                let result = loop {
                    if worker_cancel.load(Ordering::Relaxed) {
                        break Err("Bestandsabgleich abgebrochen".into());
                    }
                    match commands_rx.recv_timeout(std::time::Duration::from_millis(25)) {
                        Ok(Command::Batch(batch, total)) => {
                            let base = checked;
                            let prepared = inventory_reporting(
                                &worker_target.root,
                                &batch,
                                &comments,
                                &worker_cancel,
                                |mut p| {
                                    p.checked += base;
                                    p.total = total;
                                    let _ = progress_tx.try_send(p);
                                },
                            );
                            match prepared {
                                Ok(inventory) => {
                                    checked += batch.len();
                                    photos.extend(inventory.photos);
                                    transcriptions.extend(
                                        inventory
                                            .transcriptions
                                            .into_iter()
                                            .map(|candidate| (candidate.source.clone(), candidate)),
                                    );
                                    let _ = progress_tx.try_send(InventoryProgress {
                                        checked,
                                        total,
                                        current: batch.last().map(|m| m.path().to_owned()),
                                    });
                                }
                                Err(error) => break Err(error),
                            }
                        }
                        Ok(Command::Finish(total)) => {
                            if checked != total {
                                break Err("Unvollständiger Medienbestand für die Queue".into());
                            }
                            break Ok(Inventory {
                                photos: photos.into_iter().collect(),
                                transcriptions: transcriptions.into_values().collect(),
                            });
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            break Err("Bestandsabgleich ohne Abschluss beendet".into());
                        }
                    }
                };
                let _ = result_tx.send(result);
            });
            revision.progress = InventoryProgress {
                total: items.len(),
                ..InventoryProgress::default()
            };
            revision.error = None;
            revision.worker = Some(Worker {
                target: target.clone(),
                cancel,
                handle,
                commands: commands_tx,
                result: result_rx,
                progress: progress_rx,
                submitted_items: 0,
                finish_submitted: false,
                refresh_audio,
            });
        }

        let worker = revision.worker.as_mut().unwrap();
        if worker.target != target {
            worker.cancel();
            return Ok(false);
        }
        let mut sent = 0;
        while worker.submitted_items < items.len() && sent < MAX_BATCHES_PER_TICK {
            let start = worker.submitted_items;
            let end = start.saturating_add(MEDIA_BATCH_SIZE).min(items.len());
            let command = Command::Batch(items[start..end].to_vec(), items.len());
            match worker.commands.try_send(command) {
                Ok(()) => {
                    worker.submitted_items = end;
                    sent += 1;
                }
                Err(mpsc::TrySendError::Full(_)) => break,
                Err(mpsc::TrySendError::Disconnected(_)) => {
                    return Err("Bestandsabgleich-Worker ist nicht erreichbar".into());
                }
            }
        }
        if complete && worker.submitted_items == items.len() && !worker.finish_submitted {
            match worker.commands.try_send(Command::Finish(items.len())) {
                Ok(()) => worker.finish_submitted = true,
                Err(mpsc::TrySendError::Full(_)) => {}
                Err(mpsc::TrySendError::Disconnected(_)) => {
                    return Err("Bestandsabgleich-Worker ist nicht erreichbar".into());
                }
            }
        }
        Ok(false)
    }
}
