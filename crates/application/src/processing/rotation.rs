//! Recurring refreshes of an already opened library.
use crate::{
    application::Services,
    audio_library::{Progress, Stage},
    domain::tags::LibraryFile,
    runtime::{MaintenanceRunState, MaintenanceState, MaintenanceTask},
    transcription::queue::Journal,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
};

pub trait Store: Send + Sync {
    fn now(&self) -> String;
    fn load(&self, root: &Path) -> Result<(MaintenanceState, Option<Vec<u8>>), String>;
    fn save(
        &self,
        root: &Path,
        state: &MaintenanceState,
        expected: Option<&[u8]>,
    ) -> Result<Vec<u8>, String>;
}

pub struct Outcome {
    pub task: MaintenanceTask,
    pub result: Result<usize, String>,
    pub journal: Option<Journal>,
    pub collection: Option<crate::collection::Refresh>,
}

#[derive(Default)]
struct Status {
    task: Option<MaintenanceTask>,
    progress: Progress,
}

struct GeoCheckpoint {
    task: MaintenanceTask,
    photos: Vec<LibraryFile>,
    progress: crate::geo_sweep::Progress,
}

struct Finished {
    outcome: Result<Option<Outcome>, String>,
    checkpoint: Option<GeoCheckpoint>,
}

struct Worker {
    root: PathBuf,
    day: String,
    stale: bool,
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<Status>>,
    handle: JoinHandle<Finished>,
}

#[derive(Default)]
pub struct Rotation {
    worker: Option<Worker>,
    geo_checkpoint: Option<GeoCheckpoint>,
    checked: Option<(PathBuf, String)>,
    pub last: Option<Outcome>,
    pub error: Option<String>,
}

impl Rotation {
    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }

    pub fn status(&self) -> Option<(MaintenanceTask, Progress)> {
        let status = self.worker.as_ref()?.status.lock().ok()?;
        Some((status.task?, status.progress.clone()))
    }

    pub fn due(&self, root: &Path, store: &dyn Store) -> bool {
        self.checked
            .as_ref()
            .is_none_or(|(path, day)| path != root || !store.now().starts_with(day.as_str()))
    }

    pub fn reset(&mut self) {
        if let Some(worker) = &mut self.worker {
            worker.stale = true;
            worker.stop.store(true, Relaxed);
        }
        self.checked = None;
        self.geo_checkpoint = None;
        self.last = None;
        self.error = None;
    }

    pub fn shutdown(&mut self) {
        self.reset();
        if let Some(worker) = self.worker.take() {
            let _ = worker.handle.join();
        }
    }

    pub fn start(&mut self, root: &Path, services: &Services) {
        let Some(store) = services.maintenance_state.clone() else {
            return;
        };
        let now = store.now();
        let day = now[..10].to_owned();
        let stop = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new(Status::default()));
        let target = root.to_owned();
        let services = services.clone();
        let cancel = stop.clone();
        let report = status.clone();
        self.error = None;
        let mut checkpoint = self.geo_checkpoint.take();
        self.worker = Some(Worker {
            root: root.into(),
            day,
            stale: false,
            stop,
            status,
            handle: thread::spawn(move || {
                let outcome = run(store.as_ref(), &target, &now, &cancel, |task| {
                    report.lock().unwrap().task = Some(task);
                    refresh(
                        &services,
                        &target,
                        task,
                        &cancel,
                        &mut checkpoint,
                        &|progress| {
                            report.lock().unwrap().progress = progress;
                        },
                    )
                });
                Finished {
                    outcome,
                    checkpoint,
                }
            }),
        });
    }

    pub fn poll(&mut self, root: Option<&Path>, allowed: bool) -> Option<Outcome> {
        let worker = self.worker.as_ref()?;
        let current = !worker.stale && root == Some(worker.root.as_path());
        if !current || !allowed {
            worker.stop.store(true, Relaxed);
        }
        if !worker.handle.is_finished() {
            return None;
        }
        let worker = self.worker.take().unwrap();
        let cancelled = worker.stop.load(Relaxed);
        let Finished {
            outcome: result,
            checkpoint,
        } = worker.handle.join().unwrap_or_else(|_| Finished {
            outcome: Err("Tageswartung unerwartet beendet".into()),
            checkpoint: None,
        });
        if !current {
            return None;
        }
        if cancelled && matches!(result, Ok(None)) {
            self.geo_checkpoint = checkpoint;
        }
        if !cancelled || matches!(result, Ok(Some(_))) {
            self.checked = Some((worker.root, worker.day));
        }
        match result {
            Ok(outcome) => outcome,
            Err(error) => {
                self.error = Some(error);
                None
            }
        }
    }
}

