//! Filesystem and metadata adapters for the import service.
use crate::{
    domain::{CaptureTime, Media},
    import::{CopyProgress, ImportAdapter},
    ports::MediaRepository,
};
use std::{
    fs::{self, File},
    io::{BufReader, Read, Seek, Write},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
pub struct FileImportAdapter {
    pub audio: std::sync::Arc<dyn photosuite_application::diary::AudioSource>,
    pub tool: crate::exiftool::ExifTool,
    pub repository: std::sync::Arc<dyn MediaRepository>,
}
fn regular(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(format!("Keine reguläre Datei: {}", path.display()));
    }
    Ok(())
}
fn compare(a: &Path, b: &Path) -> Result<bool, String> {
    regular(a)?;
    regular(b)?;
    if fs::metadata(a).map_err(|e| e.to_string())?.len()
        != fs::metadata(b).map_err(|e| e.to_string())?.len()
    {
        return Ok(false);
    }
    let mut a = BufReader::new(File::open(a).map_err(|e| e.to_string())?);
    let mut b = BufReader::new(File::open(b).map_err(|e| e.to_string())?);
    let (mut x, mut y) = ([0u8; 65536], [0u8; 65536]);
    loop {
        let count = a.read(&mut x).map_err(|e| e.to_string())?;
        if count == 0 {
            return Ok(b.read(&mut y).map_err(|e| e.to_string())? == 0);
        }
        b.read_exact(&mut y[..count]).map_err(|e| e.to_string())?;
        if x[..count] != y[..count] {
            return Ok(false);
        }
    }
}
fn cleanup_staging(
    staged: tempfile::NamedTempFile,
    result: Result<(), String>,
) -> Result<(), String> {
    crate::staging_fs::cleanup(staged, result, "Temporäre Importdatei")
}
/// Preserve no-overwrite semantics even when rename-no-replace and hardlinks are unavailable.
/// The portable path is deliberately not an ordinary rename: that could replace an existing file.
fn finish_publication(
    result: Result<File, tempfile::PersistError>,
    source: &Path,
    target: &Path,
    cancel: &AtomicBool,
) -> Result<(), String> {
    match result {
        Ok(_) => Ok(()),
        Err(error) if publication_unsupported(&error.error) => {
            publish_portable(error.file, source, target, cancel)
        }
        Err(error) => {
            let message = format!(
                "Zieldatei konnte nicht veröffentlicht werden (vorhandene Ziele werden nicht überschrieben): {}",
                error.error
            );
            cleanup_staging(error.file, Err(message))
        }
    }
}
fn publication_unsupported(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::Unsupported || matches!(error.raw_os_error(), Some(45 | 95))
}
fn publish_portable(
    staged: tempfile::NamedTempFile,
    source: &Path,
    target: &Path,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut staged = staged;
    let result = write_portable(&mut staged, source, target, cancel);
    cleanup_staging(staged, result)
}
fn write_portable(
    staged: &mut tempfile::NamedTempFile,
    source: &Path,
    target: &Path,
    cancel: &AtomicBool,
) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    if cancel.load(Ordering::Relaxed) {
        return Err("Abgebrochen".into());
    }
    staged.as_file_mut().rewind().map_err(|e| e.to_string())?;
    // O_EXCL also rejects existing files, directories and symlinks without touching them.
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)
        .map_err(|e| {
            format!("Zieldatei konnte nicht neu angelegt werden (kein Überschreiben): {e}")
        })?;
    let identity = output.metadata().map_err(|e| format!("Import abgebrochen; neu angelegte Zieldatei konnte nicht sicher identifiziert werden und bleibt erhalten: {}: {e}", target.display()))?;
    let result = (|| {
        let mut buffer = vec![0; 1024 * 1024];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err("Abgebrochen".into());
            }
            let count = staged.read(&mut buffer).map_err(|e| e.to_string())?;
            if count == 0 {
                break;
            }
            output
                .write_all(&buffer[..count])
                .map_err(|e| e.to_string())?;
        }
        output.sync_all().map_err(|e| e.to_string())?;
        if !compare(staged.path(), target)? || !compare(source, target)? {
            return Err("Veröffentlichte Kopie stimmt nicht mit Quelle überein".into());
        }
        if cancel.load(Ordering::Relaxed) {
            return Err("Abgebrochen".into());
        }
        Ok(())
    })();
    if result.is_err() {
        // Remove only the destination created by this attempt, never a replaced foreign file.
        if fs::symlink_metadata(target).is_ok_and(|m| {
            !m.file_type().is_symlink() && m.dev() == identity.dev() && m.ino() == identity.ino()
        }) {
            fs::remove_file(target).map_err(|e| format!("Import fehlgeschlagen; eigene unvollständige Zieldatei konnte nicht entfernt werden: {}: {e}", target.display()))?;
        }
    }
    result
}

