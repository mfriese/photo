//! Durable per-recording reservation and completion, independent of SQLite.
use crate::domain::{
    app_import::{RecordingId, RecordingIdentity},
    tags::LibraryFile,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub identity: RecordingIdentity,
    pub audio: LibraryFile,
    pub photo: Option<LibraryFile>,
    pub completed: bool,
}

impl Receipt {
    pub fn validate(&self) -> Result<(), String> {
        let identity = RecordingIdentity::new(
            self.identity.id.as_str(),
            &self.identity.recorded_at,
            &self.identity.audio_sha256,
            self.identity.photo_sha256.as_deref(),
        )?;
        if identity != self.identity || self.photo.is_some() != identity.photo_sha256.is_some() {
            return Err("Inkonsistente App-Importidentität".into());
        }
        let path = std::path::Path::new(self.audio.as_str());
        let date = crate::domain::comments::RecordedAt::parse(&identity.recorded_at)?;
        if crate::domain::audio_date::date_from_filename(
            path.file_stem().and_then(|s| s.to_str()).unwrap_or(""),
        )
        .is_none_or(|d| d.stamp() != date.time().stamp())
        {
            return Err("Aufnahmedatum und Zieldatei widersprechen sich".into());
        }
        if let Some(photo) = &self.photo {
            crate::domain::comments::Comment::new(
                identity.id.as_str().into(),
                self.audio.clone(),
                photo.clone(),
            )?;
        } else if path.parent()
            != Some(
                std::path::Path::new(date.time().year())
                    .join("audio/diary")
                    .as_path(),
            )
            || !path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with("aud_") && s.ends_with(".m4a"))
        {
            return Err("Ungültiges Tagebuchziel".into());
        }
        Ok(())
    }
}

pub trait ReceiptStore {
    fn pending_paths(&self) -> Result<std::collections::BTreeSet<LibraryFile>, String>;
    fn load(&self, id: &RecordingId) -> Result<Option<Receipt>, String>;
    /// Compare-and-set: existing receipts must not be silently replaced.
    fn save(&self, expected: Option<&Receipt>, next: &Receipt) -> Result<(), String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reservation {
    New(Receipt),
    Resume(Receipt),
    AlreadyImported(Receipt),
    Conflict,
}

/// Reserve physical targets before publishing media. A retry must use the original targets.
pub fn reserve(store: &dyn ReceiptStore, candidate: Receipt) -> Result<Reservation, String> {
    candidate.validate()?;
    if candidate.completed {
        return Err("Neue Reservierung ist bereits abgeschlossen".into());
    }
    if let Some(existing) = store.load(&candidate.identity.id)? {
        existing.validate()?;
        return Ok(if existing.identity != candidate.identity {
            Reservation::Conflict
        } else if existing.completed {
            Reservation::AlreadyImported(existing)
        } else {
            Reservation::Resume(existing)
        });
    }
    store.save(None, &candidate)?;
    Ok(Reservation::New(candidate))
}

/// Call only after audio/photo publication and authoritative association are confirmed.
pub fn complete(store: &dyn ReceiptStore, pending: &Receipt) -> Result<Receipt, String> {
    pending.validate()?;
    if pending.completed {
        return Err("Aufnahme bereits abgeschlossen".into());
    }
    let mut next = pending.clone();
    next.completed = true;
    store.save(Some(pending), &next)?;
    Ok(next)
}
