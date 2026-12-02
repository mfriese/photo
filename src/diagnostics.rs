//! Asynchronous, per-library diagnostics for startup and background processing.
#[cfg(not(test))]
use std::fs::File;
#[cfg(not(test))]
use std::sync::OnceLock;
#[cfg(not(test))]
use std::sync::atomic::Ordering;
#[cfg(not(test))]
use std::time::{Duration, SystemTime, UNIX_EPOCH};
#[cfg(not(test))]
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::AtomicU64,
        mpsc::{self, SyncSender},
    },
    thread,
};
use std::{
    fs,
    fs::OpenOptions,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    time::Instant,
};

#[cfg(not(test))]
const LOG_FILE: &str = "yaml/diagnostics.log";
#[cfg(not(test))]
const LEGACY_LOG_FILE: &str = "yaml/photosuite-diagnostics.log";
const MAX_LOG_BYTES: u64 = 50 * 1024 * 1024;
#[cfg(not(test))]
const CHANNEL_CAPACITY: usize = 4096;
#[cfg(not(test))]
const MAX_EVENT_BYTES: usize = 2048;

#[cfg(not(test))]
enum Command {
    Event { root: PathBuf, line: String },
    Flush(mpsc::Sender<()>),
}

#[cfg(not(test))]
struct Logger {
    sender: SyncSender<Command>,
    dropped: AtomicU64,
}

#[cfg(not(test))]
struct ActiveLog {
    file: File,
    size: u64,
}

#[cfg(not(test))]
static LOGGER: OnceLock<Logger> = OnceLock::new();
#[cfg(not(test))]
static PROCESS_START: OnceLock<Instant> = OnceLock::new();
#[cfg(not(test))]
static UI_WATCH: OnceLock<std::sync::Mutex<UiWatch>> = OnceLock::new();
#[cfg(not(test))]
static UI_WATCHDOG: OnceLock<()> = OnceLock::new();

#[cfg(not(test))]
struct UiWatch {
    root: PathBuf,
    stage: &'static str,
    last_progress: Instant,
    stall_reported: bool,
}

thread_local! {
    static OPERATION: std::cell::RefCell<Option<(PathBuf, String)>> = const { std::cell::RefCell::new(None) };
}

#[cfg(not(test))]
pub(crate) fn install() {
    LOGGER.get_or_init(|| {
        let (sender, receiver) = mpsc::sync_channel(CHANNEL_CAPACITY);
        thread::Builder::new()
            .name("photosuite-diagnostics".into())
            .spawn(move || writer(receiver))
            .expect("diagnostics writer thread must start");
        PROCESS_START.get_or_init(Instant::now);
        UI_WATCH.get_or_init(|| {
            std::sync::Mutex::new(UiWatch {
                root: PathBuf::new(),
                stage: "not-started",
                last_progress: Instant::now(),
                stall_reported: false,
            })
        });
        UI_WATCHDOG.get_or_init(|| {
            thread::Builder::new()
                .name("photosuite-ui-watchdog".into())
                .spawn(|| {
                    loop {
                        thread::sleep(Duration::from_millis(500));
                        let Some(watch) = UI_WATCH.get() else {
                            continue;
                        };
                        let event = {
                            let mut watch = watch.lock().unwrap_or_else(|e| e.into_inner());
                            if !watch.root.as_os_str().is_empty()
                                && !watch.stall_reported
                                && watch.last_progress.elapsed() >= Duration::from_secs(2)
                            {
                                watch.stall_reported = true;
                                Some((
                                    watch.root.clone(),
                                    watch.stage,
                                    watch.last_progress.elapsed().as_millis(),
                                ))
                            } else {
                                None
                            }
                        };
                        if let Some((root, stage, elapsed_ms)) = event {
                            crate::diagnostics::event(
                                &root,
                                format!(
                                    "ui.watchdog.stalled stage={stage} elapsed_ms={elapsed_ms}"
                                ),
                            );
                        }
                    }
                })
                .expect("diagnostics UI watchdog thread must start");
        });
        Logger {
            sender,
            dropped: AtomicU64::new(0),
        }
    });
}
#[cfg(test)]
pub(crate) fn install() {}

