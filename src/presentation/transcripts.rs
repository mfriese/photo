//! Read a snapshot of the native audio player's visible recordings.
#[cfg(target_os = "macos")]
use eframe::egui;
#[cfg(any(test, target_os = "macos"))]
use {
    crate::domain::{CaptureTime, comments::CommentCatalog, tags::LibraryFile},
    std::{
        collections::BTreeMap,
        path::{Path, PathBuf},
        sync::atomic::{AtomicBool, Ordering},
    },
};

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn photosuite_audio_transcript_open(
        period: *const std::ffi::c_char,
        paths: *const *const std::ffi::c_char,
        dates: *const f64,
        count: usize,
    ) -> i32;
    fn photosuite_audio_transcript_take(
        context: *mut std::ffi::c_void,
        visit: extern "C" fn(*mut std::ffi::c_void, *const std::ffi::c_char, f64),
    ) -> u64;
    fn photosuite_audio_transcript_active(request: u64) -> i32;
    fn photosuite_audio_transcript_publish(
        request: u64,
        text: *const u8,
        length: usize,
        status: *const std::ffi::c_char,
    );
    fn photosuite_audio_transcript_close();
}

#[cfg(target_os = "macos")]
type Clip = (PathBuf, Option<CaptureTime>);

#[cfg(target_os = "macos")]
extern "C" fn capture_clip(
    context: *mut std::ffi::c_void,
    path: *const std::ffi::c_char,
    civil: f64,
) {
    use std::{
        ffi::{CStr, OsStr},
        os::unix::ffi::OsStrExt,
    };
    // The native function calls this synchronously with a live vector and pathname.
    let clips = unsafe { &mut *context.cast::<Vec<Clip>>() };
    if !path.is_null() {
        let path = unsafe { CStr::from_ptr(path) };
        let date = civil
            .is_finite()
            .then(|| CaptureTime::from_civil_seconds(civil as i64, "Audiowiedergabe").ok())
            .flatten();
        clips.push((PathBuf::from(OsStr::from_bytes(path.to_bytes())), date));
    }
}

#[derive(Default)]
pub(super) struct Window {
    #[cfg(target_os = "macos")]
    loading: Option<Loading>,
}

#[cfg(target_os = "macos")]
struct Loading {
    request: u64,
    cancel: std::sync::Arc<AtomicBool>,
    reply: std::sync::mpsc::Receiver<Option<Document>>,
}

