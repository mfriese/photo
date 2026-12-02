//! SQLite is a disposable index. All durable user metadata remains in individual YAML records.
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};
use std::{path::Path, sync::Mutex, time::Duration};
pub const FILE: &str = "yaml/library.sqlite";
const SCHEMA: i64 = 4;
// Covers all connections, including independent adapters and database replacement.
static ACCESS: Mutex<()> = Mutex::new(());
#[derive(Default)]
pub struct Database;
#[derive(Clone, Copy)]
pub enum Section {
    Tags,
    Comments,
    Transcription,
}
impl Section {
    fn column(self) -> &'static str {
        match self {
            Self::Tags => "tags_revision",
            Self::Comments => "comments_revision",
            Self::Transcription => "transcription_revision",
        }
    }
}
pub fn invalid(message: impl Into<String>) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(message.into())))
}
const SQLITE_ADMISSION_TIMEOUT: Duration = Duration::from_millis(1500);
const ACCESS_TIMEOUT: Duration = Duration::from_secs(8);

fn schema_header(conn: &Connection) -> rusqlite::Result<(i64, i64)> {
    // pragma_* table access opens a read snapshot even before a normal table is read.
    conn.query_row(
        "SELECT user_version, application_id FROM pragma_user_version(), pragma_application_id()",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

fn retry_admission<T>(
    root: &Path,
    phase: &str,
    mut action: impl FnMut() -> rusqlite::Result<T>,
) -> rusqlite::Result<T> {
    use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked};
    for delay_ms in [150, 350] {
        match action() {
            Err(error)
                if matches!(
                    error.sqlite_error_code(),
                    Some(DatabaseBusy | DatabaseLocked)
                ) =>
            {
                let operation = crate::diagnostics::current_operation()
                    .map_or_else(|| "unscoped".into(), |(_, name)| name);
                crate::diagnostics::event(
                    root,
                    format!(
                        "database.lock.retry operation={operation} phase={phase} backoff_ms={delay_ms}"
                    ),
                );
                std::thread::sleep(Duration::from_millis(delay_ms));
            }
            result => return result,
        }
    }
    action()
}

const DDL: &str = "
CREATE TABLE index_state (
 id INTEGER PRIMARY KEY CHECK(id=1), instance TEXT NOT NULL,
 tags_revision INTEGER NOT NULL DEFAULT 0,
 comments_revision INTEGER NOT NULL DEFAULT 0,
 transcription_revision INTEGER NOT NULL DEFAULT 0,
 change_sequence INTEGER NOT NULL DEFAULT 0
) STRICT;
INSERT INTO index_state(id,instance) VALUES(1,lower(hex(randomblob(16))));
CREATE TABLE media (
 path TEXT PRIMARY KEY, kind TEXT NOT NULL CHECK(kind IN ('photo','video','audio')),
 metadata_path TEXT NOT NULL, recorded_at TEXT, reference_at TEXT
) STRICT;
CREATE TABLE collection_inventory (path TEXT PRIMARY KEY) STRICT;
CREATE TABLE collection_inventory_state (
 id INTEGER PRIMARY KEY CHECK(id=1), completed_at TEXT NOT NULL
) STRICT;
CREATE INDEX media_by_reference_time ON media(reference_at,path);
CREATE INDEX media_by_kind_time ON media(kind,reference_at,path);
CREATE TABLE media_tags (
 media_path TEXT NOT NULL REFERENCES media(path), tag_name TEXT NOT NULL CHECK(length(tag_name) BETWEEN 1 AND 100),
 PRIMARY KEY(media_path,tag_name)
) STRICT;
CREATE INDEX media_tags_by_name ON media_tags(tag_name,media_path);
CREATE VIEW tags AS SELECT tag_name AS name, count(*) AS media_count FROM media_tags GROUP BY tag_name;
CREATE TABLE media_geo (
 media_path TEXT PRIMARY KEY REFERENCES media(path),source_bytes INTEGER NOT NULL CHECK(source_bytes>=0),source_modified TEXT NOT NULL,
 status TEXT NOT NULL CHECK(status IN ('missing','invalid','available')),latitude REAL,longitude REAL,error TEXT NOT NULL DEFAULT '',
 place_id INTEGER,place_name TEXT,place_ascii_name TEXT,place_latitude REAL,place_longitude REAL,country_code TEXT,admin1_code TEXT,distance_meters REAL,dataset_sha256 TEXT,
 CHECK((status='available' AND latitude BETWEEN -90 AND 90 AND longitude BETWEEN -180 AND 180 AND latitude IS NOT NULL AND longitude IS NOT NULL) OR (status!='available' AND latitude IS NULL AND longitude IS NULL)),
 CHECK(place_id IS NULL OR (place_id>0 AND status='available' AND place_name IS NOT NULL AND place_ascii_name IS NOT NULL AND place_latitude IS NOT NULL AND place_longitude IS NOT NULL AND country_code IS NOT NULL AND admin1_code IS NOT NULL AND distance_meters IS NOT NULL AND distance_meters>=0 AND dataset_sha256 IS NOT NULL AND length(dataset_sha256)=64))
) STRICT;
CREATE INDEX geo_by_country_region ON media_geo(country_code,admin1_code,media_path) WHERE status='available';
CREATE INDEX geo_by_place ON media_geo(place_id,media_path) WHERE place_id IS NOT NULL;
CREATE INDEX geo_by_coordinates ON media_geo(latitude,longitude) WHERE status='available';
CREATE VIEW geo_overview AS SELECT media_path,status,latitude,longitude,place_name,country_code,admin1_code,distance_meters FROM media_geo;
CREATE TABLE audio_comments (
 id TEXT PRIMARY KEY, photo_path TEXT NOT NULL REFERENCES media(path), audio_path TEXT NOT NULL REFERENCES media(path),
 UNIQUE(audio_path)
) STRICT;
CREATE INDEX comments_by_photo ON audio_comments(photo_path,audio_path);
CREATE TABLE audio_durations (
 media_path TEXT PRIMARY KEY REFERENCES media(path), year TEXT NOT NULL,
 seconds REAL NOT NULL CHECK(seconds>0), source_bytes INTEGER NOT NULL CHECK(source_bytes>=0), source_modified TEXT NOT NULL
) STRICT;
CREATE INDEX durations_by_year ON audio_durations(year,media_path);
CREATE TABLE audio_verifications (year TEXT PRIMARY KEY, last_full_verified TEXT) STRICT;
CREATE TABLE transcription_jobs (
 source_path TEXT PRIMARY KEY REFERENCES media(path), record_path TEXT NOT NULL REFERENCES media(path),
 source_bytes INTEGER NOT NULL CHECK(source_bytes>=0), source_modified TEXT NOT NULL,
 status TEXT NOT NULL CHECK(status IN ('pending','complete','failed')), error TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE INDEX jobs_by_status ON transcription_jobs(status,source_path);
CREATE INDEX jobs_by_record ON transcription_jobs(record_path,source_path);
CREATE VIEW media_overview AS SELECT m.path,m.kind,m.metadata_path,m.recorded_at,m.reference_at,
 (SELECT group_concat(tag_name, ', ') FROM (SELECT tag_name FROM media_tags WHERE media_path=m.path ORDER BY tag_name)) AS tags,
 (SELECT seconds FROM audio_durations WHERE media_path=m.path) AS audio_seconds
 FROM media m;
CREATE VIEW transcription_overview AS SELECT source_path,record_path,status,error,source_bytes,source_modified FROM transcription_jobs;
CREATE TABLE media_association_stage (
 path TEXT PRIMARY KEY, stamp TEXT NOT NULL, owner TEXT NOT NULL, projection TEXT NOT NULL
) STRICT;
PRAGMA user_version=4;
PRAGMA application_id=1347634516;
";
impl Database {
    /// Reused read-only connection; a deferred snapshot never reserves a writer.
    pub fn read<T>(
        &self,
        root: &Path,
        f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<T, String> {
        use std::cell::RefCell;
        thread_local! { static READER: RefCell<Option<(std::path::PathBuf, u64, Connection)>> = const { RefCell::new(None) }; }
        let path = crate::metadata_fs::library_path(root, FILE, false)?;
        if !crate::metadata_fs::check_file(&path)? {
            self.transaction(root, |_| Ok(()))?;
        }
        let path = path
            .parent()
            .ok_or("Datenbankordner fehlt")?
            .canonicalize()
            .map_err(|e| e.to_string())?
            .join("library.sqlite");
        let metadata = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            metadata.ino() ^ metadata.dev().rotate_left(32)
        };
        #[cfg(not(unix))]
        let identity = metadata
            .created()
            .ok()
            .and_then(|v| v.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |v| v.as_nanos() as u64);
        let mut callback = Some(f);
        let mut initialized = false;
        loop {
            let result = READER.with(|reader| -> Result<Option<T>, String> {
                let mut reader = reader.borrow_mut();
                if reader
                    .as_ref()
                    .is_none_or(|(p, id, _)| p != &path || *id != identity)
                {
                    let conn = Connection::open_with_flags(
                        &path,
                        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
                            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX
                            | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
                    )
                    .map_err(|e| e.to_string())?;
                    conn.busy_timeout(SQLITE_ADMISSION_TIMEOUT)
                        .map_err(|e| e.to_string())?;
                    *reader = Some((path.clone(), identity, conn));
                }
                let conn = &reader.as_ref().unwrap().2;
                // Acquire a read snapshot before invoking the caller. Only this admission can retry.
                let (snapshot, version, app) = retry_admission(root, "read_snapshot", || {
                    let snapshot = Transaction::new_unchecked(conn, TransactionBehavior::Deferred)?;
                    let (version, app) = schema_header(&snapshot)?;
                    Ok((snapshot, version, app))
                })
                .map_err(|error| error.to_string())?;
                if (version == 0 && app == 0) || (matches!(version, 2 | 3) && app == 1347634516) {
                    drop(snapshot);
                    *reader = None;
                    return Ok(None);
                }
                if app != 1347634516 {
                    return Err("Keine PhotoSuite-Indexdatenbank".into());
                }
                if version != SCHEMA {
                    return Err(
                        "Veraltetes oder fremdes Indexschema; Datenbank neu aufbauen".into(),
                    );
                }
                let result = callback.take().unwrap()(&snapshot).map_err(|e| e.to_string());
                let end = snapshot.rollback().map_err(|e| e.to_string());
                end.and(result).map(Some)
            })?;
            if let Some(result) = result {
                return Ok(result);
            }
            if initialized {
                return Err("Bibliotheksindex konnte nicht initialisiert werden".into());
            }
            self.transaction(root, |_| Ok(()))?;
            initialized = true;
        }
    }
    pub fn transaction<T>(
        &self,
        root: &Path,
        f: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
    ) -> Result<T, String> {
        let lock_started = std::time::Instant::now();
        let mut last_wait_report = None;
        let _guard = loop {
            match ACCESS.try_lock() {
                Ok(guard) => break guard,
                Err(std::sync::TryLockError::Poisoned(_)) => {
                    return Err("Datenbankzugriff unterbrochen".into());
                }
                Err(std::sync::TryLockError::WouldBlock) => {
                    let waited = lock_started.elapsed();
                    if waited >= ACCESS_TIMEOUT {
                        crate::diagnostics::event(
                            root,
                            format!(
                                "database.access_lock.timeout waited_ms={}",
                                waited.as_millis()
                            ),
                        );
                        return Err(
                            "SQLite-Zugriff belegt: Zeitlimit für interne Datenbanksperre erreicht"
                                .into(),
                        );
                    }
                    if waited >= Duration::from_secs(1)
                        && last_wait_report.is_none_or(|last: std::time::Instant| {
                            last.elapsed() >= Duration::from_secs(5)
                        })
                    {
                        let operation = crate::diagnostics::current_operation()
                            .map(|(_, name)| name)
                            .unwrap_or_else(|| "unscoped".into());
                        crate::diagnostics::event(
                            root,
                            format!(
                                "database.access_lock.waiting operation={operation} waited_ms={}",
                                waited.as_millis()
                            ),
                        );
                        last_wait_report = Some(std::time::Instant::now());
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        };
        let lock_wait_ms = lock_started.elapsed().as_millis();
        if lock_wait_ms >= 500 {
            crate::diagnostics::event(
                root,
                format!("database.access_lock.acquired waited_ms={lock_wait_ms}"),
            );
        }
        let transaction_started = std::time::Instant::now();
        let operation = crate::diagnostics::current_operation()
            .map(|(_, name)| name)
            .unwrap_or_else(|| "unscoped".into());
        let transaction_result = (|| {
            let path = crate::metadata_fs::library_path(root, FILE, true)?;
            crate::metadata_fs::check_file(&path)?;
            for suffix in ["-journal", "-wal", "-shm"] {
                crate::metadata_fs::check_file(
                    &path.with_file_name(format!("library.sqlite{suffix}")),
                )?;
            }
            let canonical = path
                .parent()
                .ok_or("Datenbankordner fehlt")?
                .canonicalize()
                .map_err(|e| e.to_string())?
                .join("library.sqlite");
            let conn = Connection::open_with_flags(
                &canonical,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE
                    | rusqlite::OpenFlags::SQLITE_OPEN_CREATE
                    | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX
                    | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )
            .map_err(|e| format!("Bibliotheksindex nicht lesbar; Neuaufbau erforderlich: {e}"))?;
            conn.busy_timeout(SQLITE_ADMISSION_TIMEOUT)
                .map_err(|e| e.to_string())?;
            let (version, app) = retry_admission(root, "write_header", || {
                conn.pragma_update(None, "foreign_keys", true)?;
                conn.pragma_update(None, "synchronous", "FULL")?;
                schema_header(&conn)
            })
            .map_err(|e| format!("Bibliotheksindex konnte nicht geöffnet werden: {e}"))?;
            if version == 0 {
                let tables:i64=conn.query_row("SELECT count(*) FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%'",[],|r|r.get(0)).map_err(|e|e.to_string())?;
                if tables != 0 {
                    return Err("Unbekannte Datenbank; Datei bleibt unverändert".into());
                }
                conn.pragma_update(None, "journal_mode", "DELETE")
                    .map_err(|e| e.to_string())?;
                let tx = retry_admission(root, "schema_write", || {
                    Transaction::new_unchecked(&conn, TransactionBehavior::Immediate)
                })
                .map_err(|e| e.to_string())?;
                tx.execute_batch(DDL).map_err(|e| e.to_string())?;
                tx.commit().map_err(|e| e.to_string())?;
            } else if matches!(version, 2 | 3) {
                if app != 1347634516 {
                    return Err("Keine PhotoSuite-Indexdatenbank".into());
                }
                let tx = retry_admission(root, "schema_write", || {
                    Transaction::new_unchecked(&conn, TransactionBehavior::Immediate)
                })
                .map_err(|e| e.to_string())?;
                if version == 2 {
                    tx.execute_batch(
                        "CREATE TABLE collection_inventory (path TEXT PRIMARY KEY) STRICT;
                 CREATE TABLE collection_inventory_state (
                   id INTEGER PRIMARY KEY CHECK(id=1), completed_at TEXT NOT NULL
                 ) STRICT;",
                    )
                    .map_err(|e| e.to_string())?;
                }
                tx.execute_batch(
                    "CREATE TABLE media_association_stage (
 path TEXT PRIMARY KEY, stamp TEXT NOT NULL, owner TEXT NOT NULL, projection TEXT NOT NULL
) STRICT;
                     PRAGMA user_version=4;",
                )
                .map_err(|e| e.to_string())?;
                tx.commit().map_err(|e| e.to_string())?;
            } else if version != SCHEMA {
                return Err(
                    "Veraltetes Indexschema; aus Einzel-YAMLs neu aufbauen (keine Migration)"
                        .into(),
                );
            }
            if version != 0 && app != 1347634516 {
                return Err("Keine PhotoSuite-Indexdatenbank".into());
            }
            let tx = retry_admission(root, "begin_write", || {
                Transaction::new_unchecked(&conn, TransactionBehavior::Immediate)
            })
            .map_err(|e| e.to_string())?;
            conn.busy_timeout(Duration::from_secs(5))
                .map_err(|e| e.to_string())?;
            let result = f(&tx).map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(result)
        })();
        let elapsed_ms = transaction_started.elapsed().as_millis();
        match &transaction_result {
            Ok(_) if elapsed_ms >= 500 => crate::diagnostics::event(
                root,
                format!("database.transaction.slow operation={operation} elapsed_ms={elapsed_ms}"),
            ),
            Ok(_) => {}
            Err(error) => crate::diagnostics::event(
                root,
                format!(
                    "database.transaction.failed operation={operation} elapsed_ms={elapsed_ms} error={error}"
                ),
            ),
        }
        transaction_result
    }

    pub fn collection_inventory(&self, root: &Path) -> Result<Option<Vec<String>>, String> {
        self.read(root, |connection| {
            let complete: bool = connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM collection_inventory_state WHERE id=1)",
                [],
                |row| row.get(0),
            )?;
            if !complete {
                return Ok(None);
            }
            let mut statement =
                connection.prepare("SELECT path FROM collection_inventory ORDER BY path DESC")?;
            let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map(Some)
        })
    }

    pub fn replace_collection_inventory(
        &self,
        root: &Path,
        paths: &[String],
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<(), String> {
        use std::sync::atomic::Ordering;
        self.transaction(root, |transaction| {
            transaction.execute("DELETE FROM collection_inventory", [])?;
            let mut insert =
                transaction.prepare_cached("INSERT INTO collection_inventory(path) VALUES(?1)")?;
            for path in paths {
                if cancel.load(Ordering::Relaxed) {
                    return Err(invalid("Aktualisierung des Medienbestands abgebrochen"));
                }
                crate::domain::tags::LibraryFile::new(path.clone())
                    .and_then(|file| file.metadata_path().map(|_| file))
                    .map_err(invalid)?;
                if !crate::domain::Media::from_path(path.clone().into(), String::new()).is_some() {
                    return Err(invalid("Ungültiger Medienpfad im Inventar"));
                }
                insert.execute([path])?;
            }
            transaction.execute(
                "INSERT INTO collection_inventory_state(id,completed_at) VALUES(1,CURRENT_TIMESTAMP)
                 ON CONFLICT(id) DO UPDATE SET completed_at=CURRENT_TIMESTAMP",
                [],
            )?;
            Ok(())
        })
    }
}
pub fn revision(tx: &Connection, section: Section) -> rusqlite::Result<Option<Vec<u8>>> {
    let (instance, value): (String, i64) = tx.query_row(
        &format!(
            "SELECT instance,{} FROM index_state WHERE id=1",
            section.column()
        ),
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok((value > 0).then(|| format!("{instance}:{value}").into_bytes()))
}
pub fn publish(
    tx: &Transaction<'_>,
    section: Section,
    expected: Option<&[u8]>,
) -> rusqlite::Result<Vec<u8>> {
    if revision(tx, section)?.as_deref() != expected {
        return Err(invalid(
            "Datenbankindex wurde gleichzeitig verändert; erneut laden",
        ));
    }
    tx.execute(
        &format!(
            "UPDATE index_state SET {0}={0}+1,change_sequence=change_sequence+1 WHERE id=1",
            section.column()
        ),
        [],
    )?;
    revision(tx, section)?.ok_or_else(|| invalid("Indexrevision fehlt"))
}
pub fn media(
    tx: &Transaction<'_>,
    file: &crate::domain::tags::LibraryFile,
) -> rusqlite::Result<()> {
    let group = std::path::Path::new(file.as_str())
        .parent()
        .unwrap_or(Path::new(""))
        .to_string_lossy()
        .into_owned();
    let m = crate::domain::Media::from_library_path(file.as_str().into(), group)
        .ok_or_else(|| invalid("Ungültiger Medienpfad im Index"))?;
    let kind = if m.is_audio() {
        "audio"
    } else if m.is_video() {
        "video"
    } else {
        "photo"
    };
    let captured = crate::domain::capture_from_filename(&m)
        .map(|t| t.exif_value().replacen(':', "-", 1).replacen(':', "-", 1));
    tx.prepare_cached("INSERT OR IGNORE INTO media(path,kind,metadata_path,recorded_at,reference_at) VALUES(?1,?2,?3,?4,?4)")?
        .execute((file.as_str(),kind,file.metadata_path().map_err(invalid)?,captured))?;
    Ok(())
}
/// Update a source record's actual address only when metadata is published/reconstructed.
/// Inventory and GPS insertions remain pure SQL, without reading any media YAML.
pub(crate) fn record_address(
    tx: &Transaction<'_>,
    file: &crate::domain::tags::LibraryFile,
    root: &Path,
) -> rusqlite::Result<()> {
    media(tx, file)?;
    let metadata = crate::media_records_fs::path(root, file, false).map_err(invalid)?;
    let relative = metadata
        .strip_prefix(root)
        .map_err(|error| invalid(error.to_string()))?
        .to_str()
        .ok_or_else(|| invalid("Nicht darstellbarer Medien-YAML-Pfad"))?;
    tx.execute(
        "UPDATE media SET metadata_path=?2 WHERE path=?1",
        (file.as_str(), relative),
    )?;
    Ok(())
}
pub fn optional<T>(value: rusqlite::Result<T>) -> rusqlite::Result<Option<T>> {
    value.optional()
}

impl Database {
    /// Build beside the existing index. Do not hold database locks while scanning YAML sources.
    pub fn replace(
        &self,
        root: &Path,
        cancel: &std::sync::atomic::AtomicBool,
        build: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<(), String> {
        use std::{fs, io::Read, sync::atomic::Ordering};
        fn stamp(path: &Path) -> Result<Option<(u64, std::time::SystemTime, Vec<u8>)>, String> {
            if !crate::metadata_fs::check_file(path)? {
                return Ok(None);
            }
            let m = fs::metadata(path).map_err(|e| e.to_string())?;
            let mut header = Vec::new();
            fs::File::open(path)
                .map_err(|e| e.to_string())?
                .take(100)
                .read_to_end(&mut header)
                .map_err(|e| e.to_string())?;
            Ok(Some((
                m.len(),
                m.modified().map_err(|e| e.to_string())?,
                header,
            )))
        }
        let target = crate::metadata_fs::library_path(root, FILE, true)?;
        let before = {
            let _guard = ACCESS.lock().map_err(|_| "Datenbankzugriff unterbrochen")?;
            stamp(&target)?
        };
        let staging = tempfile::Builder::new()
            .prefix(".photosuite-index-")
            .tempdir_in(target.parent().ok_or("Datenbankordner fehlt")?)
            .map_err(|e| e.to_string())?;
        build(staging.path())?;
        if cancel.load(Ordering::Relaxed) {
            return Err("Datenbank-Neuaufbau abgebrochen; bisheriger Index bleibt erhalten".into());
        }
        let staged = staging.path().join(FILE);
        fs::File::open(&staged)
            .map_err(|e| e.to_string())?
            .sync_all()
            .map_err(|e| e.to_string())?;
        let _guard = ACCESS.lock().map_err(|_| "Datenbankzugriff unterbrochen")?;
        crate::metadata_fs::library_path(root, FILE, false)?;
        if stamp(&target)? != before {
            return Err("Datenbank während des Neuaufbaus geändert; erneut versuchen".into());
        }
        for suffix in ["-journal", "-wal", "-shm"] {
            let sidecar = target.with_file_name(format!("library.sqlite{suffix}"));
            if crate::metadata_fs::check_file(&sidecar)? {
                return Err("Datenbank ist noch geöffnet oder hat ein Wiederherstellungsjournal; Neuaufbau nicht veröffentlicht".into());
            }
        }
        if cancel.load(Ordering::Relaxed) {
            return Err("Datenbank-Neuaufbau abgebrochen".into());
        }
        fs::rename(staged, &target).map_err(|e| e.to_string())?;
        if let Err(error) = fs::File::open(target.parent().ok_or("Datenbankordner fehlt")?)
            .and_then(|file| file.sync_all())
        {
            // exFAT may not support directory fsync. The staged SQLite file is already synced;
            // this derived index remains reconstructible after a power interruption.
            if error.kind() != std::io::ErrorKind::Unsupported
                && error.raw_os_error() != Some(45)
                && error.raw_os_error() != Some(22)
            {
                return Err(format!(
                    "Index veröffentlicht, Verzeichnissynchronisation fehlgeschlagen: {error}"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frozen_sqlite_v2_migrates_without_losing_existing_media_and_keeps_snapshot_unknown() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("yaml")).unwrap();
        let connection = Connection::open(root.path().join(FILE)).unwrap();
        connection
            .execute_batch(
                "PRAGMA application_id=1347634516;
                 PRAGMA user_version=2;
                 CREATE TABLE media(path TEXT PRIMARY KEY,kind TEXT NOT NULL,metadata_path TEXT NOT NULL,recorded_at TEXT,reference_at TEXT) STRICT;
                 INSERT INTO media VALUES('2024/01/a.jpg','photo','yaml/2024/01/a.jpg.yaml',NULL,NULL);",
            )
            .unwrap();
        drop(connection);

        let db = Database;
        db.read(root.path(), |reader| {
            let version: i64 = reader.pragma_query_value(None, "user_version", |row| row.get(0))?;
            let paths: i64 =
                reader.query_row("SELECT count(*) FROM media", [], |row| row.get(0))?;
            let complete: bool = reader.query_row(
                "SELECT EXISTS(SELECT 1 FROM collection_inventory_state WHERE id=1)",
                [],
                |row| row.get(0),
            )?;
            assert_eq!(version, 4);
            assert_eq!(paths, 1);
            assert!(!complete);
            Ok(())
        })
        .unwrap();
        assert!(db.collection_inventory(root.path()).unwrap().is_none());
    }

    #[test]
    fn frozen_sqlite_v3_upgrade_keeps_media_inventory_and_existing_tags() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("yaml")).unwrap();
        let db = Database;
        let file = "2024/01/a.jpg";
        let legacy = Connection::open(root.path().join(FILE)).unwrap();
        legacy
            .execute_batch(include_str!(
                "../tests/fixtures/formats/sqlite/v3/library.sql"
            ))
            .unwrap();
        drop(legacy);

        db.read(root.path(), |reader| {
            let version: i64 = reader.pragma_query_value(None, "user_version", |row| row.get(0))?;
            let tags: String = reader.query_row(
                "SELECT tag_name FROM media_tags WHERE media_path=?1",
                [file],
                |row| row.get(0),
            )?;
            let staged: usize =
                reader.query_row("SELECT count(*) FROM media_association_stage", [], |row| {
                    row.get(0)
                })?;
            assert_eq!(version, 4);
            assert_eq!(tags, "existing");
            assert_eq!(staged, 0);
            Ok(())
        })
        .unwrap();
        assert_eq!(
            db.collection_inventory(root.path()).unwrap(),
            Some(vec![file.to_owned()])
        );
    }

    #[test]
    fn inventory_snapshot_is_atomic_and_cancel_keeps_the_previous_complete_state() {
        let root = tempfile::tempdir().unwrap();
        let db = Database;
        db.transaction(root.path(), |_| Ok(())).unwrap();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        assert!(db.collection_inventory(root.path()).unwrap().is_none());
        db.replace_collection_inventory(
            root.path(),
            &["2024/01/a.jpg".into(), "2025/02/b.mov".into()],
            &cancel,
        )
        .unwrap();
        assert_eq!(
            db.collection_inventory(root.path()).unwrap(),
            Some(vec!["2025/02/b.mov".into(), "2024/01/a.jpg".into()])
        );

        let cancelled = std::sync::atomic::AtomicBool::new(true);
        assert!(
            db.replace_collection_inventory(root.path(), &["2026/a.jpg".into()], &cancelled)
                .is_err()
        );
        assert_eq!(
            db.collection_inventory(root.path()).unwrap(),
            Some(vec!["2025/02/b.mov".into(), "2024/01/a.jpg".into()])
        );
        db.replace_collection_inventory(root.path(), &[], &cancel)
            .unwrap();
        assert_eq!(db.collection_inventory(root.path()).unwrap(), Some(vec![]));
    }

    #[test]
    fn read_snapshot_allows_a_writer_reservation_and_reopens_after_database_replacement() {
        let root = tempfile::tempdir().unwrap();
        let db = Database;
        db.transaction(root.path(), |tx| {
            tx.execute(
                "INSERT INTO media VALUES('a.jpg','photo','yaml/2000/01/a.jpg.yaml',NULL,NULL)",
                [],
            )?;
            Ok(())
        })
        .unwrap();
        db.read(root.path(), |reader| {
            let count: i64 = reader.query_row("SELECT count(*) FROM media", [], |r| r.get(0))?;
            assert_eq!(count, 1);
            let writer = Connection::open(root.path().join(FILE))?;
            writer.busy_timeout(Duration::from_millis(50))?;
            writer.execute_batch("BEGIN IMMEDIATE; ROLLBACK;")?;
            assert!(
                reader.execute("DELETE FROM media", []).is_err(),
                "reader must be read-only"
            );
            Ok(())
        })
        .unwrap();
        std::fs::rename(root.path().join(FILE), root.path().join("old.sqlite")).unwrap();
        db.transaction(root.path(), |_| Ok(())).unwrap();
        let count: i64 = db
            .read(root.path(), |reader| {
                reader.query_row("SELECT count(*) FROM media", [], |r| r.get(0))
            })
            .unwrap();
        assert_eq!(count, 0);
    }
    #[test]
    fn sqlite_lock_retry_recovers_and_never_replays_a_started_write() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let root = tempfile::tempdir().unwrap();
        let db = Database;
        db.transaction(root.path(), |tx| {
            tx.execute_batch("CREATE TABLE counter(value INTEGER);")
        })
        .unwrap();
        let writer = Connection::open(root.path().join(FILE)).unwrap();
        writer.execute_batch("BEGIN IMMEDIATE").unwrap();
        let calls = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            let (started, ready) = std::sync::mpsc::channel();
            let path = root.path();
            let callback_calls = &calls;
            let pending = scope.spawn(move || {
                started.send(()).unwrap();
                Database.transaction(path, |tx| {
                    callback_calls.fetch_add(1, Ordering::Relaxed);
                    tx.execute("INSERT INTO counter VALUES(1)", [])?;
                    Ok(())
                })
            });
            ready.recv().unwrap();
            std::thread::sleep(SQLITE_ADMISSION_TIMEOUT + Duration::from_millis(100));
            assert_eq!(calls.load(Ordering::Relaxed), 0);
            writer.execute_batch("ROLLBACK").unwrap();
            pending.join().unwrap().unwrap();
        });
        assert_eq!(calls.load(Ordering::Relaxed), 1);

        let error = db.transaction(root.path(), |tx| {
            calls.fetch_add(1, Ordering::Relaxed);
            tx.execute("INSERT INTO counter VALUES(2)", [])?;
            Err::<(), _>(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
                None,
            ))
        });
        assert!(error.is_err());
        assert_eq!(calls.load(Ordering::Relaxed), 2);
        assert_eq!(
            db.read(root.path(), |r| r.query_row(
                "SELECT sum(value) FROM counter",
                [],
                |row| row.get::<_, i64>(0)
            ))
            .unwrap(),
            1
        );
    }

    #[test]
    fn transaction_rollback_and_constraints_preserve_published_revision() {
        let root = tempfile::tempdir().unwrap();
        let db = Database;
        let before = db
            .transaction(root.path(), |tx| publish(tx, Section::Tags, None))
            .unwrap();
        assert!(
            db.transaction(root.path(), |tx| {
                publish(tx, Section::Tags, Some(&before))?;
                tx.execute(
                    "INSERT INTO media_tags(media_path,tag_name) VALUES('missing.jpg','scan')",
                    [],
                )?;
                Ok(())
            })
            .is_err()
        );
        assert_eq!(
            db.transaction(root.path(), |tx| revision(tx, Section::Tags))
                .unwrap(),
            Some(before)
        );
    }
    #[cfg(unix)]
    #[test]
    fn database_and_journal_symlinks_cannot_modify_external_files() {
        for name in [
            "library.sqlite",
            "library.sqlite-journal",
            "library.sqlite-wal",
            "library.sqlite-shm",
        ] {
            let root = tempfile::tempdir().unwrap();
            std::fs::create_dir(root.path().join("yaml")).unwrap();
            let outside = root.path().join("outside");
            std::fs::write(&outside, b"untouched").unwrap();
            std::os::unix::fs::symlink(&outside, root.path().join("yaml").join(name)).unwrap();
            assert!(Database.transaction(root.path(), |_| Ok(())).is_err());
            assert_eq!(std::fs::read(outside).unwrap(), b"untouched");
        }
    }
}