impl ImportAdapter for FileImportAdapter {
    fn validate(&self, source: &Path, target: &Path) -> Result<(), String> {
        let source = fs::canonicalize(source).map_err(|e| e.to_string())?;
        let target = fs::canonicalize(target).map_err(|e| e.to_string())?;
        if !source.is_dir() || !target.is_dir() {
            return Err("Quelle und Bibliothek müssen Verzeichnisse sein".into());
        }
        if source.starts_with(&target) || target.starts_with(&source) {
            return Err("Quelle und Bibliothek dürfen sich nicht überschneiden".into());
        }
        Ok(())
    }
    fn discover(&self, source: &Path) -> Result<Vec<Media>, String> {
        self.discover_cancellable(source, &AtomicBool::new(false))
    }
    fn discover_cancellable(
        &self,
        source: &Path,
        cancel: &AtomicBool,
    ) -> Result<Vec<Media>, String> {
        let (items, errors) = self.repository.scan_cancellable(source, cancel);
        if cancel.load(Ordering::Relaxed) {
            return Err("Import abgebrochen".into());
        }
        if errors > 0 {
            return Err(format!(
                "Scan unvollständig: {errors} nicht lesbare Einträge"
            ));
        }
        Ok(items)
    }
    fn capture_time(&self, media: &Media) -> Result<CaptureTime, String> {
        regular(media.path())?;
        if media.is_audio() {
            return self.audio.capture_time(media.path());
        }
        if media.is_video() {
            let output = self
                .tool
                .command()
                .args(["-s3", "-d", "%Y:%m:%d %H:%M:%S", "-QuickTime:CreateDate"])
                .arg(fs::canonicalize(media.path()).map_err(|e| e.to_string())?)
                .output()
                .map_err(|e| format!("Video-Metadaten benötigen ExifTool: {e}"))?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).into_owned());
            }
            return CaptureTime::parse(
                String::from_utf8_lossy(&output.stdout).trim(),
                "QuickTime CreateDate (ohne Zeitzonenänderung)",
            );
        }
        let file = File::open(media.path()).map_err(|e| e.to_string())?;
        let exif = exif::Reader::new()
            .read_from_container(&mut BufReader::new(file))
            .map_err(|e| format!("EXIF nicht lesbar: {e}"))?;
        let field = exif
            .get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)
            .ok_or("EXIF DateTimeOriginal fehlt")?;
        let exif::Value::Ascii(values) = &field.value else {
            return Err("DateTimeOriginal ist kein Text".into());
        };
        let value = values.first().ok_or("DateTimeOriginal leer")?;
        CaptureTime::parse(
            std::str::from_utf8(value)
                .map_err(|e| e.to_string())?
                .trim_end_matches('\0'),
            "EXIF DateTimeOriginal",
        )
    }
    fn verify_audio(&self, media: &Media) -> Result<(), String> {
        let probe = self.audio.probe(media.path())?;
        if probe.audio_only {
            Ok(())
        } else {
            Err("Keine reine Audioaufnahme".into())
        }
    }
    fn file_dates(&self, media: &Media) -> Result<crate::domain::import_date::FileDates, String> {
        crate::file_dates_fs::read(media.path())
    }
    fn exists(&self, path: &Path) -> Result<bool, String> {
        for dir in [path.parent(), path.parent().and_then(Path::parent)]
            .into_iter()
            .flatten()
        {
            match fs::symlink_metadata(dir) {
                Ok(m) if m.file_type().is_symlink() || !m.is_dir() => {
                    return Err("Zielpfad enthält einen Link oder ungültigen Ordner".into());
                }
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
                _ => {}
            }
        }

        match fs::symlink_metadata(path) {
            Ok(_) => {
                regular(path)?;
                Ok(true)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.to_string()),
        }
    }
    fn identical(&self, source: &Path, target: &Path) -> Result<bool, String> {
        compare(source, target)
    }
    fn copy_verified(
        &self,
        source: &Path,
        target: &Path,
        cancel: &AtomicBool,
        progress: &dyn Fn(CopyProgress),
    ) -> Result<(), String> {
        regular(source)?;
        let parent = target.parent().ok_or("Ziel ohne Verzeichnis")?;
        // Build missing descendants from the closest existing directory. Validate every
        // ancestor before creating anything; never traverse a symlink (including audio/diary and audio/comments).
        let mut missing = Vec::new();
        let mut ancestor = parent;
        loop {
            match fs::symlink_metadata(ancestor) {
                Ok(metadata) => {
                    if !metadata.is_dir() || metadata.file_type().is_symlink() {
                        return Err("Zielordner ist kein reguläres Verzeichnis".into());
                    }
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    missing.push(ancestor);
                    ancestor = ancestor
                        .parent()
                        .ok_or("Ziel ohne Bibliotheksverzeichnis")?;
                }
                Err(error) => return Err(error.to_string()),
            }
        }
        let levels = if parent
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == "audio")
        {
            4
        } else {
            3
        };
        for component in parent.ancestors().take(levels) {
            let metadata = match fs::symlink_metadata(component) {
                Ok(m) => m,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.to_string()),
            };
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                return Err("Symbolischer Zielpfad wird nicht verwendet".into());
            }
        }
        for dir in missing.into_iter().rev() {
            match fs::create_dir(dir) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.to_string()),
            }
            let m = fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
            if !m.is_dir() || m.file_type().is_symlink() {
                return Err("Zielordner ist kein reguläres Verzeichnis".into());
            }
        }
        let mut input = File::open(source).map_err(|e| e.to_string())?;
        let length = input.metadata().map_err(|e| e.to_string())?.len();
        let mut temp = tempfile::Builder::new()
            .prefix(".photosuite-import-")
            .suffix(".tmp")
            .tempfile_in(parent)
            .map_err(|e| e.to_string())?;
        let prepared = (|| {
            let mut buffer = vec![0; 1024 * 1024];
            let mut copied = 0;
            let mut reported = 0;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Abgebrochen".into());
                }
                let count = input.read(&mut buffer).map_err(|e| e.to_string())?;
                if count == 0 {
                    break;
                }
                temp.write_all(&buffer[..count])
                    .map_err(|e| e.to_string())?;
                copied += count as u64;
                if copied - reported >= 8 * 1024 * 1024 {
                    progress(CopyProgress::Bytes(copied, length));
                    reported = copied;
                }
            }
            temp.as_file().sync_all().map_err(|e| e.to_string())?;
            progress(CopyProgress::Bytes(copied, length));
            progress(CopyProgress::Verify);
            if copied != length || !compare(source, temp.path())? {
                return Err("Kopie stimmt nicht mit Quelle überein".into());
            }
            if cancel.load(Ordering::Relaxed) {
                return Err("Abgebrochen".into());
            }
            progress(CopyProgress::Publish);
            Ok(())
        })();
        if let Err(error) = prepared {
            return cleanup_staging(temp, Err(error));
        }
        let staging_path = temp.path().to_owned();
        match temp.persist_noclobber(target) {
            Ok(file) => crate::staging_fs::cleanup_alias(
                file,
                &staging_path,
                Ok(()),
                "Temporäre Importdatei",
            ),
            Err(error) => finish_publication(Err(error), source, target, cancel),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import;
    use std::sync::Arc;
    fn adapter() -> FileImportAdapter {
        let audio = Arc::new(crate::audio::NativeAudioSource {
            tool: crate::exiftool::ExifTool::development(),
        });
        FileImportAdapter {
            audio: audio.clone(),
            tool: crate::exiftool::ExifTool::development(),
            repository: Arc::new(crate::infrastructure::FileSystemRepository {
                audio,
                priority: Default::default(),
            }),
        }
    }
    fn photo(path: &Path, color: u8) {
        image::RgbImage::from_pixel(8, 4, image::Rgb([color, 30, 90]))
            .save(path)
            .unwrap();
        assert!(
            crate::exiftool::ExifTool::development()
                .command()
                .args([
                    "-overwrite_original",
                    "-DateTimeOriginal=2008:09:16 03:58:11"
                ])
                .arg(path)
                .status()
                .unwrap()
                .success()
        );
    }
    #[test]
    fn tagged_import_preview_duplicates_and_tag_failure_preserve_verified_copies() {
        use photosuite_application::organization::CatalogRepository;
        let source = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        photo(&source.path().join("scan.jpg"), 10);
        let original = fs::read(source.path().join("scan.jpg")).unwrap();
        let run_tagged = |preview, tags: Vec<String>| {
            let job = import::start_tagged(
                Arc::new(adapter()),
                source.path().into(),
                target.path().into(),
                preview,
                Some(import::TaggingOptions {
                    repository: Arc::new(crate::tag_store::SqliteTags::default()),
                    tags,
                }),
            );
            let mut events = Vec::new();
            loop {
                let event = job
                    .events
                    .recv_timeout(std::time::Duration::from_secs(10))
                    .unwrap();
                let done = event.is_terminal();
                events.push(event);
                if done {
                    break;
                }
            }
            events
        };
        let plan = run_tagged(true, vec!["SCAN".into(), "dia".into()]);
        assert!(plan.iter().any(|e| {
            e.file_report
                .as_ref()
                .is_some_and(|r| r.tags == ["scan", "dia"])
        }));
        assert_eq!(fs::read_dir(target.path()).unwrap().count(), 0);
        let imported = run_tagged(false, vec!["SCAN".into(), "dia".into()]);
        let report = imported
            .iter()
            .find_map(|e| e.file_report.as_ref())
            .unwrap();
        assert_eq!(report.decision, import::FileDecision::Copied);
        assert!(report.tag_error.is_none());
        let relative = report
            .target
            .as_ref()
            .unwrap()
            .strip_prefix(target.path())
            .unwrap()
            .to_str()
            .unwrap();
        let repo = crate::tag_store::SqliteTags::default();
        let stored = repo.load(target.path()).unwrap();
        assert!(stored.catalog.contains("scan", relative));
        assert!(stored.catalog.contains("dia", relative));
        let index_before = fs::read(target.path().join(crate::library_db::FILE)).unwrap();
        let source_yaml = target
            .path()
            .join("yaml/2008/09/img_20080916_035811.jpg.yaml");
        let yaml_before = fs::read(&source_yaml).unwrap();
        let skipped = run_tagged(false, vec!["archive".into()]);
        let skipped = skipped
            .iter()
            .find_map(|event| event.file_report.as_ref())
            .unwrap();
        assert_eq!(skipped.decision, import::FileDecision::SkippedIdentical);
        assert!(skipped.tags.is_empty());
        assert_eq!(
            fs::read(target.path().join(crate::library_db::FILE)).unwrap(),
            index_before
        );
        assert_eq!(fs::read(source_yaml).unwrap(), yaml_before);
        assert!(
            !repo
                .load(target.path())
                .unwrap()
                .catalog
                .contains("archive", relative)
        );
        // A failed metadata write must leave both the copied medium and source intact.
        photo(&source.path().join("scan.jpg"), 60);
        let changed = fs::read(source.path().join("scan.jpg")).unwrap();
        let damaged = target
            .path()
            .join("yaml/2008/09/img_20080916_035811_001.jpg.yaml");
        fs::write(&damaged, b"bad: [").unwrap();
        let failed = run_tagged(false, vec!["scan".into()]);
        let report = failed.iter().find_map(|e| e.file_report.as_ref()).unwrap();
        assert_eq!(report.decision, import::FileDecision::Copied);
        assert!(report.tag_error.is_some());
        assert_eq!(fs::read(report.target.as_ref().unwrap()).unwrap(), changed);
        assert_eq!(fs::read(source.path().join("scan.jpg")).unwrap(), changed);
        assert_eq!(
            fs::read(target.path().join("2008/09/img_20080916_035811.jpg")).unwrap(),
            original
        );
    }
    #[test]
    fn gallery_metadata_port_reads_real_exif_without_modifying_the_photo() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("holiday.jpg");
        photo(&path, 60);
        let before = fs::read(&path).unwrap();
        let media = Media::from_path(path.clone(), "2008/09".into()).unwrap();
        let date =
            photosuite_application::media_dates::MediaDateSource::captured_at(&adapter(), &media)
                .unwrap();
        assert_eq!(date.date_label(), "16.09.2008");
        assert_eq!(date.time_label(), "03:58:11");
        assert_eq!(fs::read(path).unwrap(), before);
    }
    fn run(source: &Path, target: &Path, preview: bool) -> Vec<import::Event> {
        let job = import::start(Arc::new(adapter()), source.into(), target.into(), preview);
        let mut events = Vec::new();
        loop {
            let event = job
                .events
                .recv_timeout(std::time::Duration::from_secs(20))
                .unwrap();
            let done = event.is_terminal();
            events.push(event);
            if done {
                break;
            }
        }
        events
    }
    #[test]
    fn scans_import_is_flat_repeatable_verified_and_browsable_without_changing_sources() {
        use crate::ports::MediaRepository;
        let source = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        photo(&source.path().join("a.jpg"), 10);
        fs::copy(source.path().join("a.jpg"), source.path().join("b.jpg")).unwrap();
        photo(&source.path().join("c.jpg"), 220);
        let originals: Vec<_> = ["a.jpg", "b.jpg", "c.jpg"]
            .into_iter()
            .map(|name| (name, fs::read(source.path().join(name)).unwrap()))
            .collect();
        let run_scans = |preview| {
            let job = import::start_with_options(
                Arc::new(adapter()),
                source.path().into(),
                target.path().into(),
                import::ImportOptions {
                    preview,
                    photo_layout: import::PhotoImportLayout::Scans,
                    ..Default::default()
                },
            );
            let mut reports = vec![];
            loop {
                let event = job
                    .events
                    .recv_timeout(std::time::Duration::from_secs(20))
                    .unwrap();
                if let Some(report) = event.file_report {
                    reports.push(report);
                }
                if let Some(import::ImportOutcome::Completed(summary)) = event.outcome {
                    break (reports, summary);
                }
                if let Some(import::ImportOutcome::Failed(error)) = event.outcome {
                    panic!("{error}");
                }
            }
        };
        let (reports, summary) = run_scans(true);
        assert_eq!((summary.copied, summary.skipped, summary.failed), (2, 1, 0));
        assert_eq!(fs::read_dir(target.path()).unwrap().count(), 0);
        assert!(reports.iter().all(|r| r.target.as_ref().unwrap().parent()
            == Some(target.path().join("2008/scans").as_path())));
        let (_, summary) = run_scans(false);
        assert_eq!((summary.copied, summary.skipped, summary.failed), (2, 1, 0));
        let base = target.path().join("2008/scans/img_20080916_035811.jpg");
        assert_eq!(fs::read(&base).unwrap(), originals[0].1);
        assert!(
            target
                .path()
                .join("2008/scans/img_20080916_035811_001.jpg")
                .is_file()
        );
        assert!(!target.path().join("2008/09").exists());
        assert!(
            fs::read_dir(base.parent().unwrap())
                .unwrap()
                .all(|entry| entry.unwrap().file_type().unwrap().is_file())
        );
        let (_, summary) = run_scans(false);
        assert_eq!((summary.copied, summary.skipped, summary.failed), (0, 3, 0));
        for (name, bytes) in originals {
            assert_eq!(fs::read(source.path().join(name)).unwrap(), bytes);
        }
        // Tags still use flat year/month YAMLs and reference the actual scans media path.
        let tagged_target = tempfile::tempdir().unwrap();
        let tags = Arc::new(crate::tag_store::SqliteTags::default());
        let job = import::start_with_options(
            Arc::new(adapter()),
            source.path().into(),
            tagged_target.path().into(),
            import::ImportOptions {
                photo_layout: import::PhotoImportLayout::Scans,
                tagging: Some(import::TaggingOptions {
                    repository: tags.clone(),
                    tags: vec!["scan".into()],
                }),
                ..Default::default()
            },
        );
        loop {
            let event = job
                .events
                .recv_timeout(std::time::Duration::from_secs(20))
                .unwrap();
            match event.outcome {
                Some(import::ImportOutcome::Completed(summary)) => {
                    assert_eq!((summary.copied, summary.skipped, summary.failed), (2, 1, 0));
                    break;
                }
                Some(import::ImportOutcome::Failed(error)) => panic!("{error}"),
                None => {}
            }
        }
        use photosuite_application::organization::CatalogRepository;
        let catalog = tags.load(tagged_target.path()).unwrap().catalog;
        assert!(catalog.contains("scan", "2008/scans/img_20080916_035811.jpg"));
        let yaml = tagged_target
            .path()
            .join("yaml/2008/09/img_20080916_035811.jpg.yaml");
        let record = crate::media_records_fs::parse(&fs::read(yaml).unwrap()).unwrap();
        assert_eq!(record.file, "2008/scans/img_20080916_035811.jpg");
        let repo = crate::infrastructure::FileSystemRepository {
            priority: Default::default(),
            audio: Arc::new(crate::audio::NativeAudioSource {
                tool: crate::exiftool::ExifTool::development(),
            }),
        };
        let (items, errors) = repo.scan(target.path());
        assert_eq!(errors, 0);
        assert_eq!(items.len(), 2);
        assert_eq!(
            crate::application::visible(&items, "", Some("2008/scans"), false).len(),
            2
        );
        assert!(crate::application::visible(&items, "", Some("2008/09"), false).is_empty());
        assert_eq!(
            photosuite_application::diary::header_audio_group(&items, Some("2008/scans")),
            "2008/audio"
        );
    }
    #[test]
    fn import_exif_paths_duplicates_collision_and_repeat() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        photo(&src.path().join("a.jpg"), 10);
        fs::copy(src.path().join("a.jpg"), src.path().join("b.jpg")).unwrap();
        photo(&src.path().join("c.jpg"), 220);
        let original = fs::read(src.path().join("a.jpg")).unwrap();
        let plan = run(src.path(), dst.path(), true);
        assert!(
            plan.last()
                .unwrap()
                .message
                .contains("2 geplant, 1 übersprungen")
        );
        assert_eq!(fs::read_dir(dst.path()).unwrap().count(), 0);
        let events = run(src.path(), dst.path(), false);
        assert!(
            events
                .last()
                .unwrap()
                .message
                .contains("2 kopiert, 1 übersprungen, 0 Fehler")
        );
        let base = dst.path().join("2008/09/img_20080916_035811.jpg");
        assert_eq!(fs::read(&base).unwrap(), original);
        assert!(
            dst.path()
                .join("2008/09/img_20080916_035811_001.jpg")
                .exists()
        );
        assert_eq!(fs::read(src.path().join("a.jpg")).unwrap(), original);
        assert!(
            run(src.path(), dst.path(), false)
                .last()
                .unwrap()
                .message
                .contains("0 kopiert, 3 übersprungen")
        );
        assert_eq!(fs::read_dir(base.parent().unwrap()).unwrap().count(), 2);
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn audio_import_plans_flat_year_audio_compares_collisions_and_preserves_source() {
        let source = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        crate::audio::test_wave(&source.path().join("a.wav"), 1, true);
        fs::copy(source.path().join("a.wav"), source.path().join("b.wav")).unwrap();
        crate::audio::test_wave(&source.path().join("c.wav"), 2, true);
        let originals: Vec<_> = ["a.wav", "b.wav", "c.wav"]
            .into_iter()
            .map(|name| (name, fs::read(source.path().join(name)).unwrap()))
            .collect();
        let before = fs::read(source.path().join("a.wav")).unwrap();
        let plan = run(source.path(), target.path(), true);
        assert!(
            plan.last()
                .unwrap()
                .message
                .contains("2 geplant, 1 übersprungen"),
            "{:?}",
            plan.last()
        );
        assert!(
            plan.iter()
                .any(|e| e.message.contains("RIFF:DateTimeOriginal"))
        );
        assert_eq!(fs::read_dir(target.path()).unwrap().count(), 0);
        let events = run(source.path(), target.path(), false);
        assert!(
            events
                .last()
                .unwrap()
                .message
                .contains("2 kopiert, 1 übersprungen, 0 Fehler")
        );
        let first = target
            .path()
            .join("2008/audio/diary/aud_20080916_035811.wav");
        assert_eq!(fs::read(first).unwrap(), before);
        assert!(!target.path().join("2008/audio/d").exists());
        assert!(!target.path().join("2008/audio/comments").exists());
        assert!(
            target
                .path()
                .join("2008/audio/diary/aud_20080916_035811_001.wav")
                .exists()
        );
        assert_eq!(fs::read(source.path().join("a.wav")).unwrap(), before);
        for (name, original) in originals {
            assert_eq!(
                fs::read(source.path().join(name)).unwrap(),
                original,
                "Quelle darf niemals gelöscht oder verändert werden"
            );
        }
        assert_eq!(fs::read_dir(source.path()).unwrap().count(), 3);
        assert!(
            run(source.path(), target.path(), false)
                .last()
                .unwrap()
                .message
                .contains("0 kopiert, 3 übersprungen")
        );
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn undated_audio_import_name_preserves_selected_date_after_copy() {
        use photosuite_application::diary::AudioSource;
        let source = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        let path = source.path().join("aud_20080916_035811.wav");
        crate::audio::test_wave(&path, 1, false);
        let events = run(source.path(), target.path(), false);
        assert!(
            events
                .last()
                .unwrap()
                .message
                .contains("1 kopiert, 0 übersprungen, 0 Fehler")
        );
        let imported = target
            .path()
            .join("2008/audio/diary/aud_20080916_035811.wav");
        let date = crate::audio::NativeAudioSource {
            tool: crate::exiftool::ExifTool::development(),
        }
        .capture_time(&imported)
        .unwrap();
        assert_eq!(date.stamp(), "20080916_035811");
        assert!(date.origin().contains("Importdateiname"));
        assert!(path.exists());
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn recorder_filename_is_used_by_preview_and_import_without_changing_source() {
        let source = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        let path = source.path().join("2023-12-27_22-51-32.wav");
        crate::audio::test_wave(&path, 1, false);
        let original = fs::read(&path).unwrap();
        let preview = run(source.path(), target.path(), true);
        assert!(
            preview
                .iter()
                .any(|event| event.message.contains("FALLBACK Audio-Dateiname"))
        );
        assert!(preview.iter().any(|event| {
            event
                .message
                .contains("2023/audio/diary/aud_20231227_225132.wav")
        }));
        assert_eq!(fs::read_dir(target.path()).unwrap().count(), 0);
        let result = run(source.path(), target.path(), false);
        assert!(
            result
                .last()
                .unwrap()
                .message
                .contains("1 kopiert, 0 übersprungen, 0 Fehler")
        );
        assert_eq!(
            fs::read(
                target
                    .path()
                    .join("2023/audio/diary/aud_20231227_225132.wav")
            )
            .unwrap(),
            original
        );
        assert_eq!(fs::read(path).unwrap(), original);
    }
    #[test]
    fn missing_exif_import_uses_oldest_filesystem_date_for_both_layouts_and_warns() {
        let source = tempfile::tempdir().unwrap();
        let path = source.path().join("no-date.jpg");
        image::RgbImage::new(2, 2).save(&path).unwrap();
        let modified = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(modified))
            .unwrap();
        let original = fs::read(&path).unwrap();
        let expected = crate::file_dates_fs::read(&path).unwrap().oldest().unwrap();
        assert!(expected.is_fallback());
        for layout in [
            import::PhotoImportLayout::YearMonth,
            import::PhotoImportLayout::Scans,
        ] {
            let target = tempfile::tempdir().unwrap();
            let job = import::start_with_options(
                Arc::new(adapter()),
                source.path().into(),
                target.path().into(),
                import::ImportOptions {
                    photo_layout: layout,
                    ..Default::default()
                },
            );
            let mut events = vec![];
            loop {
                let event = job
                    .events
                    .recv_timeout(std::time::Duration::from_secs(20))
                    .unwrap();
                let done = event.is_terminal();
                events.push(event);
                if done {
                    break;
                }
            }
            let report = events.iter().find_map(|e| e.file_report.as_ref()).unwrap();
            assert_eq!(report.decision, import::FileDecision::Copied);
            assert_eq!(report.level(), import::LogLevel::Warning);
            assert_eq!(report.captured.as_ref().unwrap().stamp(), expected.stamp());
            let media = Media::from_path(path.clone(), String::new()).unwrap();
            let destination = expected.target_with_layout(target.path(), &media, 0, layout);
            assert_eq!(report.target.as_ref().unwrap(), &destination);
            assert_eq!(fs::read(destination).unwrap(), original);
            assert_eq!(
                import::log_levels(&events).last(),
                Some(&import::LogLevel::Warning)
            );
        }
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::metadata(path).unwrap().modified().unwrap(), modified);
    }
    #[test]
    fn video_name_collision_skips_even_different_contents() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        fs::copy(
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/preview.mp4"),
            src.path().join("a.mp4"),
        )
        .unwrap();
        let folder = dst.path().join("2008/09");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("img_20080916_035811.mp4"),
            b"different video bytes",
        )
        .unwrap();
        let events = run(src.path(), dst.path(), false);
        assert!(
            events
                .last()
                .unwrap()
                .message
                .contains("0 kopiert, 1 übersprungen, 0 Fehler"),
            "{:?}",
            events.last()
        );
    }
    #[test]
    fn overlap_cancel_and_no_clobber() {
        let src = tempfile::tempdir().unwrap();
        let dst = tempfile::tempdir().unwrap();
        assert!(adapter().validate(src.path(), src.path()).is_err());
        fs::write(src.path().join("a.jpg"), b"source").unwrap();
        let target = dst.path().join("2024/01/a.jpg");
        let cancel = AtomicBool::new(true);
        assert!(
            adapter()
                .copy_verified(&src.path().join("a.jpg"), &target, &cancel, &|_| {})
                .is_err()
        );
        assert!(!target.exists());
        fs::write(&target, b"existing").unwrap();
        assert!(
            adapter()
                .copy_verified(
                    &src.path().join("a.jpg"),
                    &target,
                    &AtomicBool::new(false),
                    &|_| {}
                )
                .is_err()
        );
        assert_eq!(fs::read(target).unwrap(), b"existing");
    }
    #[cfg(unix)]
    #[test]
    fn destination_symlinks_are_rejected() {
        let dst = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), dst.path().join("2008")).unwrap();
        assert!(adapter().exists(&dst.path().join("2008/09/a.jpg")).is_err());
    }
}