#[cfg(target_os = "macos")]
impl Drop for Loading {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Window {
    pub(super) fn open_gallery(
        &mut self,
        timeline: Option<&crate::domain::diary_timeline::DiaryTimeline>,
        group: &str,
    ) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        {
            use std::{ffi::CString, os::unix::ffi::OsStrExt};
            let label = timeline
                .map(crate::audio_labels::timeline_label)
                .unwrap_or_else(|| {
                    if group == "all" {
                        "Alles".into()
                    } else {
                        group.into()
                    }
                });
            let period = CString::new(label).map_err(|error| error.to_string())?;
            let clips = timeline.map_or(&[][..], |timeline| timeline.clips());
            let paths = clips
                .iter()
                .map(|clip| CString::new(clip.path().as_os_str().as_bytes()))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| error.to_string())?;
            let pointers: Vec<_> = paths.iter().map(|path| path.as_ptr()).collect();
            let dates: Vec<_> = clips
                .iter()
                .map(|clip| {
                    clip.captured()
                        .map_or(f64::NAN, |date| date.civil_seconds() as f64)
                })
                .collect();
            if unsafe {
                photosuite_audio_transcript_open(
                    period.as_ptr(),
                    pointers.as_ptr(),
                    dates.as_ptr(),
                    clips.len(),
                )
            } != 0
            {
                return Err("Transkriptfenster konnte nicht geöffnet werden.".into());
            }
            self.loading = None;
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (timeline, group);
            Err("Transkriptfenster nur unter macOS verfügbar.".into())
        }
    }

    pub(super) fn close(&mut self) {
        #[cfg(target_os = "macos")]
        {
            self.loading = None;
            unsafe { photosuite_audio_transcript_close() };
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn poll(
        &mut self,
        ctx: &egui::Context,
        root: Option<&Path>,
        catalog: &CommentCatalog,
        audio_source: std::sync::Arc<dyn photosuite_application::diary::AudioSource>,
    ) {
        let mut clips = Vec::<Clip>::new();
        let request = unsafe {
            photosuite_audio_transcript_take((&mut clips as *mut Vec<Clip>).cast(), capture_clip)
        };
        if request != 0 {
            self.loading = None;
            let Some(root) = root else {
                publish(request, "", "Keine Sammlung geöffnet.");
                return;
            };
            let (sources, invalid) = select_sources(root, clips, catalog);
            let root = root.to_owned();
            let cancel = std::sync::Arc::new(AtomicBool::new(false));
            let (sender, reply) = std::sync::mpsc::channel();
            let worker_cancel = cancel.clone();
            let repaint = ctx.clone();
            match std::thread::Builder::new()
                .name("audio-transcripts".into())
                .spawn(move || {
                    let result = collect(&root, sources, invalid, &worker_cancel, |path| {
                        audio_source.capture_time(path).ok()
                    });
                    let _ = sender.send(result);
                    repaint.request_repaint();
                }) {
                Ok(_) => {
                    self.loading = Some(Loading {
                        request,
                        cancel,
                        reply,
                    })
                }
                Err(_) => publish(request, "", "Transkripte konnten nicht geladen werden."),
            }
        }
        let Some(loading) = &self.loading else { return };
        let request = loading.request;
        if unsafe { photosuite_audio_transcript_active(request) } == 0 {
            self.loading = None;
            return;
        }
        match loading.reply.try_recv() {
            Ok(Some(document)) => {
                let status = if document.failed != 0 {
                    format!("Lesefehler bei {} Aufnahmen.", document.failed)
                } else if document.text.is_empty() {
                    "Keine Transkripte in dieser Auswahl.".into()
                } else {
                    String::new()
                };
                publish(request, &document.text, &status);
                self.loading = None;
            }
            Ok(None) => self.loading = None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                publish(request, "", "Transkripte konnten nicht geladen werden.");
                self.loading = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn publish(request: u64, text: &str, status: &str) {
    let status = std::ffi::CString::new(status).expect("fixed status text");
    unsafe {
        photosuite_audio_transcript_publish(request, text.as_ptr(), text.len(), status.as_ptr())
    };
}

#[cfg(any(test, target_os = "macos"))]
struct Source {
    audio: LibraryFile,
    date: Option<CaptureTime>,
    is_comment: bool,
}

#[cfg(any(test, target_os = "macos"))]
type Sources = BTreeMap<LibraryFile, Vec<Source>>;

#[cfg(any(test, target_os = "macos"))]
fn select_sources(
    root: &Path,
    clips: Vec<(PathBuf, Option<CaptureTime>)>,
    catalog: &CommentCatalog,
) -> (Sources, usize) {
    let mut sources = Sources::new();
    let mut invalid = 0;
    for (path, date) in clips {
        let Some(audio) = path
            .strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
            .and_then(|path| LibraryFile::new(path.into()).ok())
        else {
            invalid += 1;
            continue;
        };
        let is_comment = crate::domain::diary::recording_kind(Path::new(audio.as_str()))
            == Some(crate::domain::diary::AudioKind::Comments);
        let owner = if is_comment {
            let Some(comment) = catalog.by_audio(&audio) else {
                invalid += 1;
                continue;
            };
            comment.photo().clone()
        } else {
            audio.clone()
        };
        sources.entry(owner).or_default().push(Source {
            audio,
            date,
            is_comment,
        });
    }
    (sources, invalid)
}

#[cfg(any(test, target_os = "macos"))]
struct Document {
    text: String,
    failed: usize,
}

#[cfg(any(test, target_os = "macos"))]
fn read_record(
    root: &Path,
    owner: &LibraryFile,
) -> Result<Option<crate::media_records_fs::Record>, String> {
    use crate::media_records_fs;
    let path = media_records_fs::path(root, owner, false)?;
    let Some(bytes) = media_records_fs::read(&path)? else {
        return Ok(None);
    };
    let record = media_records_fs::parse(&bytes)?;
    if record.file != owner.as_str() {
        return Err("Medien-YAML gehört zu einer anderen Datei".into());
    }
    Ok(Some(record))
}

#[cfg(any(test, target_os = "macos"))]
fn photo_date(
    root: &Path,
    owner: &LibraryFile,
    record: &crate::media_records_fs::Record,
) -> Option<CaptureTime> {
    use photosuite_application::photo_context::ContextPhotoSource;
    record.corrected_date().ok().flatten().or_else(|| {
        let path = crate::metadata_fs::library_path(root, owner.as_str(), false).ok()?;
        crate::context_photos::PhotoContextAdapter
            .captured_at(&path)
            .ok()
    })
}

#[cfg(any(test, target_os = "macos"))]
fn collect(
    root: &Path,
    sources: Sources,
    mut failed: usize,
    cancel: &AtomicBool,
    diary_date: impl Fn(&Path) -> Option<CaptureTime>,
) -> Option<Document> {
    let _operation = crate::diagnostics::operation(root, "audio.transcripts.load");
    let mut entries = Vec::new();
    for (owner, group) in sources {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let mut record = match read_record(root, &owner) {
            Ok(Some(record)) => record,
            Ok(None) => continue,
            Err(_) => {
                failed += group.len();
                continue;
            }
        };
        let mut comment_date = None;
        for source in group {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let Some(transcript) = record.transcripts.remove(source.audio.as_str()) else {
                continue;
            };
            // The per-media parser already validated every transcript in the record.
            let text = transcript.into_text();
            if text.is_empty() {
                continue;
            }
            let date = if source.is_comment {
                comment_date
                    .get_or_insert_with(|| photo_date(root, &owner, &record))
                    .clone()
            } else {
                source.date.or_else(|| {
                    let path = crate::metadata_fs::library_path(root, source.audio.as_str(), false)
                        .ok()?;
                    if !crate::metadata_fs::check_file(&path).ok()? {
                        return None;
                    }
                    diary_date(&path)
                })
            };
            entries.push((date, source.audio, text));
        }
    }
    if failed != 0 {
        crate::diagnostics::event(
            root,
            format!("audio.transcripts.read_failed count={failed}"),
        );
    }
    entries.sort_unstable_by(|(a, a_file, _), (b, b_file, _)| {
        a.is_none()
            .cmp(&b.is_none())
            .then_with(|| {
                a.as_ref()
                    .map(CaptureTime::civil_seconds)
                    .cmp(&b.as_ref().map(CaptureTime::civil_seconds))
            })
            .then_with(|| a_file.cmp(b_file))
    });
    let mut text = String::new();
    let mut previous_day = String::new();
    for (date, _, transcript) in entries {
        let day = date.map_or_else(|| "Datum unbekannt".into(), |date| date.date_label());
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        if day != previous_day {
            text.push_str("=== ");
            text.push_str(&day);
            text.push_str(" ===\n\n");
            previous_day = day;
        }
        text.push_str(&transcript);
    }
    Some(Document { text, failed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{
            comments::Comment,
            transcript::{SourceVersion, Transcript, TranscriptStatus},
        },
        media_records_fs::{self, Record},
        transcript_codec::TranscriptDto,
    };

    fn file(path: &str) -> LibraryFile {
        LibraryFile::new(path.into()).unwrap()
    }

    fn date(value: &str) -> Option<CaptureTime> {
        Some(CaptureTime::parse(value, "Test").unwrap())
    }

    fn add_text(record: &mut Record, audio: &LibraryFile, text: &str) {
        let transcript = Transcript::new(
            SourceVersion::new(1, "123".into()).unwrap(),
            TranscriptStatus::Complete,
            "tiny".into(),
            "de".into(),
            text.into(),
            vec![],
        )
        .unwrap();
        record.transcripts.insert(
            audio.as_str().into(),
            TranscriptDto::from_value(&transcript),
        );
    }

    #[test]
    fn selected_transcripts_use_corrected_photo_dates_and_share_daily_markers() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let diary = file("2024/audio/diary/aud_20240814_081500.wav");
        let later = file("2024/audio/diary/aud_20240815_081500.wav");
        let missing = file("2024/audio/diary/aud_20240816_081500.wav");
        let photo = file("2023/10/img_20231011_120000.jpg");
        let audio = file("2026/audio/comments/com_20261201_101000.wav");
        let excluded = file("2026/audio/comments/com_20261201_101001.wav");
        let mut catalog = CommentCatalog::default();
        let mut photo_record = Record::new(&photo);
        photo_record.capture_date = Some("2024:08:14 12:00:00".into());
        for (index, (file, text)) in [(&audio, "Fotokommentar"), (&excluded, "Ausgefiltert")]
            .into_iter()
            .enumerate()
        {
            let id = format!("00000000-0000-0000-0000-{index:012}");
            catalog
                .insert(Comment::new(id.clone(), file.clone(), photo.clone()).unwrap())
                .unwrap();
            photo_record.comments.insert(id, file.as_str().into());
            add_text(&mut photo_record, file, text);
        }
        media_records_fs::write(root, &photo, &photo_record, None).unwrap();
        for (file, text) in [(&diary, "Tagebuch am Morgen"), (&later, "Nächster Tag")] {
            let mut record = Record::new(file);
            add_text(&mut record, file, text);
            media_records_fs::write(root, file, &record, None).unwrap();
        }

        let (sources, invalid) = select_sources(
            root,
            vec![
                (root.join(later.as_str()), date("2024:08:15 08:15:00")),
                (root.join(audio.as_str()), date("2026:12:01 10:10:00")),
                (root.join(missing.as_str()), date("2024:08:16 08:15:00")),
                (root.join(diary.as_str()), date("2024:08:14 08:15:00")),
            ],
            &catalog,
        );
        let result = collect(root, sources, invalid, &AtomicBool::new(false), |_| None).unwrap();
        assert_eq!(result.failed, 0);
        assert_eq!(
            result.text,
            "=== 14.08.2024 ===\n\nTagebuch am Morgen\n\nFotokommentar\n\n=== 15.08.2024 ===\n\nNächster Tag"
        );
    }

    #[test]
    fn unreadable_record_preserves_other_transcripts_and_unknown_dates() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let audio = file("2024/audio/diary/aud_20240814_081500.wav");
        let broken = file("2024/audio/diary/aud_20240815_081500.wav");
        let mut record = Record::new(&audio);
        add_text(&mut record, &audio, "Grüße\nZweite Zeile");
        media_records_fs::write(root, &audio, &record, None).unwrap();
        let path = media_records_fs::path(root, &broken, true).unwrap();
        std::fs::write(path, "defekt").unwrap();
        let (sources, invalid) = select_sources(
            root,
            vec![
                (root.join(audio.as_str()), None),
                (root.join(broken.as_str()), None),
            ],
            &CommentCatalog::default(),
        );
        let result = collect(root, sources, invalid, &AtomicBool::new(false), |_| None).unwrap();
        assert_eq!(result.failed, 1);
        assert_eq!(
            result.text,
            "=== Datum unbekannt ===\n\nGrüße\nZweite Zeile"
        );
    }
}
