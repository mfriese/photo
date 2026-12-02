//! Shared technical codec for per-media tags and photo comments. No workflow decisions.
use crate::domain::tags::{LibraryFile, normalize_tag_name};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
static RECORDS: std::sync::Mutex<()> = std::sync::Mutex::new(());
pub(crate) struct RecordGuard {
    _guard: std::sync::MutexGuard<'static, ()>,
}
pub(crate) fn lock_records() -> Result<RecordGuard, String> {
    RECORDS
        .lock()
        .map(|guard| RecordGuard { _guard: guard })
        .map_err(|_| "Medien-Schreibsperre unterbrochen".into())
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    pub version: u32,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<BTreeSet<String>>,
    #[serde(default)]
    pub comments: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub transcripts: BTreeMap<String, crate::transcript_codec::TranscriptDto>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub transcription_failures: BTreeMap<String, Failure>,
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Failure {
    pub source_bytes: u64,
    pub source_modified: String,
    pub error: String,
}
impl Record {
    pub fn corrected_date(&self) -> Result<Option<crate::domain::CaptureTime>, String> {
        self.capture_date
            .as_deref()
            .map(|date| crate::domain::CaptureTime::parse(date, "Korrigiertes Mediendatum"))
            .transpose()
    }

    pub fn new(file: &LibraryFile) -> Self {
        Self {
            version: 3,
            file: file.as_str().into(),
            capture_date: None,
            tags: None,
            comments: Default::default(),
            transcripts: Default::default(),
            transcription_failures: Default::default(),
        }
    }
}
pub(crate) fn parse(bytes: &[u8]) -> Result<Record, String> {
    let mut record: Record = crate::metadata_fs::parse_large_yaml(bytes, 16 * 1024 * 1024)
        .map_err(|e| format!("Medien-YAML konnte nicht gelesen werden: {e}"))?;
    if record.version != 3 {
        return Err("Unbekannte Version der Medien-YAML".into());
    }
    let file = LibraryFile::new(record.file.clone())?;
    file.metadata_path()?;
    if record.capture_date.is_some()
        && !crate::domain::Media::from_library_path(
            file.as_str().into(),
            Path::new(file.as_str())
                .parent()
                .unwrap_or(Path::new(""))
                .to_string_lossy()
                .into_owned(),
        )
        .is_some_and(|m| !m.is_audio())
    {
        return Err("Datumskorrektur benötigt ein Foto oder Video".into());
    }
    record.corrected_date()?;
    if let Some(tags) = record.tags.take() {
        record.tags = Some(
            tags.iter()
                .map(|t| normalize_tag_name(t))
                .collect::<Result<_, _>>()?,
        );
    }
    for (source, transcript) in &record.transcripts {
        let source = LibraryFile::new(source.clone())?;
        if crate::domain::Media::from_audio_asset(source.as_str().into(), String::new()).is_none() {
            return Err("Transkriptquelle muss Audio oder Video sein".into());
        }
        transcript.value()?;
    }
    for (source, failure) in &record.transcription_failures {
        let source = LibraryFile::new(source.clone())?;
        if crate::domain::Media::from_audio_asset(source.as_str().into(), String::new()).is_none()
            || failure.error.chars().count() > 8192
            || failure.error.is_empty()
        {
            return Err("Ungültiger Transkriptionsfehler".into());
        }
        crate::domain::transcript::SourceVersion::new(
            failure.source_bytes,
            failure.source_modified.clone(),
        )?;
    }
    let mut comments = crate::domain::comments::CommentCatalog::default();
    for (id, audio) in &record.comments {
        comments.insert(crate::domain::comments::Comment::new(
            id.clone(),
            LibraryFile::new(audio.clone())?,
            file.clone(),
        )?)?;
    }
    record.comments = comments
        .entries()
        .values()
        .map(|c| (c.id().to_owned(), c.audio().as_str().to_owned()))
        .collect();
    for source in record
        .transcripts
        .keys()
        .chain(record.transcription_failures.keys())
    {
        if source != &record.file && !record.comments.values().any(|audio| audio == source) {
            return Err("Transkriptquelle ist dem Medien-YAML nicht zugeordnet".into());
        }
    }
    Ok(record)
}
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    if !crate::metadata_fs::check_file(path)? {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("Medien-YAML überschreitet 16 MiB".into());
    }
    Ok(Some(bytes))
}
pub(crate) fn path(
    root: &Path,
    file: &LibraryFile,
    create: bool,
) -> Result<std::path::PathBuf, String> {
    let primary = crate::metadata_fs::library_path(root, &file.metadata_path()?, false)?;
    let owner = read(&primary)?.map(|bytes| parse(&bytes)).transpose()?;
    if owner
        .as_ref()
        .is_some_and(|record| record.file == file.as_str())
    {
        return crate::metadata_fs::library_path(root, &file.metadata_path()?, create);
    }
    let alternative = file.metadata_collision_path()?;
    let candidate = crate::metadata_fs::library_path(root, &alternative, false)?;
    if let Some(bytes) = read(&candidate)? {
        if parse(&bytes)?.file != file.as_str() {
            return Err(
                "Auch der eindeutige Medien-YAML-Pfad ist fremd belegt; keine Datei geändert"
                    .into(),
            );
        }
        return crate::metadata_fs::library_path(root, &alternative, create);
    }
    let relative = if owner.is_some() {
        alternative
    } else {
        file.metadata_path()?
    };
    crate::metadata_fs::library_path(root, &relative, create)
}
pub(crate) fn write(
    root: &Path,
    file: &LibraryFile,
    record: &Record,
    expected: Option<&[u8]>,
) -> Result<(), String> {
    let guard = lock_records()?;
    write_locked(&guard, root, file, record, expected)
}
pub(crate) fn write_locked(
    _guard: &RecordGuard,
    root: &Path,
    file: &LibraryFile,
    record: &Record,
    expected: Option<&[u8]>,
) -> Result<(), String> {
    if record.file != file.as_str() {
        return Err("Medien-YAML gehört zu einer anderen Datei".into());
    }
    let mut record = parse(
        &serde_saphyr::to_string(record)
            .map_err(|e| e.to_string())?
            .into_bytes(),
    )?;
    record.version = 3;
    let bytes = serde_saphyr::to_string(&record)
        .map_err(|e| e.to_string())?
        .into_bytes();
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("Medien-YAML überschreitet 16 MiB".into());
    }
    crate::metadata_fs::atomic_write_if_current(&path(root, file, true)?, &bytes, expected)
}
pub(crate) fn visit(
    root: &Path,
    cancel: &AtomicBool,
    priority: &photosuite_application::work_priority::WorkPriority,
    mut visitor: impl FnMut(LibraryFile, Record, Vec<u8>) -> Result<(), String>,
) -> Result<(), String> {
    visit_paths(root, cancel, priority, |path| {
        let bytes = read(path)?.ok_or("Medien-YAML während Neuaufbau entfernt")?;
        let record = parse(&bytes)?;
        let file = LibraryFile::new(record.file.clone())?;
        if self::path(root, &file, false)? != path {
            return Err(format!(
                "Medien-YAML liegt am falschen Ort: {}",
                path.display()
            ));
        }
        visitor(file, record, bytes)
    })
}