#[cfg(test)]
mod portable_publication_tests {
    use super::*;
    fn staged(parent: &Path, bytes: &[u8]) -> tempfile::NamedTempFile {
        let mut file = tempfile::Builder::new()
            .prefix(".photosuite-import-")
            .suffix(".tmp")
            .tempfile_in(parent)
            .unwrap();
        file.write_all(bytes).unwrap();
        file.as_file().sync_all().unwrap();
        file
    }
    fn unsupported(file: tempfile::NamedTempFile) -> Result<File, tempfile::PersistError> {
        Err(tempfile::PersistError {
            file,
            error: std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "simulated exFAT unsupported publication",
            ),
        })
    }
    #[test]
    fn cleanup_failure_is_visible_and_replaced_files_are_never_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let temp = staged(dir.path(), b"temporary");
        let path = temp.path().to_owned();
        fs::remove_file(&path).unwrap();
        fs::write(&path, b"foreign replacement").unwrap();
        let error = cleanup_staging(temp, Ok(())).unwrap_err();
        assert!(error.contains("Zieldatei wurde vollständig geprüft"));
        assert!(error.contains("Temporäre Importdatei konnte nicht entfernt werden"));
        assert!(error.contains(path.to_str().unwrap()));
        assert_eq!(fs::read(&path).unwrap(), b"foreign replacement");
    }
    #[test]
    fn cleanup_retains_primary_error_and_already_absent_staging_is_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let temp = staged(dir.path(), b"temporary");
        let path = temp.path().to_owned();
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let error = cleanup_staging(temp, Err("Kopie fehlgeschlagen".into())).unwrap_err();
        assert!(error.contains("Kopie fehlgeschlagen"));
        assert!(error.contains("nicht entfernt"));
        assert!(path.is_dir());
        let temp = staged(dir.path(), b"temporary");
        fs::remove_file(temp.path()).unwrap();
        cleanup_staging(temp, Ok(())).unwrap();
    }
    #[test]
    fn unsupported_publication_copies_and_verifies_without_changing_source() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.wav");
        let target = dir.path().join("target.wav");
        let bytes = vec![37; 2 * 1024 * 1024 + 17];
        fs::write(&source, &bytes).unwrap();
        let temp = staged(dir.path(), &bytes);
        let temp_path = temp.path().to_owned();
        finish_publication(unsupported(temp), &source, &target, &AtomicBool::new(false)).unwrap();
        assert_eq!(fs::read(&source).unwrap(), bytes);
        assert_eq!(fs::read(&target).unwrap(), bytes);
        assert!(!temp_path.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
        #[cfg(target_os = "macos")]
        assert!(publication_unsupported(&std::io::Error::from_raw_os_error(
            45
        )));
    }
    #[test]
    fn portable_publication_never_overwrites_a_colliding_file_or_symlink() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.mp3");
        let target = dir.path().join("target.mp3");
        fs::write(&source, b"source").unwrap();
        fs::write(&target, b"existing").unwrap();
        assert!(
            finish_publication(
                unsupported(staged(dir.path(), b"source")),
                &source,
                &target,
                &AtomicBool::new(false)
            )
            .is_err()
        );
        assert_eq!(fs::read(&target).unwrap(), b"existing");
        let link = dir.path().join("link.mp3");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(
            finish_publication(
                unsupported(staged(dir.path(), b"source")),
                &source,
                &link,
                &AtomicBool::new(false)
            )
            .is_err()
        );
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read(&target).unwrap(), b"existing");
        assert_eq!(fs::read(source).unwrap(), b"source");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
    }
    #[test]
    fn changed_source_invalidates_portable_copy_and_removes_only_own_destination() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.wav");
        let target = dir.path().join("target.wav");
        fs::write(&source, b"changed-source").unwrap();
        assert!(
            finish_publication(
                unsupported(staged(dir.path(), b"old-source")),
                &source,
                &target,
                &AtomicBool::new(false)
            )
            .is_err()
        );
        assert!(!target.exists());
        assert_eq!(fs::read(source).unwrap(), b"changed-source");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    #[test]
    fn cancelled_portable_publication_leaves_source_and_no_destination_or_temp() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.m4a");
        let target = dir.path().join("target.m4a");
        fs::write(&source, b"source").unwrap();
        assert!(
            finish_publication(
                unsupported(staged(dir.path(), b"source")),
                &source,
                &target,
                &AtomicBool::new(true)
            )
            .is_err()
        );
        assert!(!target.exists());
        assert_eq!(fs::read(source).unwrap(), b"source");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    #[test]
    fn other_publication_errors_are_not_masked_by_a_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source.wav");
        let target = dir.path().join("target.wav");
        fs::write(&source, b"source").unwrap();
        let error = tempfile::PersistError {
            file: staged(dir.path(), b"source"),
            error: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
        };
        let result = finish_publication(Err(error), &source, &target, &AtomicBool::new(false));
        assert!(result.unwrap_err().contains("denied"));
        assert!(!target.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}

// The same read-only metadata implementation serves the narrower gallery-date port.
impl photosuite_application::media_dates::MediaDateSource for FileImportAdapter {
    fn captured_at(&self, media: &Media) -> Result<CaptureTime, String> {
        photosuite_application::import::ImportAdapter::capture_time(self, media)
    }
}