impl Drop for Rotation {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run(
    store: &dyn Store,
    root: &Path,
    now: &str,
    stop: &AtomicBool,
    execute: impl FnOnce(MaintenanceTask) -> Outcome,
) -> Result<Option<Outcome>, String> {
    let (mut state, revision) = store.load(root)?;
    if stop.load(Relaxed) || !state.eligible_on_utc_day(now) {
        return Ok(None);
    }
    let task = state.next_task();
    let revision = if state.state == Some(MaintenanceRunState::Running) {
        revision.ok_or("Revision für laufende Tageswartung fehlt")?
    } else {
        state.begin(task, now.into());
        store.save(root, &state, revision.as_deref())?
    };
    if stop.load(Relaxed) {
        return Ok(None);
    }
    let outcome = execute(task);
    match outcome.result {
        Ok(count) => state.complete(store.now(), count as u64),
        Err(_) if stop.load(Relaxed) => return Ok(None),
        Err(_) => state.fail(store.now()),
    }
    // A published projection still needs to reach the live session if the final YAML write fails.
    let mut outcome = outcome;
    if let Err(error) = store.save(root, &state, Some(&revision)) {
        outcome.result = Err(error);
    }
    Ok(Some(outcome))
}

fn refresh(
    services: &Services,
    root: &Path,
    task: MaintenanceTask,
    stop: &AtomicBool,
    checkpoint: &mut Option<GeoCheckpoint>,
    report: &(dyn Fn(Progress) + Sync),
) -> Outcome {
    let mut outcome = Outcome {
        task,
        result: Ok(0),
        journal: None,
        collection: None,
    };
    outcome.result = (|| {
        use MaintenanceTask::*;
        let cancelled = || "Tageswartung abgebrochen".to_owned();
        if task == CollectionInventory {
            let mut media = Vec::new();
            let mut errors = 0;
            let mut checked = 0;
            let repo = services.repository.as_ref();
            let partitions = repo.partitions(root)?;
            let years = partitions.clone().unwrap_or_default();
            let mut scan = |partition: Option<&str>| {
                let mut inspected_in_partition = 0;
                let mut receive = |items: Vec<crate::domain::Media>, unreadable, inspected| {
                    media.extend(items);
                    errors += unreadable;
                    inspected_in_partition = inspected;
                    report(Progress {
                        checked: checked + inspected,
                        total: 0,
                        current: None,
                        phase: Default::default(),
                    });
                    services.work_priority.wait_background(stop)
                };
                let complete = match partition {
                    Some(partition) => {
                        repo.scan_partition_streaming(root, partition, stop, &mut receive)
                    }
                    None => {
                        let (items, unreadable) = repo.scan_cancellable(root, stop);
                        let inspected = items.len();
                        receive(items, unreadable, inspected)
                    }
                };
                checked += inspected_in_partition;
                if complete { Ok(()) } else { Err(cancelled()) }
            };
            if let Some(partitions) = partitions {
                for partition in partitions {
                    scan(Some(&partition))?;
                }
                scan(Some(""))?;
            } else {
                scan(None)?;
            }
            if stop.load(Relaxed) {
                return Err(cancelled());
            }
            if errors != 0 {
                return Err(format!(
                    "{errors} Einträge im Bibliotheksbestand nicht lesbar"
                ));
            }
            media.sort_unstable_by(|a, b| b.path().cmp(a.path()));
            media.dedup_by(|a, b| a.path() == b.path());
            let paths = media
                .iter()
                .map(|item| item.path().to_owned())
                .collect::<Vec<_>>();
            let previous = repo.cached_media(root)?.unwrap_or_default();
            let removed = previous
                .iter()
                .filter(|item| {
                    paths
                        .binary_search_by(|path| item.path().cmp(path))
                        .is_err()
                })
                .map(|item| item.path().to_owned())
                .collect::<Vec<_>>();
            repo.store_collection_inventory(root, &paths, stop)?;
            if !removed.is_empty() || previous.len() != media.len() {
                outcome.collection = Some(crate::collection::Refresh {
                    years,
                    items: media,
                    removed,
                });
            }
            return Ok(paths.len());
        }
        let stage = match task {
            AudioInventory => Some(Stage::Inventory),
            AudioDurations => Some(Stage::Durations),
            MediaAssociations => Some(Stage::Metadata),
            _ => None,
        };
        if let Some(stage) = stage {
            let repo = services
                .audio_library
                .as_ref()
                .ok_or("Audiobibliothek nicht verfügbar")?;
            return repo.refresh(root, stage, stop, report);
        }

        let media = services
            .repository
            .cached_media(root)?
            .ok_or("Bestätigter Medienbestand fehlt")?;
        if task == TranscriptionCandidates {
            let comments = crate::comments::load_catalog(services.comments.as_ref(), root, stop)?;
            let inventory =
                super::inventory_reporting(root, &media, &comments.catalog, stop, |_| {})?;
            let journal = crate::transcription::queue::refresh_candidates(
                services.transcription_queue.as_ref(),
                root,
                inventory.transcriptions,
                stop,
                report,
            )?;
            let count = journal.jobs.len();
            outcome.journal = Some(journal);
            return Ok(count);
        }
        let search = if task == PlaceResolution {
            let Some(search) = crate::photo_location::PreparedSearch::prepare(
                services.geodata.as_ref(),
                services.places.as_ref(),
                stop,
            )?
            else {
                return Ok(0);
            };
            Some(search)
        } else {
            None
        };
        let photos = media
            .iter()
            .filter(|item| item.is_photo())
            .map(|photo| {
                let relative = photo
                    .path()
                    .strip_prefix(root)
                    .ok()
                    .and_then(Path::to_str)
                    .ok_or("Ungültiger Fotopfad im Bestand")?;
                LibraryFile::new(relative.into())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let dataset = search.as_ref().map(|search| search.dataset());
        if checkpoint.as_ref().is_none_or(|saved| {
            saved.task != task
                || saved.photos != photos
                || saved.progress.dataset.as_deref() != dataset
        }) {
            *checkpoint = Some(GeoCheckpoint {
                task,
                photos,
                progress: crate::geo_sweep::Progress {
                    dataset: dataset.map(str::to_owned),
                    ..Default::default()
                },
            });
        }
        let saved = checkpoint.as_mut().expect("GPS-Zwischenstand angelegt");
        crate::geo_sweep::Sweep {
            root,
            photos: &saved.photos,
            repository: services.media_geo.as_ref(),
            priority: &services.work_priority,
            search: search.as_ref(),
            cached_only: task == PlaceResolution,
            retry_invalid: false,
            stop,
        }
        .run(&mut saved.progress, |progress| {
            report(Progress {
                checked: progress.checked,
                total: progress.total,
                ..Default::default()
            })
        })?;
        let errors = saved.progress.failed + saved.progress.location_failed;
        let total = saved.photos.len();
        if errors > 0 {
            Err(format!(
                "{errors} von {total} Fotos konnten nicht geprüft werden"
            ))
        } else {
            Ok(total)
        }
    })();
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MemoryStore {
        now: Mutex<String>,
        saved: Mutex<(MaintenanceState, u8)>,
    }

    impl Store for MemoryStore {
        fn now(&self) -> String {
            self.now.lock().unwrap().clone()
        }

        fn load(&self, _: &Path) -> Result<(MaintenanceState, Option<Vec<u8>>), String> {
            let (state, revision) = &*self.saved.lock().unwrap();
            Ok((state.clone(), (*revision != 0).then(|| vec![*revision])))
        }

        fn save(
            &self,
            _: &Path,
            state: &MaintenanceState,
            expected: Option<&[u8]>,
        ) -> Result<Vec<u8>, String> {
            let mut saved = self.saved.lock().unwrap();
            let revision = (saved.1 != 0).then(|| vec![saved.1]);
            if expected != revision.as_deref() {
                return Err("Konkurrierende Änderung".into());
            }
            saved.0 = state.clone();
            saved.1 += 1;
            Ok(vec![saved.1])
        }
    }

    fn result(task: MaintenanceTask, result: Result<usize, String>) -> Outcome {
        Outcome {
            task,
            result,
            journal: None,
            collection: None,
        }
    }

    #[test]
    fn persisted_rotation_resumes_after_cancel_and_advances_once_per_utc_day() {
        let first = "2026-12-01T22:00:00Z";
        let store = MemoryStore {
            now: Mutex::new(first.into()),
            saved: Mutex::default(),
        };
        let root = Path::new("temporary-library");
        let stop = AtomicBool::new(false);
        let collection = MaintenanceTask::CollectionInventory;
        assert!(
            run(&store, root, first, &stop, |task| {
                assert_eq!(task, collection);
                let loading = store.load(root).unwrap().0;
                assert_eq!(loading.state, Some(MaintenanceRunState::Running));
                assert_eq!(loading.started_at.as_deref(), Some(first));
                stop.store(true, Relaxed);
                result(task, Err("Abgebrochen".into()))
            })
            .unwrap()
            .is_none()
        );
        assert_eq!(store.load(root).unwrap().0.next_task(), collection);

        stop.store(false, Relaxed);
        let restarted = "2026-12-02T00:00:00Z";
        *store.now.lock().unwrap() = restarted.into();
        let resumed = run(&store, root, restarted, &stop, |task| {
            assert_eq!(task, collection);
            assert_eq!(
                store.load(root).unwrap().0.started_at.as_deref(),
                Some(first)
            );
            result(task, Ok(42))
        })
        .unwrap()
        .unwrap();
        assert_eq!(resumed.result, Ok(42));
        assert_eq!(store.load(root).unwrap().0.number_of_files, Some(42));
        assert!(
            run(&store, root, restarted, &stop, |_| panic!(
                "already ran today"
            ))
            .unwrap()
            .is_none()
        );

        let days = MaintenanceTask::ORDER
            .into_iter()
            .skip(1)
            .chain([collection]);
        for (index, expected) in days.enumerate() {
            let now = format!("2026-12-{:02}T00:00:00Z", index + 3);
            *store.now.lock().unwrap() = now.clone();
            let outcome = run(&store, root, &now, &stop, |task| {
                assert_eq!(task, expected);
                result(
                    task,
                    if task == MaintenanceTask::AudioInventory {
                        Err("Fehler".into())
                    } else {
                        Ok(0)
                    },
                )
            })
            .unwrap()
            .unwrap();
            let state = store.load(root).unwrap().0;
            assert_eq!(state.last_step, Some(expected));
            assert_eq!(
                state.state,
                Some(if outcome.result.is_ok() {
                    MaintenanceRunState::Completed
                } else {
                    MaintenanceRunState::Failed
                })
            );
            assert!(
                run(&store, root, &now, &stop, |_| panic!("already ran today"))
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn a_conflicting_begin_write_does_not_execute_the_task() {
        struct Conflict;
        impl Store for Conflict {
            fn now(&self) -> String {
                "2026-12-01T00:00:00Z".into()
            }
            fn load(&self, _: &Path) -> Result<(MaintenanceState, Option<Vec<u8>>), String> {
                Ok((MaintenanceState::default(), None))
            }
            fn save(
                &self,
                _: &Path,
                _: &MaintenanceState,
                _: Option<&[u8]>,
            ) -> Result<Vec<u8>, String> {
                Err("Konkurrierende Änderung".into())
            }
        }
        assert!(
            run(
                &Conflict,
                Path::new("library"),
                &Conflict.now(),
                &AtomicBool::new(false),
                |_| panic!("must save running first")
            )
            .is_err()
        );
    }
}
