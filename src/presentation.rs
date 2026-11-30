mod audio_header;
mod badges;
mod captions;
mod chrome;
mod comments;
mod date_correction;
mod diary;
mod filter_breadcrumbs;
mod gallery;
mod icons;
mod inline_recording;
mod library;
mod menu;
mod photo_location;
mod place_tree;
mod processing_ui;
mod shortcut_overlay;
mod startup;
mod tag_filter;
mod tags;
mod transcription_control;
mod viewer;
mod wall;
use crate::domain::Media;
use eframe::egui;
use std::path::PathBuf;
const INVENTORY_FACET_REFRESH_INTERVAL: usize = 4096;
#[cfg(test)]
use std::sync::mpsc;
pub struct Suite {
    date_corrections: photosuite_application::date_correction::Session,
    date_editor: Option<date_correction::Editor>,
    date_projection_revision: u64,
    processing_repeats: photosuite_application::processing::Repeats,
    audio_library: photosuite_application::audio_library::Session,
    transcription_queue: photosuite_application::transcription::queue::QueueSession,
    transcription_seen: Option<photosuite_application::processing::inventory_sync::Revision>,
    transcription_complete: bool,
    transcription: photosuite_application::transcription::ModelSession,
    geodata: photosuite_application::geodata::Session,
    photo_location: photosuite_application::photo_location::Session,
    location_open: bool,
    geo_markers: photosuite_application::media_geo::Catalog,
    geo_sweep: photosuite_application::geo_sweep::Session,
    place_filter: photosuite_application::place_filter::Session,
    place_scope: Option<(Option<PathBuf>, Option<String>)>,
    place_refresh: Option<(bool, bool)>,
    place_dataset: Option<String>,
    place_options: Option<library::PlaceOptionsCache>,
    index_maintenance: photosuite_application::library_index::Session,
    settings_view: crate::options_ui::SettingsView,
    gallery: gallery::GalleryState,
    comments: photosuite_application::comments::CommentSession,
    comment_view: comments::CommentView,
    record_photo: Option<usize>,
    known_media: std::collections::HashSet<PathBuf>,
    media_dates: photosuite_application::media_dates::MediaDates,
    media_counts: photosuite_application::collection::MediaCounts,
    native_menu: Option<Box<dyn crate::desktop_menu::DesktopMenu>>,
    focus_search: bool,
    search_open: bool,
    help_open: bool,
    audio_library_revision: u64,
    audio_header: audio_header::AudioHeader,
    audio_preparation: photosuite_application::diary_preparation::AudioPreparation,
    viewer_audio: audio_header::AudioHeader,
    organization: photosuite_application::organization::OrganizationSession,
    tag_view: tags::TagView,
    diary: photosuite_application::diary::DiarySession,
    diary_catalog: photosuite_application::diary::DiaryCatalog,
    remember_after_scan: bool,
    viewer_fullscreen: bool,
    storyboard: crate::storyboard_ui::StoryboardView,
    preferences: photosuite_application::preferences::Preferences,
    persistence: Option<photosuite_application::preferences::Persistence>,
    library_settings: photosuite_application::preferences::LibrarySettings,
    startup: Option<photosuite_application::preferences::StartupPreferences>,
    preferences_error: String,
    options_open: bool,
    import_panel: crate::import_ui::ImportPanel,
    duplicate_dialog: crate::duplicates_ui::DuplicateDialog,
    bindings: crate::command_bindings::CommandBindings,
    write_exif: bool,
    editor: photosuite_application::editing::EditingSession,
    services: crate::application::Services,
    root: Option<PathBuf>,
    items: Vec<Media>,
    all_media_indices: std::sync::Arc<Vec<usize>>,
    media_indexed_item_count: usize,
    query: String,
    group: Option<String>,
    size: usize,
    selected: Option<usize>,
    highlighted_photo: Option<PathBuf>,
    scroll_to_photo: Option<PathBuf>,
    collection: photosuite_application::collection::CollectionSession,
    status: String,
    videos_only: bool,
    square_previews: bool,
    show_library: bool,
    diagnostics_last_heartbeat: std::time::Instant,
    diagnostics_processing_state: String,
}
impl Suite {
    fn load(&mut self, path: PathBuf) {
        self.load_path(path, true);
    }
    fn load_path(&mut self, path: PathBuf, remember: bool) {
        self.load_library(path, remember, false);
    }
    fn load_library(&mut self, path: PathBuf, remember: bool, refresh_tags: bool) {
        let path = if path.is_absolute() {
            path
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(&path))
                .unwrap_or(path)
        };
        use photosuite_application::library_opening::{LibraryOpening, OpenError};
        let switched = self.root.as_ref() != Some(&path);
        let result = LibraryOpening {
            comments: &mut self.comments,
            organization: &mut self.organization,
            processing: &mut self.processing_repeats,
            transcription: &mut self.transcription_queue,
            geo_sweep: &mut self.geo_sweep,
            places: &mut self.place_filter,
            audio_preparation: &mut self.audio_preparation,
            dates: &mut self.date_corrections,
            audio_library: &mut self.audio_library,
            diary: &mut self.diary,
            diary_catalog: &mut self.diary_catalog,
            settings: &mut self.library_settings,
            collection: &mut self.collection,
            index: &mut self.index_maintenance,
            location: &mut self.photo_location,
            startup: self.startup.as_mut(),
        }
        .open(
            path.clone(),
            self.root.as_deref(),
            refresh_tags,
            &self.services,
        );
        match result {
            Ok(opened) => {
                if opened.tags_reloaded {
                    self.tag_view.clear_scope();
                }
            }
            Err(OpenError::RecordingPending) => {
                self.status = "Bitte die Audioaufnahme zuerst speichern oder verwerfen".into();
                self.comments.show();
                return;
            }
            Err(OpenError::Catalog(error)) => {
                self.status = error;
                self.tag_view.open = true;
                return;
            }
        }
        if switched {
            self.location_open = false;
        }
        self.place_scope = None;
        self.place_refresh = None;
        self.place_options = None;
        self.transcription_seen = None;
        self.transcription_complete = false;
        self.date_editor = None;
        self.date_projection_revision = 0;
        self.persist_preferences();
        self.preferences.library_scope = None;
        self.storyboard.clear();
        self.remember_after_scan = !remember;
        self.root = Some(path.clone());
        crate::diagnostics::event(
            &path,
            format!("library.open refresh_tags={refresh_tags} switched={switched}"),
        );
        if remember {
            self.preferences.remember_library(path.clone());
            self.persist_preferences();
        }
        self.items.clear();
        self.all_media_indices = std::sync::Arc::new(Vec::new());
        self.media_indexed_item_count = 0;
        self.gallery.selection.clear();
        self.gallery.removed.clear();
        self.gallery.deferred.clear();
        self.known_media.clear();
        self.media_dates.clear();
        self.geo_markers.clear();
        self.media_counts = Default::default();
        self.highlighted_photo = None;
        self.scroll_to_photo = None;
        self.selected = None;
        self.group = None;
        self.status = "Sammlung wird gelesen …".into();
    }
    fn execute(&mut self, command: crate::commands::Command, ctx: &egui::Context) {
        let Some(index) = self.selected else {
            return;
        };
        self.execute_for(command, index, ctx);
    }
    fn execute_for(
        &mut self,
        command: crate::commands::Command,
        index: usize,
        ctx: &egui::Context,
    ) {
        if self.date_corrections.pending_target().is_some() {
            self.status = "Datei wird gerade einsortiert …".into();
            return;
        }
        let Some(media) = self.items.get(index) else {
            self.selected = None;
            self.storyboard.clear();
            return;
        };
        if !command.available_for(media) {
            return;
        }
        if command == crate::commands::Command::CorrectDate {
            let media = media.clone();
            if !media.is_audio() && !self.date_corrections.busy() && !self.comments.is_open() {
                self.open_date_correction(&media);
            }
            return;
        }
        if command == crate::commands::Command::PlayVideo {
            if let Err(error) = photosuite_application::playback::play_with_audio(
                media,
                self.services.video_player.as_ref(),
                self.services.audio_player.as_ref(),
            ) {
                self.status = error;
            }
            return;
        }
        let context = ctx.clone();
        match self.editor.execute(
            command,
            media,
            self.write_exif,
            self.services.orientation_writer.clone(),
            move || context.request_repaint(),
        ) {
            Ok(()) if self.editor.is_saving() => {
                self.status = "EXIF-Ausrichtung wird gespeichert …".into()
            }
            Ok(()) => {}
            Err(error) => self.status = error,
        }
    }
    fn local_media_commands(&mut self, ctx: &egui::Context) -> Vec<crate::commands::Command> {
        if self.native_menu.is_some() && !self.viewer_fullscreen {
            Vec::new()
        } else {
            self.bindings.shortcuts(
                ctx,
                self.selected.is_some()
                    && !self.editor.is_saving()
                    && self.date_editor.is_none()
                    && !self.options_open
                    && !self.duplicate_dialog.visible
                    && !self.duplicate_dialog.running()
                    && !self.import_panel.visible
                    && !self.comments.is_open()
                    && !self.tag_view.open
                    && self.gallery.pending.is_none()
                    && !self.gallery.job.running()
                    && self.gallery.report.is_none()
                    && self.settings_ready(),
            )
        }
    }
    fn settings_ready(&self) -> bool {
        self.startup
            .as_ref()
            .is_none_or(|startup| !startup.waiting())
            && !self.library_settings.is_loading()
    }
    fn snapshot(&self) -> photosuite_application::preferences::Preferences {
        let mut p = self.preferences.clone();
        p.preview_size = self.size;
        p.square_previews = self.square_previews;
        p.show_library = self.show_library;
        p.videos_only = self.videos_only;
        p.write_exif = self.write_exif;
        p.shortcuts = self.bindings.export();
        p
    }
    fn apply_preferences(&mut self, p: photosuite_application::preferences::Preferences) {
        self.size = p.preview_size;
        self.square_previews = p.square_previews;
        self.show_library = p.show_library;
        self.videos_only = p.videos_only;
        self.write_exif = p.write_exif;
        self.preferences = p;
    }
    fn settings(&mut self, ctx: &egui::Context) {
        let library_ready = self.settings_ready();
        let mut p = self.snapshot();
        let index_action = crate::options_ui::show(
            ctx,
            &mut self.options_open,
            &mut p,
            &mut self.settings_view,
            crate::options_ui::SettingsContext {
                library_ready,
                index: Some(&mut self.index_maintenance),
                root: self.root.as_deref(),
                can_rebuild_index: !self.comments.busy()
                    && !self.comments.has_unsaved()
                    && !self.organization.dirty()
                    && !self.organization.saving()
                    && !self.transcription_queue.busy(),
                transcription: Some(&mut self.transcription),
                geodata: Some(&mut self.geodata),
                saving: self.editor.is_saving(),
                bindings: &mut self.bindings.visible,
                error: &self.preferences_error,
                comments: crate::options_ui::CommentIndexStatus {
                    available: self.comments.can_rebuild(),
                    rebuilding: self.comments.is_rebuilding(),
                    message: if self.comments.is_rebuilding() {
                        &self.comments.rebuild_progress().phase
                    } else {
                        self.comments.message()
                    },
                    error: self.comments.error(),
                },
            },
        );
        if let Some(path) = self.settings_view.transcription.take_reveal()
            && let Err(error) = self.services.opener.reveal(&path)
        {
            self.status = error;
        }
        if let Some(path) = self.settings_view.geodata.take_reveal()
            && let Err(error) = self.services.opener.reveal(&path)
        {
            self.status = error;
        }
        match index_action {
            Some(crate::options_ui::CommentIndexAction::Rebuild) => {
                if let Err(error) = self.comments.rebuild() {
                    self.status = error;
                }
            }
            Some(crate::options_ui::CommentIndexAction::Cancel) => self.comments.cancel_rebuild(),
            None => {}
        }
        if self.settings_ready() {
            self.apply_preferences(p);
            self.persist_preferences();
        }
    }
    fn poll_library_settings(&mut self, ctx: &egui::Context) {
        if let Some((root, result)) = self.library_settings.poll()
            && self.root.as_ref() == Some(&root)
        {
            match result {
                Ok(loaded) => {
                    let mut preferences = loaded.unwrap_or_default();
                    preferences.last_library = self.preferences.last_library.clone();
                    preferences.recent_libraries = self.preferences.recent_libraries.clone();
                    preferences.library_scope = Some(root);
                    let mut bindings = crate::command_bindings::CommandBindings::default();
                    match bindings.restore(&preferences.shortcuts) {
                        Ok(()) => {
                            self.bindings = bindings;
                            self.apply_preferences(preferences);
                            self.preferences_error.clear();
                            self.persist_preferences();
                        }
                        Err(error) => self.preferences_error = error,
                    }
                }
                Err(error) => {
                    self.preferences_error =
                        format!("Bibliotheks-Einstellungen konnten nicht geladen werden: {error}")
                }
            }
        }
        if self.library_settings.is_loading() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
    fn persist_location(&mut self) {
        let mut location = self.snapshot();
        location.library_scope = None;
        if let Some(persistence) = &mut self.persistence {
            persistence.update(location);
        }
        self.persist_preferences();
    }
    fn persist_preferences(&mut self) {
        if self.root.is_none() {
            return;
        }
        let snapshot = self.snapshot();
        if let Some(persistence) = &mut self.persistence {
            persistence.update(snapshot);
            if let Some(error) = persistence.poll_error() {
                self.preferences_error =
                    format!("Einstellungen konnten nicht gespeichert werden: {error}");
            }
        }
    }
    fn visible(&self) -> Vec<usize> {
        self.visible_shared().as_ref().clone()
    }

    fn visible_shared(&self) -> std::sync::Arc<Vec<usize>> {
        let base = self.unfiltered_visible();
        if self.tag_view.filters.is_empty() && self.place_filter.selected.is_empty() {
            return base;
        }
        let tagged = if self.tag_view.filters.is_empty() {
            base.as_ref().clone()
        } else {
            match (self.organization.root(), self.organization.catalog()) {
                (Some(root), Some(catalog)) => photosuite_application::organization::filter_all(
                    &self.items,
                    root,
                    catalog,
                    &base,
                    &self.tag_view.filters,
                ),
                _ => base.as_ref().clone(),
            }
        };
        let visible = match (&self.root, self.place_filter.selected.is_empty()) {
            (Some(root), false) => self.place_filter.catalog().filter(
                &self.items,
                root,
                &tagged,
                &self.place_filter.selected,
            ),
            _ => tagged,
        };
        std::sync::Arc::new(visible)
    }

    fn unfiltered_visible(&self) -> std::sync::Arc<Vec<usize>> {
        if self.query.is_empty()
            && self.group.is_none()
            && !self.videos_only
            && self.media_indexed_item_count == self.items.len()
        {
            return self.all_media_indices.clone();
        }
        std::sync::Arc::new(photosuite_application::application::visible_unsorted(
            &self.items,
            &self.query,
            self.group.as_deref(),
            self.videos_only,
        ))
    }

    fn rebuild_media_indices(&mut self) {
        self.all_media_indices = std::sync::Arc::new(
            self.items
                .iter()
                .enumerate()
                .filter_map(|(index, media)| (!media.is_audio()).then_some(index))
                .collect(),
        );
        self.media_indexed_item_count = self.items.len();
    }
}
impl eframe::App for Suite {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.processing_repeats.clear();
        self.diary.cancel();
        let _ = self
            .services
            .audio_player
            .control(photosuite_application::diary::AudioControl::Stop);
        if let Err(error) = self.transcription_queue.shutdown() {
            eprintln!("PhotoSuite beim Beenden: {error}");
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::event(root, "application.exit");
        }
        crate::diagnostics::flush();
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let frame_started = std::time::Instant::now();
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.update.start");
        }
        let diagnostics_work_active = self.collection.is_loading()
            || self.index_maintenance.busy()
            || self.audio_library.busy()
            || self.geo_sweep.busy()
            || self
                .transcription_seen
                .as_ref()
                .is_some_and(|sync| sync.busy())
            || self.transcription_queue.busy()
            || self.transcription.busy()
            || self.comments.is_loading()
            || self.comments.is_saving();
        let diagnostics_heartbeat_due = diagnostics_work_active
            && self.diagnostics_last_heartbeat.elapsed() >= std::time::Duration::from_secs(30);
        if diagnostics_heartbeat_due {
            self.diagnostics_last_heartbeat = std::time::Instant::now();
            if let Some(root) = self.root.as_deref() {
                let audio_progress = self.audio_library.progress();
                let inventory_progress = self
                    .transcription_seen
                    .as_ref()
                    .map(|inventory| inventory.progress());
                let queue_progress = self.transcription_queue.progress();
                crate::diagnostics::event(
                    root,
                    format!(
                        "ui.heartbeat items={} status={} collection_loading={} audio_stage={} audio_busy={} audio_progress={}/{} inventory_busy={} inventory_progress={}/{} gps_busy={} gps_progress={}/{} queue_busy={} queue_planning={} queue_held={} queue_mode={:?} queue_phase={:?} queue_progress={:.3}",
                        self.items.len(),
                        self.status,
                        self.collection.is_loading(),
                        self.audio_library
                            .stage()
                            .map_or("none", |stage| stage.label()),
                        self.audio_library.busy(),
                        audio_progress.checked,
                        audio_progress.total,
                        self.transcription_seen
                            .as_ref()
                            .is_some_and(|inventory| inventory.busy()),
                        inventory_progress.map_or(0, |progress| progress.checked),
                        inventory_progress.map_or(0, |progress| progress.total),
                        self.geo_sweep.busy(),
                        self.geo_sweep.progress().checked,
                        self.geo_sweep.progress().total,
                        self.transcription_queue.busy(),
                        self.transcription_queue.planning(),
                        self.transcription_queue.held(),
                        self.transcription_queue.mode(),
                        queue_progress.phase,
                        queue_progress.fraction,
                    ),
                );
                crate::diagnostics::event(root, "ui.update.begin");
            }
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.date_corrections");
        }
        self.poll_date_corrections(ctx);
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.index_maintenance");
        }
        self.index_maintenance.poll();
        if self.index_maintenance.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if let Some(photosuite_application::library_index::AfterRebuild::ReloadLibrary { root }) =
            self.index_maintenance.after_rebuild(
                self.root.as_deref(),
                self.comments.has_unsaved() || self.comments.is_saving(),
            )
        {
            self.load_library(root, true, true);
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.place_filter");
        }
        let place_refresh = (self.geo_sweep.complete(), self.photo_location.busy());
        if self.place_refresh != Some(place_refresh) {
            self.place_filter.refresh();
            self.place_refresh = Some(place_refresh);
        }
        self.place_filter.poll(self.root.as_deref());
        if self.place_filter.pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.geo_markers");
        }
        self.geo_markers.poll();
        if self.geo_markers.loading() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.photo_location");
        }
        self.photo_location.poll();
        if self.photo_location.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.geodata");
        }
        self.geodata.poll();
        let dataset = self
            .geodata
            .prepared()
            .filter(|p| p.enabled && p.ready)
            .and_then(|p| p.database.as_ref())
            .map(|db| db.source_sha256.clone());
        if dataset != self.place_dataset {
            self.place_dataset = dataset;
            self.geo_sweep.retry();
            self.place_filter.refresh();
        }
        if self.geodata.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.transcription");
        }
        self.transcription.poll();
        if self.transcription.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.startup");
        }
        self.poll_startup(ctx);
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.comments");
        }
        self.poll_comments(ctx);
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.media_dates");
        }
        self.media_dates.poll();
        if self.media_dates.is_loading() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.organization");
        }
        self.organization.poll();
        if self.organization.loading() || self.organization.saving() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.audio_preparation");
        }
        self.audio_preparation.poll();
        if !self.audio_preparation.error().is_empty() {
            self.status = self.audio_preparation.error().into();
        }
        if self.audio_preparation.is_loading() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.diary_catalog");
        }
        self.diary_catalog.poll();
        if self.diary_catalog.is_loading() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.diary_player");
        }
        self.diary.poll(self.services.audio_player.as_ref());
        self.poll_audio_player(ctx);
        if self.diary.is_loading() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.photo_editor");
        }
        if let Some(saved) = self.editor.poll() {
            match saved.result {
                Ok(()) => {
                    for turns in 0..4 {
                        for edge in [256, 512, 1024, 4096] {
                            ctx.forget_image(&format!(
                                "oriented://{turns}:{edge}/{}",
                                saved.path.display()
                            ));
                        }
                    }
                    self.status =
                        "EXIF gespeichert · JPEG-Pixel unverändert · ohne Sicherungsdatei".into();
                }
                Err(error) => {
                    self.status =
                        format!("Speichern fehlgeschlagen; Drehung bleibt in der Sitzung: {error}")
                }
            }
        }
        if self.editor.is_saving() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.poll.local_commands");
        }
        let mut pending = self.local_media_commands(ctx);
        self.poll_library_settings(ctx);
        let collection_poll_started = std::time::Instant::now();
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.collection.poll");
        }
        if let Some(result) = self.collection.poll() {
            match result {
                Ok(collection) => {
                    let batch_items = collection.items.len();
                    let removed_items = collection.removed.len();
                    self.transcription_complete =
                        !self.collection.is_loading() && collection.unreadable == 0;
                    if !collection.removed.is_empty() {
                        let removed: std::collections::HashSet<_> =
                            collection.removed.into_iter().collect();
                        let selected_path = self
                            .selected
                            .and_then(|index| self.items.get(index))
                            .map(|media| media.path().to_owned());
                        for path in &removed {
                            self.known_media.remove(path);
                        }
                        self.items.retain(|media| !removed.contains(media.path()));
                        self.rebuild_media_indices();
                        self.selected = selected_path.and_then(|path| {
                            self.items.iter().position(|media| media.path() == path)
                        });
                        if self.selected.is_none() {
                            self.storyboard.clear();
                        }
                    }
                    if self.audio_library.complete() {
                        let _operation = crate::diagnostics::operation(
                            &collection.root,
                            "ui.organization.observe_collection",
                        );
                        self.organization.observe_media(
                            &collection.root,
                            &collection.items,
                            !self.collection.is_loading() && collection.unreadable == 0,
                        );
                    }
                    for media in collection.items {
                        self.accept_collection_media(&collection.root, media);
                    }
                    self.status = if collection.unreadable == 0 {
                        "Bibliothek bereit".into()
                    } else {
                        format!("{} nicht lesbare Einträge", collection.unreadable)
                    };
                    if let Some(root) = self.root.as_deref()
                        && (collection.unreadable > 0
                            || removed_items > 0
                            || !self.collection.is_loading())
                    {
                        crate::diagnostics::event(
                            root,
                            format!(
                                "collection.event batch_items={batch_items} total_items={} removed_items={removed_items} unreadable={} loading={} inventory_complete={}",
                                self.items.len(),
                                collection.unreadable,
                                self.collection.is_loading(),
                                self.transcription_complete,
                            ),
                        );
                    }
                    if self.remember_after_scan
                        && (collection.unreadable == 0 || !self.items.is_empty())
                    {
                        self.preferences.remember_library(collection.root);
                        self.persist_location();
                    }
                }
                Err(error) => {
                    if let Some(root) = self.root.as_deref() {
                        crate::diagnostics::event(root, format!("collection.error {error}"));
                    }
                    self.status = error;
                }
            }
            self.remember_after_scan = false;
        }
        let collection_poll_ms = collection_poll_started.elapsed().as_millis();
        if collection_poll_ms >= 50
            && let Some(root) = self.root.as_deref()
        {
            crate::diagnostics::event(
                root,
                format!("ui.collection_poll.slow elapsed_ms={collection_poll_ms}"),
            );
        }
        if diagnostics_heartbeat_due && let Some(root) = self.root.as_deref() {
            crate::diagnostics::event(root, "ui.processing_tick.begin");
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.processing.maintenance");
        }
        self.poll_transcription_queue(ctx);
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.processing.complete");
        }
        if diagnostics_heartbeat_due && let Some(root) = self.root.as_deref() {
            crate::diagnostics::event(root, "ui.processing_tick.end");
        }
        if self.collection.is_loading() {
            let progress = self.collection.progress();
            self.status = if progress.publishing_snapshot {
                format!(
                    "Bibliotheksbestand · SQLite wird aktualisiert · {} Medien",
                    progress.media_loaded
                )
            } else if let Some(year) = &progress.current_partition {
                format!(
                    "Bibliotheksbestand · Jahr {year} · {} von {} Jahren · {} Einträge geprüft",
                    progress.partitions_completed,
                    progress.partitions_total,
                    progress.entries_inspected
                )
            } else if progress.partitions_total > 0 {
                format!(
                    "Bibliotheksbestand · {} von {} Jahren · {} Medien geladen",
                    progress.partitions_completed, progress.partitions_total, progress.media_loaded
                )
            } else {
                "Bibliotheksbestand wird vorbereitet …".into()
            };
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.native_menu.is_none()
            && ctx.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::Comma,
                ))
            })
        {
            self.options_open = true;
        }
        self.poll_menu(ctx);
        self.gallery_actions(ctx);
        self.window_title(ctx);
        self.search_dialog(ctx);
        self.status_bar(ctx);
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.sidebar");
        }
        self.library_sidebar(ctx);
        self.prepare_tag_filter();
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.visible_projection");
        }
        let visible = self.visible_shared();
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.photo_wall");
        }
        self.photo_wall(ctx, &visible);
        self.date_correction_dialog(ctx);
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.viewer_projection");
        }
        let viewer_visible = self.viewer_items(&visible);
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.media_viewer");
        }
        self.media_viewer(ctx, &viewer_visible, &mut pending);
        if self.selected.is_none() {
            self.storyboard.clear();
        }
        for command in pending {
            self.execute(command, ctx);
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.dialogs");
        }
        self.tag_view.show(ctx, &mut self.organization);
        self.photo_location_dialog(ctx);
        self.comment_dialog(ctx);
        self.bindings.show(ctx);
        self.settings(ctx);
        self.help(ctx);
        self.startup_dialog(ctx);
        self.poll_menu(ctx);
        let tag_choices = self
            .organization
            .catalog()
            .map(|c| c.tags().keys().cloned().collect())
            .unwrap_or_default();
        if let Some(path) =
            self.import_panel
                .show(ctx, &self.services, self.root.as_deref(), tag_choices)
        {
            self.refresh_changed_library(path);
        }
        if let Some(path) = self.duplicate_dialog.show(ctx, &self.services) {
            self.refresh_changed_library(path);
        }
        self.shortcut_overlay(ctx);
        let frame_ms = frame_started.elapsed().as_millis();
        if diagnostics_heartbeat_due && let Some(root) = self.root.as_deref() {
            crate::diagnostics::event(root, format!("ui.update.end elapsed_ms={frame_ms}"));
        }
        if frame_ms >= 100
            && let Some(root) = self.root.as_deref()
        {
            crate::diagnostics::event(root, format!("ui.frame.slow elapsed_ms={frame_ms}"));
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.update.end");
        }
    }
}
impl Suite {
    fn refresh_changed_library(&mut self, path: PathBuf) {
        if self.root.as_ref().is_none_or(|root| root == &path) {
            self.load_library(path, true, true);
        } else {
            self.status = format!("Importziel aktualisiert: {}", path.display());
        }
    }
}

