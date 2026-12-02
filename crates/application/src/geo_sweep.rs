//! Library-wide, resumable GPS preflight. Persistence stays behind the geo repository.
use crate::{
    domain::tags::LibraryFile,
    media_geo::{Position, Repository},
    work_priority::WorkPriority,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};
const PHOTO_BATCH_SIZE: usize = 10_000;

#[derive(Clone, Default, Debug)]
pub struct Progress {
    pub checked: usize,
    pub total: usize,
    pub available: usize,
    pub missing: usize,
    /// Coordinate inspection failures; available + missing + failed == checked.
    pub failed: usize,
    pub location_failed: usize,
    pub data_warning: Option<String>,
    pub current: Option<LibraryFile>,
    /// Bounded recent failures; the total failure count remains exact.
    pub errors: Vec<(LibraryFile, String)>,
    pub(crate) dataset: Option<String>,
}
struct Worker {
    cancel: Arc<AtomicBool>,
    handle: thread::JoinHandle<(Progress, Result<(), String>)>,
    requested_dataset: Option<String>,
    receiver: mpsc::Receiver<Progress>,
    generation: u64,
}
pub struct Session {
    repository: Arc<dyn Repository>,
    priority: Arc<WorkPriority>,
    root: Option<PathBuf>,
    photos: Arc<[LibraryFile]>,
    generation: u64,
    worker: Option<Worker>,
    progress: Progress,
    complete: bool,
    requested_dataset: Option<String>,
    retry_invalid: bool,
    error: String,
    places: Option<(
        Arc<dyn crate::geodata::Store>,
        Arc<dyn crate::geodata::PlaceIndex>,
    )>,
}
impl Session {
    pub fn new(repository: Arc<dyn Repository>, priority: Arc<WorkPriority>) -> Self {
        Self {
            repository,
            priority,
            root: None,
            photos: Arc::default(),
            generation: 0,
            worker: None,
            progress: Progress::default(),
            complete: false,
            requested_dataset: None,
            retry_invalid: false,
            error: String::new(),
            places: None,
        }
    }
    pub fn with_places(
        mut self,
        store: Arc<dyn crate::geodata::Store>,
        index: Arc<dyn crate::geodata::PlaceIndex>,
    ) -> Self {
        self.places = Some((store, index));
        self
    }
    pub fn reset(&mut self) {
        if let Some(worker) = &self.worker {
            worker.cancel.store(true, Ordering::Relaxed);
        }
        self.generation = self.generation.wrapping_add(1);
        self.root = None;
        self.photos = Arc::default();
        self.retry_invalid = false;
        self.progress = Progress::default();
        self.complete = false;
        self.error.clear();
    }
    /// Called when the complete library inventory changes, never for view filters.
    pub fn sync(&mut self, root: &Path, mut photos: Vec<LibraryFile>) {
        photos.sort();
        photos.dedup();
        self.sync_prepared(root, photos);
    }
    /// Accepts the sorted, unique photo list produced by the inventory preparation worker.
    pub fn sync_prepared(&mut self, root: &Path, photos: Vec<LibraryFile>) {
        if self.root.as_deref() == Some(root) && self.photos.as_ref() == photos {
            return;
        }
        self.reset();
        self.root = Some(root.to_owned());
        self.progress.total = photos.len();
        self.photos = photos.into();
    }
    pub fn retry(&mut self) {
        if let Some(worker) = &self.worker {
            worker.cancel.store(true, Ordering::Relaxed);
        }
        self.generation = self.generation.wrapping_add(1);
        if self.error.is_empty() {
            self.retry_invalid = self.progress.failed > 0;
            self.progress = Progress {
                total: self.photos.len(),
                ..Progress::default()
            };
        }
        self.complete = false;
        self.error.clear();
    }
    /// Settings refresh can briefly have no dataset. Only a ready, different dataset
    /// invalidates completed work, and an active sweep can finish its current generation.
    pub fn dataset_ready(&mut self, hash: &str) {
        if self.requested_dataset.as_deref() == Some(hash) {
            return;
        }
        self.requested_dataset = Some(hash.into());
        if self.complete && self.progress.dataset.as_deref() != Some(hash) {
            self.retry();
        }
    }
    pub fn error(&self) -> &str {
        &self.error
    }
    pub fn complete(&self) -> bool {
        self.complete
    }
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }
    pub fn progress(&self) -> &Progress {
        &self.progress
    }
    /// Pause at a committed batch. The worker's final value is independent of UI progress events.
    pub fn poll(&mut self, allowed: bool) {
        if let Some(worker) = &self.worker {
            if !allowed {
                worker.cancel.store(true, Ordering::Relaxed);
            }
            for progress in worker.receiver.try_iter() {
                if worker.generation == self.generation {
                    self.progress = progress;
                }
            }
            if !worker.handle.is_finished() {
                return;
            }
            let worker = self.worker.take().unwrap();
            let result = worker.handle.join();
            if worker.generation == self.generation {
                match result {
                    Ok((progress, result)) => {
                        self.progress = progress;
                        self.progress.current = None;
                        match result {
                            Ok(())
                                if self.requested_dataset != worker.requested_dataset
                                    && self.progress.dataset != self.requested_dataset =>
                            {
                                self.retry()
                            }
                            Ok(()) => self.complete = true,
                            Err(_) if worker.cancel.load(Ordering::Relaxed) => {}
                            Err(error) => self.error = error,
                        }
                    }
                    Err(_) => {
                        self.error = "GPS-Prüfung unerwartet beendet; Dateien erneut prüfen".into()
                    }
                }
            }
        }
        if !allowed || self.complete || self.root.is_none() || !self.error.is_empty() {
            return;
        }
        let root = self.root.clone().unwrap();
        let photos = self.photos.clone();
        let repo = self.repository.clone();
        let priority = self.priority.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let (sender, receiver) = mpsc::sync_channel(2);
        let places = self.places.clone();
        let mut progress = self.progress.clone();
        let retry_invalid = self.retry_invalid;
        let handle = thread::spawn(move || {
            let result = (|| {
                if !priority.wait_background(&stop) {
                    return Err("GPS-Prüfung unterbrochen".into());
                }
                if photos.is_empty() {
                    return Ok(());
                }
                let mut warning = None;
                let search = match places.as_ref() {
                    Some((store, index)) => match crate::photo_location::PreparedSearch::prepare(
                        store.as_ref(),
                        index.as_ref(),
                        &stop,
                    ) {
                        Ok(search) => search,
                        Err(error) if stop.load(Ordering::Relaxed) => return Err(error),
                        Err(error) => {
                            warning = Some(error.chars().take(2048).collect());
                            None
                        }
                    },
                    None => None,
                };
                let dataset = search.as_ref().map(|search| search.dataset().to_owned());
                if progress.dataset != dataset {
                    progress = Progress {
                        total: photos.len(),
                        dataset,
                        ..Progress::default()
                    };
                }
                progress.data_warning = warning;
                Sweep {
                    root: &root,
                    photos: &photos,
                    repository: repo.as_ref(),
                    priority: &priority,
                    search: search.as_ref(),
                    cached_only: false,
                    retry_invalid,
                    stop: &stop,
                }
                .run(&mut progress, |value| {
                    let _ = sender.try_send(value.clone());
                })
            })();
            (progress, result)
        });
        self.worker = Some(Worker {
            cancel,
            handle,
            receiver,
            generation: self.generation,
            requested_dataset: self.requested_dataset.clone(),
        });
    }
}

