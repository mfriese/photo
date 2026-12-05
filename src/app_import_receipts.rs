//! File-backed UUID reservations, deliberately independent of the SQLite cache.
use photosuite_application::app_import::receipts::{Receipt, ReceiptStore};
use photosuite_domain::{
    app_import::{RecordingId, RecordingIdentity},
    tags::LibraryFile,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub struct FileReceipts<'a> {
    pub root: &'a Path,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u32,
    id: String,
    recorded_at: String,
    audio_sha256: String,
    photo_sha256: Option<String>,
    audio: String,
    photo: Option<String>,
    completed: bool,
}

impl Record {
    fn from(receipt: &Receipt) -> Self {
        Self {
            version: 1,
            id: receipt.identity.id.as_str().into(),
            recorded_at: receipt.identity.recorded_at.clone(),
            audio_sha256: receipt.identity.audio_sha256.clone(),
            photo_sha256: receipt.identity.photo_sha256.clone(),
            audio: receipt.audio.as_str().into(),
            photo: receipt.photo.as_ref().map(|p| p.as_str().into()),
            completed: receipt.completed,
        }
    }
    fn value(self, id: &RecordingId) -> Result<Receipt, String> {
        if self.version != 1 || self.id != id.as_str() {
            return Err("Unbekannter oder fremder App-Importbeleg".into());
        }
        let receipt = Receipt {
            identity: RecordingIdentity::new(
                &self.id,
                &self.recorded_at,
                &self.audio_sha256,
                self.photo_sha256.as_deref(),
            )?,
            audio: LibraryFile::new(self.audio)?,
            photo: self.photo.map(LibraryFile::new).transpose()?,
            completed: self.completed,
        };
        receipt.validate()?;
        Ok(receipt)
    }
}
impl FileReceipts<'_> {
    fn path(&self, id: &RecordingId, create: bool) -> Result<PathBuf, String> {
        crate::metadata_fs::library_path(
            self.root,
            &format!("yaml/app-import/{}.yaml", id.as_str()),
            create,
        )
    }
    fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
        if !crate::metadata_fs::check_file(path)? {
            return Ok(None);
        }
        let mut bytes = Vec::new();
        fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(65537)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 65536 {
            return Err("App-Importbeleg zu groß".into());
        }
        Ok(Some(bytes))
    }
    fn parse(bytes: &[u8], id: &RecordingId) -> Result<Receipt, String> {
        let record: Record = crate::metadata_fs::parse_large_yaml(bytes, 65536)?;
        record.value(id)
    }
}
impl ReceiptStore for FileReceipts<'_> {
    fn pending_paths(&self) -> Result<std::collections::BTreeSet<LibraryFile>, String> {
        let directory =
            crate::metadata_fs::library_path(self.root, "yaml/app-import/.scan", false)?;
        let directory = directory.parent().ok_or("Importordner fehlt")?;
        let mut result = std::collections::BTreeSet::new();
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(result),
            Err(e) => return Err(e.to_string()),
        };
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().is_none_or(|e| e != "yaml") {
                continue;
            }
            let id = RecordingId::parse(
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or("Ungültiger Belegname")?,
            )?;
            let receipt = self.load(&id)?.ok_or("Importbeleg verschwunden")?;
            if !receipt.completed {
                result.insert(receipt.audio);
                if let Some(photo) = receipt.photo {
                    result.insert(photo);
                }
            }
        }
        Ok(result)
    }
    fn load(&self, id: &RecordingId) -> Result<Option<Receipt>, String> {
        let path = self.path(id, false)?;
        Self::read(&path)?.map(|b| Self::parse(&b, id)).transpose()
    }
    fn save(&self, expected: Option<&Receipt>, next: &Receipt) -> Result<(), String> {
        next.validate()?;
        if let Some(old) = expected {
            let mut completion = old.clone();
            completion.completed = true;
            if old.completed || &completion != next {
                return Err("Ungültiger Belegübergang".into());
            }
        } else if next.completed {
            return Err("Beleg muss zunächst reserviert werden".into());
        }
        let path = self.path(&next.identity.id, true)?;
        let previous = Self::read(&path)?;
        let current = previous
            .as_deref()
            .map(|b| Self::parse(b, &next.identity.id))
            .transpose()?;
        if current.as_ref() != expected {
            return Err("App-Importbeleg wurde verändert".into());
        }
        let bytes = serde_saphyr::to_string(&Record::from(next)).map_err(|e| e.to_string())?;
        crate::metadata_fs::atomic_write_if_current(&path, bytes.as_bytes(), previous.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use photosuite_application::app_import::receipts::{Reservation, complete, reserve};

    fn candidate() -> Receipt {
        Receipt {
            identity: RecordingIdentity::new(
                "abcdefab-0000-4000-8000-000000000001",
                "2026-12-05T10:30:00+01:00",
                &"a".repeat(64),
                None,
            )
            .unwrap(),
            audio: LibraryFile::new("2026/audio/diary/aud_20261205_103000.m4a".into()).unwrap(),
            photo: None,
            completed: false,
        }
    }
    #[test]
    fn durable_retry_and_conflict_survive_new_store_without_sqlite() {
        let root = tempfile::tempdir().unwrap();
        let pending = candidate();
        let store = FileReceipts { root: root.path() };
        assert_eq!(
            reserve(&store, pending.clone()).unwrap(),
            Reservation::New(pending.clone())
        );
        let store = FileReceipts { root: root.path() };
        assert_eq!(
            reserve(&store, pending.clone()).unwrap(),
            Reservation::Resume(pending.clone())
        );
        let completed = complete(&store, &pending).unwrap();
        let store = FileReceipts { root: root.path() };
        assert_eq!(
            reserve(&store, pending.clone()).unwrap(),
            Reservation::AlreadyImported(completed)
        );
        let mut conflict = pending.clone();
        conflict.identity.audio_sha256 = "b".repeat(64);
        assert_eq!(reserve(&store, conflict).unwrap(), Reservation::Conflict);
        assert!(complete(&store, &pending).is_err());
        assert!(!root.path().join("yaml/library.sqlite").exists());
    }
    #[test]
    fn frozen_app_import_v1_receipts_roundtrip() {
        for (id, bytes, completed) in [
            (
                "abcdefab-0000-4000-8000-000000000001",
                include_bytes!("../tests/fixtures/formats/app-import/v1/diary.yaml").as_slice(),
                false,
            ),
            (
                "abcdefab-0000-4000-8000-000000000002",
                include_bytes!("../tests/fixtures/formats/app-import/v1/comment.yaml").as_slice(),
                true,
            ),
        ] {
            let id = RecordingId::parse(id).unwrap();
            let receipt = FileReceipts::parse(bytes, &id).unwrap();
            assert_eq!(receipt.completed, completed);
            let encoded = serde_saphyr::to_string(&Record::from(&receipt)).unwrap();
            assert_eq!(
                FileReceipts::parse(encoded.as_bytes(), &id).unwrap(),
                receipt
            );
        }
    }
    #[test]
    fn publishes_diary_and_photo_comment_through_existing_file_adapters() {
        use photosuite_application::app_import::publication::{
            Outcome, Publisher, StagedRecording,
        };
        use std::sync::{Arc, atomic::AtomicBool};
        let root = tempfile::tempdir().unwrap();
        let source = tempfile::tempdir().unwrap();
        let audio = Arc::new(crate::audio::NativeAudioSource {
            tool: crate::exiftool::ExifTool::development(),
        });
        let priority = Arc::new(photosuite_application::work_priority::WorkPriority::default());
        let importer = crate::import_fs::FileImportAdapter {
            audio: audio.clone(),
            tool: crate::exiftool::ExifTool::development(),
            repository: Arc::new(crate::infrastructure::FileSystemRepository {
                priority: priority.clone(),
                audio,
            }),
        };
        let comments = crate::comments_fs::SqliteComments {
            priority,
            database: Arc::new(crate::library_db::Database),
        };
        let store = FileReceipts { root: root.path() };
        let publisher = Publisher {
            root: root.path(),
            receipts: &store,
            importer: &importer,
            duplicates: &crate::duplicates_fs::PixelDuplicates,
            comments: &comments,
        };
        let audio_path = source.path().join("recording.m4a");
        fs::write(
            &audio_path,
            b"synthetic audio bytes; transport validation is tested separately",
        )
        .unwrap();
        let identity = candidate().identity;
        let diary = StagedRecording {
            identity: identity.clone(),
            audio: audio_path.clone(),
            photo: None,
        };
        let cancel = AtomicBool::new(false);
        assert_eq!(
            publisher.publish(&diary, &cancel).unwrap(),
            Outcome::Imported
        );
        assert_eq!(
            publisher.publish(&diary, &cancel).unwrap(),
            Outcome::AlreadyImported
        );
        let photo_path = source.path().join("photo.jpg");
        image::RgbImage::from_pixel(4, 4, image::Rgb([10, 20, 30]))
            .save(&photo_path)
            .unwrap();
        let capture = crate::domain::CaptureTime::parse("2024:03:12 14:32:00", "Test").unwrap();
        let photo_id = RecordingIdentity::new(
            "abcdefab-0000-4000-8000-000000000002",
            &identity.recorded_at,
            &identity.audio_sha256,
            Some(&"b".repeat(64)),
        )
        .unwrap();
        let photo = StagedRecording {
            identity: photo_id.clone(),
            audio: audio_path,
            photo: Some((photo_path, capture)),
        };
        assert_eq!(
            publisher.publish(&photo, &cancel).unwrap(),
            Outcome::Imported
        );
        assert_eq!(
            publisher.publish(&photo, &cancel).unwrap(),
            Outcome::AlreadyImported
        );
        let receipt = store.load(&photo_id.id).unwrap().unwrap();
        let picture = receipt.photo.unwrap();
        let yaml = crate::media_records_fs::path(root.path(), &picture, false).unwrap();
        let record = crate::media_records_fs::parse(&fs::read(yaml).unwrap()).unwrap();
        assert_eq!(
            record.comments.get(photo_id.id.as_str()),
            Some(&receipt.audio.as_str().to_owned())
        );
        assert_eq!(picture.as_str(), "2024/03/img_20240312_143200.jpg");
        let original_photo = picture.clone();
        let mut second = photo;
        second.identity.id = RecordingId::parse("abcdefab-0000-4000-8000-000000000003").unwrap();
        assert_eq!(
            publisher.publish(&second, &cancel).unwrap(),
            Outcome::Imported
        );
        let second_receipt = store.load(&second.identity.id).unwrap().unwrap();
        assert_eq!(second_receipt.photo.as_ref(), Some(&original_photo));
        assert!(second_receipt.audio.as_str().ends_with("_001.m4a"));
        let record_path =
            crate::media_records_fs::path(root.path(), &original_photo, false).unwrap();
        assert_eq!(
            crate::media_records_fs::parse(&fs::read(record_path).unwrap())
                .unwrap()
                .comments
                .len(),
            2
        );

        // Close but byte-distinct photos in the narrow time window are associated
        // only if the match is unique; a second plausible target causes a new photo.
        let close = source.path().join("close.jpg");
        image::RgbImage::from_pixel(4, 4, image::Rgb([11, 21, 31]))
            .save(&close)
            .unwrap();
        let capture = crate::domain::CaptureTime::parse("2024:03:12 14:32:01", "Test").unwrap();
        let mut similar = StagedRecording {
            identity: RecordingIdentity::new(
                "abcdefab-0000-4000-8000-000000000005",
                &diary.identity.recorded_at,
                &diary.identity.audio_sha256,
                Some(&"c".repeat(64)),
            )
            .unwrap(),
            audio: diary.audio.clone(),
            photo: Some((close, capture)),
        };
        assert_eq!(
            publisher.publish(&similar, &cancel).unwrap(),
            Outcome::Imported
        );
        assert_eq!(
            store
                .load(&similar.identity.id)
                .unwrap()
                .unwrap()
                .photo
                .as_ref(),
            Some(&original_photo)
        );
        let alternative = root.path().join("2024/03/img_20240312_143201.jpg");
        image::RgbImage::from_pixel(4, 4, image::Rgb([12, 22, 32]))
            .save(&alternative)
            .unwrap();
        similar.identity.id = RecordingId::parse("abcdefab-0000-4000-8000-000000000006").unwrap();
        assert_eq!(
            publisher.publish(&similar, &cancel).unwrap(),
            Outcome::Imported
        );
        let imported_photo = store
            .load(&similar.identity.id)
            .unwrap()
            .unwrap()
            .photo
            .unwrap();
        assert_eq!(
            imported_photo.as_str(),
            "2024/03/img_20240312_143201_001.jpg"
        );

        // Simulate a process interruption after the verified audio copy but before
        // the completion receipt. A new UUID must not take the reserved name.
        let mut interrupted = candidate();
        interrupted.identity.id =
            RecordingId::parse("abcdefab-0000-4000-8000-000000000004").unwrap();
        interrupted.audio =
            LibraryFile::new("2026/audio/diary/aud_20261205_103000_001.m4a".into()).unwrap();
        assert!(matches!(
            reserve(&store, interrupted.clone()).unwrap(),
            Reservation::New(_)
        ));
        let reserved_path = root.path().join(interrupted.audio.as_str());
        fs::copy(&diary.audio, &reserved_path).unwrap();
        let staged = StagedRecording {
            identity: interrupted.identity.clone(),
            audio: diary.audio.clone(),
            photo: None,
        };
        assert_eq!(
            publisher.publish(&staged, &cancel).unwrap(),
            Outcome::Imported
        );
        assert_eq!(
            store.load(&staged.identity.id).unwrap().unwrap().audio,
            interrupted.audio
        );
        assert_eq!(
            fs::read_dir(reserved_path.parent().unwrap())
                .unwrap()
                .count(),
            2
        );
    }
    #[test]
    fn corrupt_receipt_is_not_overwritten() {
        let root = tempfile::tempdir().unwrap();
        let store = FileReceipts { root: root.path() };
        let pending = candidate();
        let path = store.path(&pending.identity.id, true).unwrap();
        fs::write(&path, "version: 999").unwrap();
        assert!(reserve(&store, pending).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "version: 999");
    }
}