pub(crate) fn event(root: &Path, message: impl AsRef<str>) {
    #[cfg(test)]
    {
        let _ = (root, message);
    }
    #[cfg(not(test))]
    {
        let Some(logger) = LOGGER.get() else {
            return;
        };
        let message = message.as_ref().replace(['\n', '\r'], " ");
        let message = message.chars().take(MAX_EVENT_BYTES).collect::<String>();
        let wall_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |value| value.as_millis());
        let elapsed_ms = PROCESS_START
            .get_or_init(Instant::now)
            .elapsed()
            .as_millis();
        let dropped = logger.dropped.swap(0, Ordering::Relaxed);
        let dropped_field = if dropped == 0 {
            String::new()
        } else {
            format!(" dropped_events={dropped}")
        };
        let line = format!(
            "utc_ms={wall_ms} elapsed_ms={elapsed_ms} thread={:?}{dropped_field} {message}",
            thread::current().id()
        );
        match logger.sender.try_send(Command::Event {
            root: root.to_owned(),
            line,
        }) {
            Ok(()) => {}
            Err(_) => {
                logger
                    .dropped
                    .fetch_add(dropped.saturating_add(1), Ordering::Relaxed);
            }
        }
    }
}

/// Keep timing evidence for a slow UI path without logging every slow frame.
pub(crate) fn slow_ui(root: &Path, event_name: &'static str, elapsed_ms: u128) {
    thread_local! {
        static LAST_REPORTED: std::cell::RefCell<std::collections::HashMap<&'static str, Instant>> = Default::default();
    }
    let report = LAST_REPORTED.with(|last| {
        let mut last = last.borrow_mut();
        let now = Instant::now();
        if last
            .get(event_name)
            .is_some_and(|last| now.duration_since(*last).as_secs() < 30)
        {
            return false;
        }
        last.insert(event_name, now);
        true
    });
    if report {
        event(root, format!("{event_name} elapsed_ms={elapsed_ms}"));
    }
}

/// Mark UI-thread progress without writing a line on every frame. A separate watchdog
/// records the last known stage if an update call stops returning.
pub(crate) fn ui_checkpoint(root: &Path, stage: &'static str) {
    #[cfg(not(test))]
    if let Some(watch) = UI_WATCH.get() {
        let recovered = {
            let mut watch = watch.lock().unwrap_or_else(|e| e.into_inner());
            let recovered = watch.stall_reported;
            watch.root = root.to_owned();
            watch.stage = stage;
            watch.last_progress = Instant::now();
            watch.stall_reported = false;
            recovered
        };
        if recovered {
            event(root, format!("ui.watchdog.recovered stage={stage}"));
        }
    }
    #[cfg(test)]
    let _ = (root, stage);
}

pub(crate) fn flush() {
    #[cfg(not(test))]
    if let Some(logger) = LOGGER.get() {
        let (sender, receiver) = mpsc::channel();
        if logger.sender.send(Command::Flush(sender)).is_ok() {
            let _ = receiver.recv_timeout(Duration::from_secs(2));
        }
    }
}

pub(crate) fn operation(root: &Path, name: impl Into<String>) -> Operation {
    let name = name.into();
    let previous = OPERATION.with(|active| active.replace(Some((root.to_owned(), name.clone()))));
    Operation {
        root: root.to_owned(),
        name,
        started: Instant::now(),
        previous,
    }
}

pub(crate) fn current_operation() -> Option<(PathBuf, String)> {
    OPERATION.with(|active| active.borrow().clone())
}

pub(crate) struct Operation {
    root: PathBuf,
    name: String,
    started: Instant,
    previous: Option<(PathBuf, String)>,
}

impl Drop for Operation {
    fn drop(&mut self) {
        let elapsed_ms = self.started.elapsed().as_millis();
        if elapsed_ms >= 1_000 {
            event(
                &self.root,
                format!("phase.slow name={} elapsed_ms={elapsed_ms}", self.name),
            );
        }
        OPERATION.with(|active| {
            active.replace(self.previous.take());
        });
    }
}