pub(crate) struct Sweep<'a> {
    pub root: &'a Path,
    pub photos: &'a [LibraryFile],
    pub repository: &'a dyn Repository,
    pub priority: &'a WorkPriority,
    pub search: Option<&'a crate::photo_location::PreparedSearch<'a>>,
    pub cached_only: bool,
    pub retry_invalid: bool,
    pub stop: &'a AtomicBool,
}

impl Sweep<'_> {
    pub(crate) fn run(
        &self,
        progress: &mut Progress,
        mut report: impl FnMut(&Progress),
    ) -> Result<(), String> {
        progress.total = self.photos.len();
        report(progress);
        for batch in self.photos[progress.checked..].chunks(PHOTO_BATCH_SIZE) {
            if !self.priority.wait_background(self.stop) {
                return Err("GPS-Prüfung unterbrochen".into());
            }
            let mut next = progress.clone();
            next.current = batch.first().cloned();
            report(&next);
            let positions = self.repository.positions_batch(
                self.root,
                batch,
                self.cached_only,
                self.retry_invalid,
                self.stop,
            )?;
            if positions.len() != batch.len() {
                return Err("GPS-Prüfung hat einen unvollständigen Batch geliefert".into());
            }
            let mut updates = Vec::new();
            for (photo, result) in batch.iter().zip(positions) {
                if self.stop.load(Ordering::Relaxed) {
                    return Err("GPS-Prüfung unterbrochen".into());
                }
                let error = match result {
                    Ok(Some(snapshot)) => {
                        match &snapshot.position {
                            Position::Present(_) => {
                                next.available += 1;
                                if let Some(search) = self.search {
                                    match search.update(photo, &snapshot, self.stop) {
                                    Ok(Some(update)) => updates.push(update),
                                    Ok(None) => {}
                                    Err(error) if crate::processing::maintenance::sqlite_contention(&error) => {
                                        return Err(format!("Ortsauflösung unterbrochen: {error}"));
                                    }
                                    Err(error) => {
                                        next.location_failed += 1;
                                        record_error(&mut next, photo.clone(), error);
                                    }
                                }
                                }
                                None
                            }
                            Position::Missing => {
                                next.missing += 1;
                                None
                            }
                            Position::Invalid(error) => Some(error.clone()),
                        }
                    }
                    Ok(None) => {
                        next.missing += 1;
                        None
                    }
                    Err(error) => Some(error),
                };
                if let Some(error) = error {
                    next.failed += 1;
                    record_error(&mut next, photo.clone(), error);
                }
            }
            if self.stop.load(Ordering::Relaxed) {
                return Err("GPS-Prüfung unterbrochen".into());
            }
            self.repository
                .save_places_batch(self.root, &updates, self.stop)?;
            next.checked += batch.len();
            *progress = next;
            report(progress);
        }
        Ok(())
    }
}
fn record_error(progress: &mut Progress, photo: LibraryFile, error: String) {
    if progress.errors.len() == 16 {
        progress.errors.remove(0);
    }
    progress
        .errors
        .push((photo, error.chars().take(2048).collect()));
}