pub(crate) fn visit_paths(
    root: &Path,
    cancel: &AtomicBool,
    priority: &photosuite_application::work_priority::WorkPriority,
    mut visitor: impl FnMut(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let marker = crate::metadata_fs::library_path(root, "yaml/.scan", false)?;
    let base = marker.parent().ok_or("YAML-Verzeichnis fehlt")?;
    if !base.try_exists().map_err(|e| e.to_string())? {
        return Ok(());
    }
    for entry in walkdir::WalkDir::new(base)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !e.file_name().to_string_lossy().starts_with("._"))
    {
        if cancel.load(Ordering::Relaxed) || !priority.wait_background(cancel) {
            return Err("Neuaufbau abgebrochen; Index unverändert".into());
        }
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.depth() == 1
            && entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit()))
            && !entry.file_type().is_dir()
        {
            return Err("Jahreszweig unter yaml ist kein reguläres Verzeichnis".into());
        }
        if entry.file_type().is_symlink() {
            return Err(format!(
                "Symbolischer Metadatenpfad: {}",
                entry.path().display()
            ));
        }
        if !entry.file_type().is_file() || entry.path().extension().is_none_or(|e| e != "yaml") {
            continue;
        }
        let Some(name) = entry.path().file_stem().and_then(|n| n.to_str()) else {
            continue;
        };
        let media_name = name
            .rsplit_once(".path-")
            .filter(|(_, suffix)| {
                suffix.len() == 16 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
            .map_or(name, |(name, _)| name);
        if crate::domain::Media::from_path(media_name.into(), String::new()).is_none() {
            continue;
        }
        visitor(entry.path())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_current_schema_and_field_names_are_accepted() {
        let file = LibraryFile::new("1980/09/img_19800916_035811.jpg".into()).unwrap();
        let mut record = Record::new(&file);
        record.tags = Some(["SCAN".into(), "scan".into()].into());
        let bytes = serde_saphyr::to_string(&record).unwrap();
        assert_eq!(
            parse(bytes.as_bytes()).unwrap().tags.unwrap(),
            ["scan".into()].into()
        );
        for unsupported in [
            bytes.replace("version: 3", "version: 2"),
            bytes.replace("file:", "photo:"),
            format!("{bytes}\nunknown: true\n"),
        ] {
            assert!(parse(unsupported.as_bytes()).is_err());
        }
    }
    #[test]
    fn flattened_path_collision_cannot_overwrite_another_media_record() {
        use photosuite_application::organization::CatalogRepository;
        let root = tempfile::tempdir().unwrap();
        let a = LibraryFile::new("1980/09/img_19800916_035811.jpg".into()).unwrap();
        let b = LibraryFile::new("1980/09/nested/img_19800916_035811.jpg".into()).unwrap();
        assert_eq!(a.metadata_path().unwrap(), b.metadata_path().unwrap());
        let mut record = Record::new(&a);
        record.tags = Some(["scan".into()].into());
        write(root.path(), &a, &record, None).unwrap();
        let destination = path(root.path(), &a, false).unwrap();
        let before = fs::read(&destination).unwrap();
        let repository = crate::tag_store::SqliteTags::default();
        assert!(
            repository
                .read_file_tags(root.path(), &b)
                .unwrap()
                .tags
                .is_none()
        );
        assert!(
            repository
                .write_file_tags(root.path(), &b, &["other".into()].into(), Some(&before))
                .is_err()
        );
        assert_eq!(fs::read(destination).unwrap(), before);
    }
    #[test]
    fn misplaced_sources_fail_rebuild_without_relocation_or_media_writes() {
        let root = tempfile::tempdir().unwrap();
        let file = LibraryFile::new("2026/audio/diary/aud_20261114_120000.wav".into()).unwrap();
        let old = root
            .path()
            .join("yaml")
            .join(format!("{}.yaml", file.as_str()));
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        let bytes = serde_saphyr::to_string(&Record::new(&file)).unwrap();
        fs::write(&old, &bytes).unwrap();
        assert!(
            visit(
                root.path(),
                &AtomicBool::new(false),
                &Default::default(),
                |_, _, _| Ok(())
            )
            .is_err()
        );
        assert_eq!(fs::read_to_string(old).unwrap(), bytes);
        assert!(!root.path().join(file.as_str()).exists());
        assert!(!path(root.path(), &file, false).unwrap().exists());
        assert!(!root.path().join("yaml/layout.yaml").exists());
    }
}

#[cfg(test)]
mod format_contract {
    use super::*;
    #[test]
    fn frozen_media_v3_remains_lossless_and_rejects_future_data() {
        for fixture in [
            include_bytes!("../tests/fixtures/formats/media/v3/photo.yaml").as_slice(),
            include_bytes!("../tests/fixtures/formats/media/v3/minimal.yaml").as_slice(),
            include_bytes!("../tests/fixtures/formats/media/v3/video.yaml").as_slice(),
        ] {
            let record = parse(fixture).unwrap();
            let encoded = serde_saphyr::to_string(&record).unwrap();
            let reread = parse(encoded.as_bytes()).unwrap();
            let before: serde_json::Value = serde_saphyr::from_slice(fixture).unwrap();
            let after = serde_json::to_value(reread).unwrap();
            assert_eq!(before, after);
            let directory = tempfile::tempdir().unwrap();
            let file = LibraryFile::new(record.file.clone()).unwrap();
            write(directory.path(), &file, &record, None).unwrap();
            let saved = fs::read(path(directory.path(), &file, false).unwrap()).unwrap();
            assert_eq!(
                serde_json::to_value(parse(&saved).unwrap()).unwrap(),
                before
            );
            for invalid in [
                String::from_utf8(fixture.to_vec())
                    .unwrap()
                    .replace("version: 3", "version: 999"),
                format!("{}\nfuture_field: true\n", String::from_utf8_lossy(fixture)),
            ] {
                assert!(parse(invalid.as_bytes()).is_err());
            }
        }
    }
}
