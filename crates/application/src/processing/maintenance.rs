//! Application tick for background processing; no window, input or repaint APIs.
use super::{
    inventory_sync::{InventorySync, Revision},
    *,
};
pub struct Input<'a> {
    pub root: Option<&'a Path>,
    pub items: &'a [Media],
    pub inventory_complete: bool,
    pub index_busy: bool,
    pub audio_active: bool,
}
pub enum UpdateError {
    Inventory(String),
    Metadata(String),
}
#[derive(Default)]
pub struct Update {
    pub audio_changed: bool,
    pub error: Option<UpdateError>,
    pub pending: bool,
}
pub struct Maintenance<'a> {
    pub audio: &'a mut crate::audio_library::Session,
    pub geo: &'a mut crate::geo_sweep::Session,
    pub queue: &'a mut QueueSession,
    pub model: &'a mut ModelSession,
    pub repeats: &'a mut Repeats,
    pub comments: &'a mut crate::comments::CommentSession,
    pub organization: &'a mut crate::organization::OrganizationSession,
    pub preparation: &'a mut crate::diary_preparation::AudioPreparation,
}
/// Cold-start readers can finish before SQLite releases a startup lock. Give each
/// blocked dependency one retry once collection publication has finished.
#[derive(Default)]
pub struct StartupRecovery {
    attempted: [bool; 3],
}

pub fn sqlite_contention(error: &str) -> bool {
    [
        "database is locked",
        "database table is locked",
        "database is busy",
        "database schema is locked",
        "SQLite-Zugriff belegt",
    ]
    .iter()
    .any(|message| error.contains(message))
}

impl StartupRecovery {
    fn take_retry(&mut self, dependency: usize, blocked: bool, error: &str) -> bool {
        if blocked && !self.attempted[dependency] && sqlite_contention(error) {
            self.attempted[dependency] = true;
            return true;
        }
        false
    }
}

