//! Import an independently validated, staged app recording through existing media ports.
use super::receipts::{Receipt, ReceiptStore, Reservation, complete, reserve};
use crate::{
    comments::{CommentRepository, commit_comment as commit, load_catalog as load},
    domain::{
        CaptureTime, Media,
        app_import::RecordingIdentity,
        comments::{Comment, RecordedAt},
        tags::LibraryFile,
    },
    duplicates::{Comparison, DuplicateImages},
    import::ImportAdapter,
};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

pub struct StagedRecording {
    pub identity: RecordingIdentity,
    pub audio: PathBuf,
    pub photo: Option<(PathBuf, CaptureTime)>,
}

pub struct Publisher<'a> {
    pub root: &'a Path,
    pub receipts: &'a dyn ReceiptStore,
    pub importer: &'a dyn ImportAdapter,
    pub duplicates: &'a dyn DuplicateImages,
    pub comments: &'a dyn CommentRepository,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Imported,
    AlreadyImported,
    Conflict,
}

impl Publisher<'_> {
    fn relative(&self, path: &Path) -> Result<LibraryFile, String> {
        LibraryFile::new(
            path.strip_prefix(self.root)
                .map_err(|_| "Ziel außerhalb der Bibliothek")?
                .to_str()
                .ok_or("Ungültiger Zielpfad")?
                .into(),
        )
    }

    fn close_time(&self, date: &CaptureTime, target: &Path) -> bool {
        CaptureTime::from_photo_filename(target.file_stem().and_then(|s| s.to_str()).unwrap_or(""))
            .is_some_and(|d| d.civil_seconds().abs_diff(date.civil_seconds()) <= 2)
    }

    fn same_photo(&self, source: &Path, date: &CaptureTime, target: &Path) -> Result<bool, String> {
        if self.importer.identical(source, target)? {
            return Ok(true);
        }
        Ok(matches!(
            self.duplicates.compare(source, target),
            Ok(Comparison::Identical)
        ) || (self.close_time(date, target)
            && self
                .duplicates
                .similar_for_app_import(source, target)
                .unwrap_or(false)))
    }

    fn destination(
        &self,
        staged: &StagedRecording,
        cancel: &AtomicBool,
    ) -> Result<Receipt, String> {
        let reserved = self.receipts.pending_paths()?;
        let time = RecordedAt::parse(&staged.identity.recorded_at)?;
        let media =
            Media::from_path(staged.audio.clone(), String::new()).ok_or("Ungültige Audioquelle")?;
        let mut audio = None;
        for suffix in 0..10000 {
            let path = if staged.photo.is_some() {
                time.target(self.root, suffix)
            } else {
                time.time().target(self.root, &media, suffix)
            };
            let relative = self.relative(&path)?;
            if !reserved.contains(&relative) && !self.importer.exists(&path)? {
                audio = Some(relative);
                break;
            }
        }
        let audio = audio.ok_or("Kein freier Audio-Zielpfad")?;
        let photo = if let Some((source, date)) = &staged.photo {
            let media = Media::from_path(source.clone(), String::new())
                .filter(Media::is_photo)
                .ok_or("Ungültige Fotoquelle")?;
            let mut matching = None;
            let mut near = None;
            let mut ambiguous = false;
            // Byte equality wins globally; exact pixels and conservative visual similarity
            // use the narrow, original local capture-time window.
            for existing in self
                .importer
                .discover_cancellable(self.root, cancel)?
                .into_iter()
                .filter(Media::is_photo)
            {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Import abgebrochen".into());
                }
                if self.importer.identical(source, existing.path())? {
                    matching = Some(self.relative(existing.path())?);
                    break;
                }
                if !self.close_time(date, existing.path()) {
                    continue;
                }
                if matches!(
                    self.duplicates.compare(source, existing.path()),
                    Ok(Comparison::Identical)
                ) {
                    matching = Some(self.relative(existing.path())?);
                } else if matching.is_none()
                    && self
                        .duplicates
                        .similar_for_app_import(source, existing.path())
                        .unwrap_or(false)
                {
                    if near.is_some() {
                        ambiguous = true;
                    } else {
                        near = Some(self.relative(existing.path())?);
                    }
                }
            }
            if matching.is_none() && !ambiguous {
                matching = near;
            }
            if matching.is_none() {
                for suffix in 0..10000 {
                    let path = date.target(self.root, &media, suffix);
                    let relative = self.relative(&path)?;
                    if !reserved.contains(&relative) && !self.importer.exists(&path)? {
                        matching = Some(relative);
                        break;
                    }
                }
            }
            Some(matching.ok_or("Kein freier Foto-Zielpfad")?)
        } else {
            None
        };
        Ok(Receipt {
            identity: staged.identity.clone(),
            audio,
            photo,
            completed: false,
        })
    }

    pub fn publish(
        &self,
        staged: &StagedRecording,
        cancel: &AtomicBool,
    ) -> Result<Outcome, String> {
        if staged.identity.photo_sha256.is_some() != staged.photo.is_some() {
            return Err("Fotoquelle fehlt oder ist unerwartet".into());
        }
        if cancel.load(Ordering::Relaxed) {
            return Err("Import abgebrochen".into());
        }
        let previous = self.receipts.load(&staged.identity.id)?;
        let candidate = match previous {
            Some(previous) => {
                if staged.identity != previous.identity {
                    return Ok(Outcome::Conflict);
                }
                if previous.completed {
                    return Ok(Outcome::AlreadyImported);
                }
                previous
            }
            None => {
                // A locally recorded comment can already own this UUID without an app receipt.
                let current = load(self.comments, self.root, cancel)?;
                if current
                    .catalog
                    .entries()
                    .contains_key(staged.identity.id.as_str())
                {
                    return Ok(Outcome::Conflict);
                }
                self.destination(staged, cancel)?
            }
        };
        let reservation = reserve(self.receipts, candidate)?;
        let pending = match reservation {
            Reservation::New(r) | Reservation::Resume(r) => r,
            Reservation::AlreadyImported(_) => return Ok(Outcome::AlreadyImported),
            Reservation::Conflict => return Ok(Outcome::Conflict),
        };
        let current = if let Some(photo) = &pending.photo {
            let comment = Comment::new(
                staged.identity.id.as_str().into(),
                pending.audio.clone(),
                photo.clone(),
            )?;
            let current = load(self.comments, self.root, cancel)?;
            if current
                .catalog
                .entries()
                .get(comment.id())
                .is_some_and(|old| !old.same_recording(&comment))
                || current
                    .catalog
                    .by_audio(comment.audio())
                    .is_some_and(|old| !old.same_recording(&comment))
            {
                return Ok(Outcome::Conflict);
            }
            Some((comment, current))
        } else {
            None
        };
        if let (Some((source, date)), Some(photo)) = (&staged.photo, &pending.photo) {
            let target = self.root.join(photo.as_str());
            if self.importer.exists(&target)? {
                if !self.same_photo(source, date, &target)? {
                    return Err("Reserviertes Foto stimmt nicht mehr überein".into());
                }
            } else {
                self.importer
                    .copy_verified(source, &target, cancel, &|_| {})?;
            }
        }
        let target = self.root.join(pending.audio.as_str());
        if self.importer.exists(&target)? {
            if !self.importer.identical(&staged.audio, &target)? {
                return Err("Reservierte Audiodatei stimmt nicht mehr überein".into());
            }
        } else {
            self.importer
                .copy_verified(&staged.audio, &target, cancel, &|_| {})?;
        }
        if let Some((comment, current)) = current {
            commit(
                self.comments,
                self.root,
                &comment,
                &current.catalog,
                current.revision.as_deref(),
            )?;
        }
        complete(self.receipts, &pending)?;
        Ok(Outcome::Imported)
    }
}
