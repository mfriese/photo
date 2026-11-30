//! Read-only collection discovery; no decoding on the browsing path.
use crate::domain::Media;
use crate::ports::MediaRepository;
use std::path::{Path, PathBuf};
pub struct FileSystemRepository {
    pub priority: std::sync::Arc<photosuite_application::work_priority::WorkPriority>,
    pub audio: std::sync::Arc<dyn photosuite_application::diary::AudioSource>,
}
impl MediaRepository for FileSystemRepository {
    fn cached_media(&self, root: &Path) -> Result<Option<Vec<Media>>, String> {
        let database_path = crate::metadata_fs::library_path(root, crate::library_db::FILE, false)?;
        if !crate::metadata_fs::check_file(&database_path)? {
            return Ok(None);
        }
        let database = crate::library_db::Database;
        let paths = match database.collection_inventory(root)? {
            Some(paths) => paths,
            None => database.read(root, |connection| {
                let mut statement =
                    connection.prepare("SELECT path FROM media ORDER BY path DESC")?;
                let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
                rows.collect::<rusqlite::Result<Vec<_>>>()
            })?,
        };
        let media = paths
            .into_iter()
            .map(|path| {
                let file = crate::domain::tags::LibraryFile::new(path)
                    .map_err(crate::library_db::invalid)?;
                file.metadata_path().map_err(crate::library_db::invalid)?;
                let relative = Path::new(file.as_str());
                let group = relative
                    .parent()
                    .unwrap_or(Path::new(""))
                    .to_string_lossy()
                    .into_owned();
                Media::from_library_path(root.join(relative), group)
                    .ok_or_else(|| crate::library_db::invalid("Ungültiges Medium im Cache"))
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        Ok(Some(media))
    }

    fn store_collection_inventory(
        &self,
        root: &Path,
        paths: &[PathBuf],
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<(), String> {
        let _phase = crate::diagnostics::operation(root, "collection.sqlite_inventory_publish");
        crate::diagnostics::event(
            root,
            format!("collection.sqlite_inventory.begin paths={}", paths.len()),
        );
        let relative = paths
            .iter()
            .map(|path| {
                path.strip_prefix(root)
                    .map_err(|_| "Medienpfad liegt außerhalb der Bibliothek".to_owned())?
                    .to_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "Medienpfad ist nicht darstellbar".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let result =
            crate::library_db::Database.replace_collection_inventory(root, &relative, cancel);
        crate::diagnostics::event(
            root,
            format!(
                "collection.sqlite_inventory.end paths={} result={}",
                relative.len(),
                if result.is_ok() { "ok" } else { "error" }
            ),
        );
        result
    }

    fn partitions(&self, root: &Path) -> Result<Option<Vec<String>>, String> {
        if !std::fs::symlink_metadata(root).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
        {
            return Err("Bibliothek ist kein reguläres Verzeichnis".into());
        }
        let mut directories = Vec::new();
        for entry in std::fs::read_dir(root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.eq_ignore_ascii_case("yaml"))
            {
                continue;
            }
            if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                directories.push(
                    entry
                        .file_name()
                        .into_string()
                        .map_err(|_| "Nicht darstellbarer Verzeichnisname")?,
                );
            }
        }
        Ok(Some(directories))
    }
    fn scan_partition(
        &self,
        root: &Path,
        partition: &str,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> (Vec<Media>, usize) {
        if partition.eq_ignore_ascii_case("yaml") {
            return (Vec::new(), 0);
        }
        if !partition.is_empty()
            && (Path::new(partition).components().count() != 1
                || !matches!(
                    Path::new(partition).components().next(),
                    Some(std::path::Component::Normal(_))
                ))
        {
            return (Vec::new(), 1);
        }
        self.scan_directory(
            root,
            &root.join(partition),
            partition.is_empty(),
            false,
            cancel,
        )
    }

    fn scan_partition_streaming(
        &self,
        root: &Path,
        partition: &str,
        cancel: &std::sync::atomic::AtomicBool,
        emit: &mut dyn FnMut(Vec<Media>, usize, usize) -> bool,
    ) -> bool {
        if partition.eq_ignore_ascii_case("yaml")
            || (!partition.is_empty()
                && (Path::new(partition).components().count() != 1
                    || !matches!(
                        Path::new(partition).components().next(),
                        Some(std::path::Component::Normal(_))
                    )))
        {
            return emit(Vec::new(), 1, 0);
        }
        self.scan_directory_streaming(
            root,
            &root.join(partition),
            partition.is_empty(),
            false,
            cancel,
            emit,
        )
    }

    fn scan(&self, root: &Path) -> (Vec<Media>, usize) {
        self.scan_cancellable(root, &std::sync::atomic::AtomicBool::new(false))
    }
    fn scan_cancellable(
        &self,
        root: &Path,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> (Vec<Media>, usize) {
        self.scan_directory(root, root, false, true, cancel)
    }
}
impl FileSystemRepository {
    fn scan_directory_streaming(
        &self,
        root: &Path,
        directory: &Path,
        shallow: bool,
        inspect_containers: bool,
        cancel: &std::sync::atomic::AtomicBool,
        emit: &mut dyn FnMut(Vec<Media>, usize, usize) -> bool,
    ) -> bool {
        const MEDIA_BATCH_SIZE: usize = 128;
        const PROGRESS_INTERVAL: usize = 512;

        if !std::fs::symlink_metadata(directory)
            .is_ok_and(|metadata| metadata.is_dir() && !metadata.file_type().is_symlink())
        {
            return emit(Vec::new(), 1, 0);
        }
        let depth = if shallow { 1 } else { usize::MAX };
        let mut items = Vec::with_capacity(MEDIA_BATCH_SIZE);
        let mut errors = 0;
        let mut entries_seen = 0;
        for entry in walkdir::WalkDir::new(directory)
            .follow_links(false)
            .max_depth(depth)
            .sort_by(|left, right| right.file_name().cmp(left.file_name()))
            .into_iter()
            .filter_entry(|entry| {
                !(entry.path().parent() == Some(root)
                    && entry
                        .file_name()
                        .to_str()
                        .is_some_and(|name| name.eq_ignore_ascii_case("yaml")))
            })
        {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return false;
            }
            if !self.priority.wait_background(cancel) {
                return false;
            }
            entries_seen += 1;
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => {
                    errors += 1;
                    continue;
                }
            };
            if entry.file_type().is_file() {
                let path = entry.path();
                let parent = path
                    .parent()
                    .unwrap_or(root)
                    .strip_prefix(root)
                    .unwrap_or(Path::new(""));
                let group = if parent.as_os_str().is_empty() {
                    "Ohne Unterordner".into()
                } else {
                    parent.to_string_lossy().into_owned()
                };
                let media = if inspect_containers {
                    Media::from_path(path.into(), group)
                } else {
                    Media::from_library_path(path.into(), group)
                };
                if let Some(mut media) = media {
                    if media.is_video()
                        && inspect_containers
                        && self.audio.probe(path).is_ok_and(|probe| probe.audio_only)
                    {
                        media =
                            Media::from_audio_asset(path.into(), media.group().to_owned()).unwrap();
                    }
                    if crate::domain::diary::audio_year(media.group()).is_some()
                        && !media.is_audio()
                    {
                        errors += 1;
                    } else {
                        items.push(media);
                    }
                }
            }

            if items.len() >= MEDIA_BATCH_SIZE {
                items.sort_by(|a, b| b.path().cmp(a.path()));
                let batch = std::mem::take(&mut items);
                let batch_errors = std::mem::take(&mut errors);
                if !emit(batch, batch_errors, entries_seen) {
                    return false;
                }
            } else if entries_seen.is_multiple_of(PROGRESS_INTERVAL)
                && !emit(Vec::new(), std::mem::take(&mut errors), entries_seen)
            {
                return false;
            }
        }
        items.sort_by(|a, b| b.path().cmp(a.path()));
        emit(items, errors, entries_seen)
    }

    fn scan_directory(
        &self,
        root: &Path,
        directory: &Path,
        shallow: bool,
        inspect_containers: bool,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> (Vec<Media>, usize) {
        let mut items = Vec::new();
        let mut errors = 0;
        let _ = self.scan_directory_streaming(
            root,
            directory,
            shallow,
            inspect_containers,
            cancel,
            &mut |mut batch, batch_errors, _| {
                items.append(&mut batch);
                errors += batch_errors;
                true
            },
        );
        items.sort_by(|a, b| a.path().cmp(b.path()));
        (items, errors)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_media_prefers_complete_inventory_and_falls_back_to_legacy_media_rows() {
        use crate::ports::MediaRepository;
        let root = tempfile::tempdir().unwrap();
        crate::library_db::Database
            .transaction(root.path(), |transaction| {
                transaction.execute(
                    "INSERT INTO media VALUES('2024/01/old.jpg','photo','yaml/2024/01/old.jpg.yaml',NULL,NULL)",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let repository = FileSystemRepository {
            priority: Default::default(),
            audio: std::sync::Arc::new(crate::audio::NativeAudioSource {
                tool: crate::exiftool::ExifTool::development(),
            }),
        };
        let legacy = repository.cached_media(root.path()).unwrap().unwrap();
        assert_eq!(legacy.len(), 1);
        assert_eq!(legacy[0].path(), root.path().join("2024/01/old.jpg"));

        crate::library_db::Database
            .replace_collection_inventory(
                root.path(),
                &["2025/02/current.jpg".into()],
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
        let snapshot = repository.cached_media(root.path()).unwrap().unwrap();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].path(), root.path().join("2025/02/current.jpg"));
    }

    #[test]
    fn partition_stream_emits_bounded_batches_and_inspection_progress() {
        use crate::ports::MediaRepository;
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(directory.path().join("2026")).unwrap();
        for index in 0..300 {
            std::fs::write(
                directory.path().join(format!("2026/{index:04}.jpg")),
                b"fixture",
            )
            .unwrap();
        }
        let repository = FileSystemRepository {
            priority: Default::default(),
            audio: std::sync::Arc::new(crate::audio::NativeAudioSource {
                tool: crate::exiftool::ExifTool::development(),
            }),
        };
        let mut batch_sizes = Vec::new();
        let mut inspected = Vec::new();
        let mut paths = Vec::new();
        let complete = repository.scan_partition_streaming(
            directory.path(),
            "2026",
            &std::sync::atomic::AtomicBool::new(false),
            &mut |items, errors, count| {
                assert_eq!(errors, 0);
                batch_sizes.push(items.len());
                inspected.push(count);
                paths.extend(items.iter().map(|media| media.path().to_owned()));
                true
            },
        );
        assert!(complete);
        assert_eq!(batch_sizes.iter().sum::<usize>(), 300);
        assert!(batch_sizes.iter().all(|size| *size <= 128));
        assert!(batch_sizes.len() >= 3);
        assert!(inspected.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(
            paths.windows(2).all(|pair| pair[0] > pair[1]),
            "first out-of-order pair: {:?}",
            paths.windows(2).find(|pair| pair[0] <= pair[1])
        );
    }

    #[test]
    fn shallow_year_index_and_partition_scans_preserve_all_source_bytes() {
        use crate::ports::MediaRepository;
        let directory = tempfile::tempdir().unwrap();
        for year in ["2023", "2024", "2025"] {
            std::fs::create_dir_all(directory.path().join(year).join("01")).unwrap();
            std::fs::write(
                directory.path().join(year).join("01/photo.jpg"),
                b"original",
            )
            .unwrap();
        }
        std::fs::create_dir_all(directory.path().join("yaml/1980/09")).unwrap();
        std::fs::write(
            directory.path().join("yaml/1980/09/accidental.jpg"),
            b"metadata-only-tree",
        )
        .unwrap();
        std::fs::create_dir(directory.path().join("2022")).unwrap(); // Empty year remains selectable.
        std::fs::write(directory.path().join("root.jpg"), b"root-original").unwrap();
        std::os::unix::fs::symlink(
            directory.path().join("2023"),
            directory.path().join("linked"),
        )
        .unwrap();
        let repository = FileSystemRepository {
            priority: Default::default(),
            audio: std::sync::Arc::new(crate::audio::NativeAudioSource {
                tool: crate::exiftool::ExifTool::development(),
            }),
        };
        let mut years = repository.partitions(directory.path()).unwrap().unwrap();
        years.sort();
        assert_eq!(years, ["2022", "2023", "2024", "2025"]);
        let (all, errors) = repository.scan(directory.path());
        assert_eq!(errors, 0);
        assert!(
            !all.iter()
                .any(|m| m.path().starts_with(directory.path().join("yaml")))
        );
        assert!(
            repository
                .scan_partition(
                    directory.path(),
                    "yaml",
                    &std::sync::atomic::AtomicBool::new(false)
                )
                .0
                .is_empty()
        );
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let (items, errors) = repository.scan_partition(directory.path(), "2024", &cancel);
        assert_eq!(errors, 0);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].group(), "2024/01");
        let (root_items, _) = repository.scan_partition(directory.path(), "", &cancel);
        assert_eq!(root_items.len(), 1);
        assert_eq!(root_items[0].path(), directory.path().join("root.jpg"));
        assert_eq!(
            repository
                .scan_partition(directory.path(), "../outside", &cancel)
                .1,
            1
        );
        assert_eq!(
            repository
                .scan_partition(directory.path(), "linked", &cancel)
                .1,
            1
        );
        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(
            repository
                .scan_partition(directory.path(), "2025", &cancel)
                .0
                .is_empty()
        );
        for year in ["2023", "2024", "2025"] {
            assert_eq!(
                std::fs::read(directory.path().join(year).join("01/photo.jpg")).unwrap(),
                b"original"
            );
        }
        assert_eq!(
            std::fs::read(directory.path().join("root.jpg")).unwrap(),
            b"root-original"
        );
    }
    #[test]
    fn browsing_classifies_diary_by_names_without_any_container_or_metadata_reads() {
        struct NoReads;
        impl photosuite_application::diary::AudioSource for NoReads {
            fn probe(&self, _: &Path) -> Result<photosuite_application::diary::AudioProbe, String> {
                panic!("browse must not probe containers")
            }
            fn capture_time(&self, _: &Path) -> Result<crate::domain::CaptureTime, String> {
                panic!("browse must not read metadata")
            }
        }
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(directory.path().join("2023/audio/diary")).unwrap();
        std::fs::create_dir_all(directory.path().join("2023/12")).unwrap();
        let audio = directory
            .path()
            .join("2023/audio/diary/aud_20231227_225132.mp4");
        let video = directory.path().join("2023/12/img_20231227_225132.mp4");
        std::fs::write(&audio, b"audio-original").unwrap();
        std::fs::write(&video, b"video-original").unwrap();
        let sidecar = directory
            .path()
            .join("2023/audio/diary/._aud_20231227_225132.wav");
        std::fs::write(&sidecar, [0, 5, 22, 7]).unwrap();
        let repository = FileSystemRepository {
            audio: std::sync::Arc::new(NoReads),
            priority: Default::default(),
        };
        let (items, errors) = repository.scan_partition(
            directory.path(),
            "2023",
            &std::sync::atomic::AtomicBool::new(false),
        );
        assert_eq!(errors, 0);
        assert_eq!(items.len(), 2);
        assert!(items.iter().find(|m| m.path() == audio).unwrap().is_audio());
        assert!(items.iter().find(|m| m.path() == video).unwrap().is_video());
        assert_eq!(std::fs::read(audio).unwrap(), b"audio-original");
        assert_eq!(std::fs::read(video).unwrap(), b"video-original");
        assert_eq!(std::fs::read(sidecar).unwrap(), [0, 5, 22, 7]);
    }
    #[test]
    fn library_root_must_be_a_regular_directory() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("file.jpg");
        std::fs::write(&file, b"original").unwrap();
        let repository = FileSystemRepository {
            priority: Default::default(),
            audio: std::sync::Arc::new(crate::audio::NativeAudioSource {
                tool: crate::exiftool::ExifTool::development(),
            }),
        };
        assert_eq!(repository.scan(&file).1, 1);
        assert_eq!(repository.scan(&directory.path().join("missing")).1, 1);
        assert_eq!(std::fs::read(file).unwrap(), b"original");
    }
    #[test]
    fn scan_filters_and_preserves_originals() {
        let dir = tempfile::tempdir().unwrap();
        let month = dir.path().join("2024/03");
        std::fs::create_dir_all(&month).unwrap();
        for name in ["a.JPG", "b.mov", "ignore.txt"] {
            std::fs::write(month.join(name), b"original").unwrap();
        }
        let repository = FileSystemRepository {
            priority: Default::default(),
            audio: std::sync::Arc::new(crate::audio::NativeAudioSource {
                tool: crate::exiftool::ExifTool::development(),
            }),
        };
        let (items, errors) = repository.scan(dir.path());
        assert_eq!(errors, 0);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].group(), "2024/03");
        assert!(items[1].is_video());
        assert_eq!(std::fs::read(month.join("a.JPG")).unwrap(), b"original");
    }
}

#[cfg(test)]
mod flat_audio_tests {
    use super::*;
    #[test]
    fn canonical_audio_containers_load_without_metadata_or_writes() {
        struct NoReads;
        impl photosuite_application::diary::AudioSource for NoReads {
            fn probe(&self, _: &Path) -> Result<photosuite_application::diary::AudioProbe, String> {
                panic!("browse must not inspect assets")
            }
            fn capture_time(&self, _: &Path) -> Result<crate::domain::CaptureTime, String> {
                panic!("browse must not read metadata")
            }
        }
        let root = tempfile::tempdir().unwrap();
        let files = [
            "2023/audio/diary/aud_20230101_120000.mp4",
            "2023/audio/comments/com_20230101_120000.mov",
            "2023/audio/unknown.wav",
            "2023/audio/diary/old.wav",
        ];
        for path in files {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"untouched source").unwrap();
        }
        let repo = FileSystemRepository {
            audio: std::sync::Arc::new(NoReads),
            priority: Default::default(),
        };
        let (items, errors) = repo.scan_partition(
            root.path(),
            "2023",
            &std::sync::atomic::AtomicBool::new(false),
        );
        assert_eq!(errors, 0);
        assert_eq!(items.len(), 4);
        assert!(items.iter().all(|m| m.is_audio()));
        assert_eq!(
            photosuite_application::application::visible(
                &items,
                "",
                Some("2023/audio/diary"),
                false
            )
            .len(),
            2
        );
        assert_eq!(
            photosuite_application::application::visible(
                &items,
                "",
                Some("2023/audio/comments"),
                false
            )
            .len(),
            1
        );
        for file in files {
            assert_eq!(
                std::fs::read(root.path().join(file)).unwrap(),
                b"untouched source"
            );
        }
        assert!(!root.path().join("yaml").exists());
    }
}