pub fn create(
    cc: &eframe::CreationContext<'_>,
    services: crate::application::Services,
    menu: Box<dyn crate::desktop_menu::DesktopMenu>,
) -> Suite {
    egui_extras::install_image_loaders(&cc.egui_ctx);
    cc.egui_ctx.add_image_loader(std::sync::Arc::new(
        crate::image_loader::OrientedLoader::new(services.decoder.clone()),
    ));
    crate::theme::install(&cc.egui_ctx);
    let preferences = photosuite_application::preferences::Preferences::default();
    let startup = photosuite_application::preferences::StartupPreferences::new(
        services.preferences.clone(),
        std::env::args_os().skip(1).collect(),
    );
    Suite {
        processing_repeats: Default::default(),
        transcription_queue: photosuite_application::transcription::queue::QueueSession::new(
            services.transcription_queue.clone(),
            services.transcription_engine.clone(),
            services.transcription_power.clone(),
        )
        .with_automatic_start(),
        transcription_seen: None,
        transcription_complete: false,
        geodata: photosuite_application::geodata::Session::new(services.geodata.clone()),
        photo_location: photosuite_application::photo_location::Session::new(
            services.media_geo.clone(),
            services.geodata.clone(),
            services.places.clone(),
        ),
        location_open: false,
        geo_sweep: photosuite_application::geo_sweep::Session::new(
            services.media_geo.clone(),
            services.work_priority.clone(),
        )
        .with_places(services.geodata.clone(), services.places.clone()),
        place_filter: photosuite_application::place_filter::Session::new(
            services.location_index.clone(),
            services.work_priority.clone(),
        ),
        place_scope: None,
        place_refresh: None,
        place_dataset: None,
        place_options: None,
        geo_markers: photosuite_application::media_geo::Catalog::new(
            services.media_geo.clone(),
            services.work_priority.clone(),
        ),
        index_maintenance: photosuite_application::library_index::Session::new(
            services.index_rebuilder.clone(),
        ),
        transcription: photosuite_application::transcription::ModelSession::new(
            services.transcription.clone(),
        ),
        settings_view: Default::default(),
        gallery: Default::default(),
        comments: photosuite_application::comments::CommentSession::new(
            services.comments.clone(),
            services.recorder.clone(),
            services.comment_media.clone(),
        ),
        comment_view: Default::default(),
        record_photo: None,
        known_media: Default::default(),
        date_corrections: photosuite_application::date_correction::Session::new(
            services.date_corrections.clone(),
        ),
        date_editor: None,
        date_projection_revision: 0,
        media_dates: photosuite_application::media_dates::MediaDates::new(
            services.media_dates.clone(),
            services.work_priority.clone(),
        ),
        media_counts: Default::default(),
        native_menu: Some(menu),
        focus_search: false,
        search_open: false,
        help_open: false,
        audio_library: photosuite_application::audio_library::Session::new(
            services.audio_library.clone(),
        ),
        audio_library_revision: 0,
        audio_header: Default::default(),
        audio_preparation: photosuite_application::diary_preparation::AudioPreparation::with_cache(
            services.audio_source.clone(),
            services.work_priority.clone(),
            services.duration_cache.clone(),
        ),
        viewer_audio: Default::default(),
        organization: photosuite_application::organization::OrganizationSession::new(
            services.organization.clone(),
        ),
        tag_view: Default::default(),
        diary: photosuite_application::diary::DiarySession::with_priority(
            services.work_priority.clone(),
        ),
        diary_catalog: photosuite_application::diary::DiaryCatalog::with_priority(
            services.work_priority.clone(),
        ),
        remember_after_scan: false,
        viewer_fullscreen: false,
        storyboard: Default::default(),
        preferences: preferences.clone(),
        persistence: Some(photosuite_application::preferences::Persistence::new(
            services.preferences.clone(),
            preferences.clone(),
        )),
        library_settings: Default::default(),
        startup: Some(startup),
        preferences_error: String::new(),
        options_open: false,
        import_panel: Default::default(),
        duplicate_dialog: Default::default(),
        bindings: Default::default(),
        write_exif: preferences.write_exif,
        editor: Default::default(),
        size: preferences.preview_size,
        square_previews: preferences.square_previews,
        show_library: preferences.show_library,
        diagnostics_last_heartbeat: std::time::Instant::now(),
        diagnostics_processing_state: String::new(),
        status: "Start-Einstellungen werden geladen …".into(),
        services,
        root: None,
        items: Vec::new(),
        all_media_indices: std::sync::Arc::new(Vec::new()),
        media_indexed_item_count: 0,
        query: String::new(),
        group: None,
        selected: None,
        highlighted_photo: None,
        scroll_to_photo: None,
        collection: Default::default(),
        videos_only: preferences.videos_only,
    }
}

fn image_uri(path: &std::path::Path, rotations: &std::collections::HashMap<PathBuf, u8>) -> String {
    format!(
        "oriented://{}:4096/{}",
        rotations.get(path).copied().unwrap_or(0),
        path.display()
    )
}

fn preview_uri(
    path: &std::path::Path,
    rotations: &std::collections::HashMap<PathBuf, u8>,
    tile: f32,
) -> String {
    let edge = if tile <= 128. {
        256
    } else if tile <= 256. {
        512
    } else {
        1024
    };
    format!(
        "oriented://{}:{edge}/{}",
        rotations.get(path).copied().unwrap_or(0),
        path.display()
    )
}

#[cfg(test)]
#[path = "presentation/tests.rs"]
mod layout_tests;