#[cfg(not(test))]
fn writer(receiver: mpsc::Receiver<Command>) {
    let mut files = HashMap::<PathBuf, ActiveLog>::new();
    let mut failed_roots = HashSet::<PathBuf>::new();
    while let Ok(command) = receiver.recv() {
        match command {
            Command::Event { root, line } => {
                if failed_roots.contains(&root) {
                    continue;
                }
                let result: Result<(), String> = (|| {
                    let path = crate::metadata_fs::library_path(&root, LOG_FILE, true)?;
                    crate::metadata_fs::check_file(&path)?;
                    if !files.contains_key(&path) {
                        migrate_legacy_log(&root, &path)?;
                        files.insert(path.clone(), open_log(&path)?);
                    }
                    let mut record = line.into_bytes();
                    record.push(b'\n');
                    let needs_roll = files.get(&path).is_some_and(|file| {
                        file.size.saturating_add(record.len() as u64) > MAX_LOG_BYTES
                    });
                    if needs_roll {
                        files.remove(&path);
                        compact_log(&path, &record)?;
                        files.insert(path.clone(), open_log(&path)?);
                    } else {
                        let file = files.get_mut(&path).unwrap();
                        file.file
                            .write_all(&record)
                            .map_err(|error| error.to_string())?;
                        file.file.flush().map_err(|error| error.to_string())?;
                        file.size = file.size.saturating_add(record.len() as u64);
                    }
                    Ok(())
                })();
                if let Err(error) = result {
                    failed_roots.insert(root);
                    eprintln!("PhotoSuite-Diagnoselog konnte nicht geschrieben werden: {error}");
                }
            }
            Command::Flush(done) => {
                for file in files.values_mut() {
                    let _ = file.file.flush();
                }
                let _ = done.send(());
            }
        }
    }
}

#[cfg(not(test))]
fn open_log(path: &Path) -> Result<ActiveLog, String> {
    crate::metadata_fs::check_file(path)?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    let size = file.metadata().map_err(|error| error.to_string())?.len();
    Ok(ActiveLog { file, size })
}

#[cfg(not(test))]
fn migrate_legacy_log(root: &Path, path: &Path) -> Result<(), String> {
    if crate::metadata_fs::check_file(path)? {
        return Ok(());
    }
    let legacy = crate::metadata_fs::library_path(root, LEGACY_LOG_FILE, false)?;
    if crate::metadata_fs::check_file(&legacy)? {
        fs::rename(legacy, path).map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(not(test))]
fn compact_log(path: &Path, incoming: &[u8]) -> Result<(), String> {
    // Reclaim headroom so the next append doesn't copy the entire log again.
    compact_log_to_limit(path, incoming, MAX_LOG_BYTES * 9 / 10)
}

fn compact_log_to_limit(path: &Path, incoming: &[u8], limit: u64) -> Result<(), String> {
    if incoming.len() as u64 > limit {
        return Err("Diagnoselog-Eintrag überschreitet das Dateilimit".into());
    }
    crate::metadata_fs::check_file(path)?;
    let mut source = OpenOptions::new()
        .read(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    let source_size = source.metadata().map_err(|error| error.to_string())?.len();
    let keep_limit = limit.saturating_sub(incoming.len() as u64);
    let mut keep_from = 0;
    if source_size > keep_limit {
        let first_needed = source_size - keep_limit;
        source
            .seek(SeekFrom::Start(first_needed))
            .map_err(|error| error.to_string())?;
        let mut byte = [0_u8; 1];
        while source.read(&mut byte).map_err(|error| error.to_string())? > 0 {
            if byte[0] == b'\n' {
                keep_from = source
                    .stream_position()
                    .map_err(|error| error.to_string())?;
                break;
            }
        }
        if keep_from == 0 {
            keep_from = source_size;
        }
    }
    source
        .seek(SeekFrom::Start(keep_from))
        .map_err(|error| error.to_string())?;
    let parent = path.parent().ok_or("Diagnoselog ohne Verzeichnis")?;
    let mut temp = tempfile::Builder::new()
        .prefix(".diagnostics-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .map_err(|error| error.to_string())?;
    let retained = source_size.saturating_sub(keep_from);
    {
        let mut retained_bytes = (&mut source).take(retained);
        std::io::copy(&mut retained_bytes, temp.as_file_mut())
            .map_err(|error| error.to_string())?;
    }
    drop(source);
    temp.write_all(incoming)
        .map_err(|error| error.to_string())?;
    temp.flush().map_err(|error| error.to_string())?;
    temp.as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    crate::metadata_fs::check_file(path)?;
    temp.persist(path)
        .map_err(|error| error.error.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifo_compaction_keeps_newest_complete_lines_in_one_file() {
        assert_eq!(MAX_LOG_BYTES, 50 * 1024 * 1024);
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("diagnostics.log");
        fs::write(&path, b"oldest\nmiddle\nnewest\n").unwrap();

        compact_log_to_limit(&path, b"latest\n", 20).unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"newest\nlatest\n");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
        assert!(fs::metadata(&path).unwrap().len() <= 20);
    }
}