impl Maintenance<'_> {
    pub fn recover_startup(
        &mut self,
        input: &Input<'_>,
        recovery: &mut StartupRecovery,
        mut retrying: impl FnMut(&'static str),
    ) {
        let Some(root) = input
            .root
            .filter(|_| input.inventory_complete && !input.index_busy)
        else {
            return;
        };
        if recovery.take_retry(
            0,
            !self.audio.loaded() && !self.audio.busy(),
            self.audio.error(),
        ) {
            self.audio.retry_current();
            retrying("audio");
        }
        if recovery.take_retry(
            1,
            !self.comments.is_loaded() && !self.comments.busy() && !self.comments.has_unsaved(),
            self.comments.error(),
        ) {
            self.comments.load_cached(root.to_owned());
            retrying("comments");
        }
        if recovery.take_retry(
            2,
            !self.organization.loading()
                && !self.organization.saving()
                && !self.organization.dirty(),
            self.organization.error(),
        ) && self.organization.open_cached(root.to_owned()).is_ok()
        {
            retrying("tags");
        }
    }

    pub fn rotate(
        &mut self,
        rotation: &mut super::rotation::Rotation,
        services: &crate::application::Services,
        input: &Input<'_>,
        seen: Option<&Revision>,
        foreground_busy: bool,
        collection: &mut crate::collection::CollectionSession,
    ) -> bool {
        use crate::runtime::MaintenanceTask;
        let allowed = !foreground_busy
            && !input.index_busy
            && !input.audio_active
            && !self.comments.has_unsaved()
            && !self.comments.is_saving()
            && !self.organization.dirty()
            && !self.organization.saving()
            && self.queue.mode() == Mode::Running;
        if let Some(mut outcome) = rotation.poll(input.root, allowed) {
            let root = input
                .root
                .expect("rotation outcome belongs to the current library");
            if let Some(journal) = outcome.journal.take() {
                self.queue.adopt_refresh(root, journal);
            }
            if let Some(refresh) = outcome.collection.take() {
                collection.publish_refresh(root.to_owned(), refresh);
            }
            if matches!(
                outcome.task,
                MaintenanceTask::AudioInventory
                    | MaintenanceTask::AudioDurations
                    | MaintenanceTask::MediaAssociations
            ) {
                self.audio.reload_projection();
            }
            rotation.last = Some(outcome);
            // Give updated inputs and projections one tick to reach the normal scheduler.
            return true;
        }
        if rotation.busy() {
            return true;
        }
        let Some((root, store)) = input.root.zip(services.maintenance_state.as_deref()) else {
            return false;
        };
        if !allowed
            || self.repeats.pending()
            || !input.inventory_complete
            || !self.queue.mode_loaded()
            || !self.comments.is_loaded()
            || self.organization.loading()
            || seen.is_none_or(|revision| revision.pending() || revision.error().is_some())
            || self.model.busy()
            || self.audio.busy()
            || !(self.audio.complete() || !self.audio.error().is_empty())
            || self.geo.busy()
            || !(self.geo.complete()
                || !self.geo.error().is_empty()
                || !self.audio.error().is_empty())
            || !rotation.due(root, store)
        {
            return false;
        }
        // Finish the active file before reserving the background lane for the daily task.
        self.queue.drain_active();
        if !self.queue.busy() {
            rotation.start(root, services);
        }
        true
    }

    pub fn advance(
        &mut self,
        input: Input<'_>,
        seen: &mut Option<Revision>,
        audio_revision: &mut u64,
    ) -> Update {
        let mut update = Update::default();
        let mut inventory_ready = false;
        if let Some(root) = input.root.filter(|_| self.comments.is_loaded()) {
            match (InventorySync {
                previous: seen,
                audio: self.audio,
                geo: self.geo,
                queue: self.queue,
            })
            .sync(
                root,
                input.items,
                self.comments.catalog(),
                input.inventory_complete,
            ) {
                Ok(ready) => inventory_ready = ready,
                Err(error) => {
                    advance_with_audio(
                        self.audio,
                        self.geo,
                        self.queue,
                        Readiness {
                            library_open: true,
                            ..Default::default()
                        },
                        self.model.busy(),
                    );
                    return Update {
                        error: Some(UpdateError::Inventory(error)),
                        pending: self.geo.busy() || self.queue.busy(),
                        ..Default::default()
                    };
                }
            }
        }
        if self.audio.complete()
            && self.geo.complete()
            && input.inventory_complete
            && !self.repeats.pending()
            && self.queue.mode() == Mode::Running
            && !self.queue.busy()
            && !self.geo.busy()
            && !self.audio.busy()
        {
            self.model.ensure_loaded();
        }
        let model = self
            .model
            .prepared()
            .filter(|_| !self.model.busy() && self.model.error().is_empty())
            .and_then(|p| {
                p.ready_path
                    .as_ref()
                    .map(|path| crate::transcription::queue::ModelChoice {
                        path: path.clone(),
                        settings: p.settings.clone(),
                    })
            });
        self.queue.set_model(model);
        self.repeats.advance(
            self.audio,
            self.geo,
            self.queue,
            self.model,
            Readiness {
                library_open: input.root.is_some(),
                inventory_complete: input.inventory_complete && inventory_ready,
                index_maintenance: input.index_busy,
                comments_ready: self.comments.is_loaded(),
                comments_pending: self.comments.has_unsaved() || self.comments.is_saving(),
                metadata_pending: self.organization.loading()
                    || self.organization.saving()
                    || self.organization.dirty(),
                audio_active: input.audio_active,
            },
        );
        if self.audio.revision() != *audio_revision {
            *audio_revision = self.audio.revision();
            update.audio_changed = true;
            if let Some(root) = input.root.filter(|_| self.audio.complete()) {
                self.comments.load_cached(root.to_owned());
                update.error = self
                    .organization
                    .open_cached(root.to_owned())
                    .err()
                    .map(UpdateError::Metadata);
                self.organization
                    .observe_media(root, input.items, input.inventory_complete);
            }
            self.preparation
                .display_hints(&self.audio.snapshot().durations);
        }
        update.pending = self.repeats.pending()
            || seen.as_ref().is_some_and(|revision| revision.busy())
            || self.queue.busy()
            || self.geo.busy()
            || self.audio.busy()
            || (input.root.is_some()
                && self.queue.mode() == Mode::Running
                && self.queue.held()
                && self.queue.error().is_empty()
                && self.model.error().is_empty()
                && self.audio.complete()
                && self.geo.complete()
                && input.inventory_complete
                && inventory_ready
                && !input.index_busy
                && !input.audio_active
                && self.comments.is_loaded()
                && !self.comments.is_saving()
                && !self.comments.has_unsaved()
                && !self.organization.loading()
                && !self.organization.saving()
                && !self.organization.dirty());
        update
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_only_temporary_contention_once_per_dependency_and_only_when_blocked() {
        let mut recovery = StartupRecovery::default();
        assert!(!recovery.take_retry(0, true, "database disk image is malformed"));
        assert!(!recovery.take_retry(0, false, "database is locked"));
        assert!(recovery.take_retry(
            0,
            true,
            "Bibliotheksindex konnte nicht geöffnet werden: database is locked"
        ));
        assert!(!recovery.take_retry(0, true, "database is locked"));
        assert!(recovery.take_retry(1, true, "SQLite-Zugriff belegt: Zeitlimit erreicht"));
    }
}