impl Drop for Session {
    fn drop(&mut self) {
        self.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::geo::Coordinates,
        media_geo::{Fingerprint, ResolvedPlace, Snapshot},
    };
    use std::{
        sync::atomic::AtomicUsize,
        time::{Duration, Instant},
    };
    struct Repo {
        calls: AtomicUsize,
        block: AtomicBool,
        block_after: AtomicUsize,
        fail_commit: AtomicBool,
        active: AtomicUsize,
        peak: AtomicUsize,
    }
    impl Repository for Repo {
        fn inspect(
            &self,
            _: &Path,
            photo: &LibraryFile,
            stop: &AtomicBool,
        ) -> Result<Snapshot, String> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst);
            let active = self.active.fetch_add(1, Ordering::SeqCst) + 1;
            self.peak.fetch_max(active, Ordering::SeqCst);
            while (self.block.load(Ordering::Relaxed)
                || call >= self.block_after.load(Ordering::Relaxed))
                && !stop.load(Ordering::Relaxed)
            {
                thread::sleep(Duration::from_millis(1));
            }
            self.active.fetch_sub(1, Ordering::SeqCst);
            let position = if photo.as_str().contains("missing") {
                Position::Missing
            } else if photo.as_str().contains("invalid") {
                Position::Invalid("EXIF defekt".into())
            } else {
                Position::Present(Coordinates::new(0., 0.).unwrap())
            };
            Ok(Snapshot {
                fingerprint: Fingerprint {
                    bytes: 1,
                    modified: "1".into(),
                },
                position,
                resolved: None,
                place_dataset: None,
            })
        }
        fn save_places_batch(
            &self,
            _: &Path,
            _: &[crate::media_geo::PlaceUpdate],
            _: &AtomicBool,
        ) -> Result<(), String> {
            if self.fail_commit.load(Ordering::Relaxed)
                && self.calls.load(Ordering::Relaxed) >= 2 * PHOTO_BATCH_SIZE
            {
                Err("SQLite-Schreibfehler".into())
            } else {
                Ok(())
            }
        }
        fn save_place(
            &self,
            _: &Path,
            _: &LibraryFile,
            _: &Fingerprint,
            _: &ResolvedPlace,
            _: &AtomicBool,
        ) -> Result<(), String> {
            unreachable!()
        }
    }
    fn repo() -> Arc<Repo> {
        Arc::new(Repo {
            calls: AtomicUsize::new(0),
            block: AtomicBool::new(false),
            block_after: AtomicUsize::new(usize::MAX),
            fail_commit: AtomicBool::new(false),
            active: AtomicUsize::new(0),
            peak: AtomicUsize::new(0),
        })
    }
    fn file(name: &str) -> LibraryFile {
        LibraryFile::new(name.into()).unwrap()
    }
    fn until(session: &mut Session, test: impl Fn(&Session) -> bool) {
        let start = Instant::now();
        while !test(session) {
            assert!(start.elapsed() < Duration::from_secs(3));
            session.poll(true);
            thread::sleep(Duration::from_millis(1));
        }
    }
    #[test]
    fn all_photos_finish_including_missing_invalid_and_duplicates_without_repeated_work() {
        let repo = repo();
        let mut s = Session::new(repo.clone(), Arc::default());
        s.sync(
            Path::new("library"),
            vec![
                file("valid.jpg"),
                file("missing.jpg"),
                file("invalid.jpg"),
                file("valid.jpg"),
            ],
        );
        assert!(!s.complete());
        until(&mut s, |s| s.complete());
        assert_eq!(
            (
                s.progress.checked,
                s.progress.available,
                s.progress.missing,
                s.progress.failed
            ),
            (3, 1, 1, 1)
        );
        s.sync(
            Path::new("library"),
            vec![file("invalid.jpg"), file("missing.jpg"), file("valid.jpg")],
        );
        for _ in 0..5 {
            s.poll(true);
        }
        assert_eq!(repo.calls.load(Ordering::SeqCst), 3);
        s.retry();
        until(&mut s, |s| s.complete());
        assert_eq!(repo.calls.load(Ordering::SeqCst), 6);
    }
    #[test]
    fn pause_switch_and_audio_priority_never_spawn_overlapping_workers_or_accept_stale_results() {
        let repo = repo();
        repo.block.store(true, Ordering::Relaxed);
        let priority = Arc::new(WorkPriority::default());
        let mut s = Session::new(repo.clone(), priority.clone());
        s.sync(Path::new("first"), vec![file("invalid.jpg")]);
        s.poll(false);
        assert_eq!(repo.calls.load(Ordering::SeqCst), 0);
        s.poll(true);
        let start = Instant::now();
        while repo.calls.load(Ordering::SeqCst) == 0 {
            assert!(start.elapsed() < Duration::from_secs(2));
            thread::yield_now();
        }
        s.poll(false);
        s.sync(Path::new("second"), vec![file("valid.jpg")]);
        let audio = priority.audio();
        repo.block.store(false, Ordering::Relaxed);
        for _ in 0..20 {
            s.poll(true);
            thread::sleep(Duration::from_millis(1));
        }
        assert!(!s.complete());
        assert_eq!(repo.calls.load(Ordering::SeqCst), 1);
        drop(audio);
        until(&mut s, |s| s.complete());
        assert_eq!(s.progress.available, 1);
        assert_eq!(s.progress.failed, 0);
        assert_eq!(repo.peak.load(Ordering::SeqCst), 1);
    }
    #[test]
    fn pause_resumes_after_the_last_confirmed_batch_and_finishes_once() {
        let repo = repo();
        let mut session = Session::new(repo.clone(), Arc::default());
        let total = PHOTO_BATCH_SIZE + 4;
        let photos: Vec<_> = (0..total).map(|i| file(&format!("{i:05}.jpg"))).collect();
        session.sync(Path::new("library"), photos.clone());
        repo.block_after.store(PHOTO_BATCH_SIZE, Ordering::Relaxed);
        until(&mut session, |_| {
            repo.calls.load(Ordering::SeqCst) == PHOTO_BATCH_SIZE + 1
        });

        let deadline = Instant::now() + Duration::from_secs(3);
        while session.busy() {
            session.poll(false);
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
        assert_eq!(session.progress().checked, PHOTO_BATCH_SIZE);
        repo.block_after.store(usize::MAX, Ordering::Relaxed);
        until(&mut session, |s| s.complete());
        assert_eq!(session.progress().checked, photos.len());

        // Repeated UI polling and publication of the same inventory must do no work.
        session.sync(Path::new("library"), photos);
        for _ in 0..5 {
            session.poll(true);
        }
        assert_eq!(repo.calls.load(Ordering::SeqCst), total + 1);
    }

    #[test]
    fn failed_batch_stops_until_retry_and_does_not_repeat_committed_work() {
        let repo = repo();
        let mut session = Session::new(repo.clone(), Arc::default());
        session.sync(
            Path::new("library"),
            (0..2 * PHOTO_BATCH_SIZE)
                .map(|i| file(&format!("{i:05}.jpg")))
                .collect(),
        );
        repo.fail_commit.store(true, Ordering::Relaxed);
        until(&mut session, |s| !s.error().is_empty());
        assert_eq!(session.progress().checked, PHOTO_BATCH_SIZE);
        for _ in 0..5 {
            session.poll(true);
        }
        assert_eq!(repo.calls.load(Ordering::SeqCst), 2 * PHOTO_BATCH_SIZE);
        assert!(!session.complete());

        repo.fail_commit.store(false, Ordering::Relaxed);
        session.retry();
        until(&mut session, |s| s.complete());
        assert_eq!(repo.calls.load(Ordering::SeqCst), 3 * PHOTO_BATCH_SIZE);
    }

    #[test]
    fn late_pause_after_the_last_commit_does_not_discard_completion() {
        let repo = repo();
        let mut session = Session::new(repo.clone(), Arc::default());
        session.sync(Path::new("library"), vec![file("only.jpg")]);
        session.poll(true);
        let deadline = Instant::now() + Duration::from_secs(3);
        while !session.worker.as_ref().unwrap().handle.is_finished() {
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
        session.poll(false);
        assert!(session.complete());
        session.poll(true);
        assert_eq!(repo.calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn errors_are_bounded_and_empty_library_finishes() {
        let repo = repo();
        let mut s = Session::new(repo, Arc::default());
        s.sync(Path::new("empty"), vec![]);
        until(&mut s, |s| s.complete());
        s.sync(
            Path::new("many"),
            (0..50).map(|i| file(&format!("invalid{i}.jpg"))).collect(),
        );
        until(&mut s, |s| s.complete());
        assert_eq!(s.progress.failed, 50);
        assert_eq!(s.progress.errors.len(), 16);
    }
}
