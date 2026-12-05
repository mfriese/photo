//! Library-wide transcription status beside the overview player; no IO in widget callbacks.
use super::{
    Suite,
    processing_ui::{self, page_selector, paged_text},
};
use eframe::egui;
use photosuite_application::transcription::queue::{Indicator, Mode, Phase};

fn progress_bucket(checked: usize, total: usize) -> u8 {
    if total == 0 {
        0
    } else {
        checked
            .min(total)
            .saturating_mul(20)
            .checked_div(total)
            .unwrap_or_default()
            .min(20) as u8
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ActivityState {
    Running,
    Waiting,
    Failed,
    Paused,
    Idle,
}

pub(super) struct Activity {
    pub(super) state: ActivityState,
    key: &'static str,
    label: &'static str,
    phase: Option<&'static str>,
    counts: Option<(usize, usize)>,
}

impl Activity {
    pub(super) fn text(&self) -> String {
        let mut text = self.label.to_owned();
        if let Some((checked, total)) = self.counts {
            text.push_str(&format!(" · {checked} / {total}"));
        }
        if let Some(phase) = self.phase {
            text.push_str(" · ");
            text.push_str(phase);
        }
        text
    }
}

impl Suite {
    pub(super) fn processing_activity(&self) -> Activity {
        use ActivityState::*;
        let activity = |state, key, label, phase, counts| Activity {
            state,
            key,
            label,
            phase,
            counts,
        };
        let simple = |state, key, label| activity(state, key, label, None, None);
        let counts = |checked, total| (total > 0).then_some((checked, total));
        if self.root.is_none() {
            return simple(Idle, "no_library", "Zum Starten eine Bibliothek öffnen");
        }
        if self.collection.is_loading() {
            let p = self.collection.progress();
            return activity(
                Running,
                "collection",
                "Bibliotheksbestand",
                Some(if p.publishing_snapshot {
                    "SQLite-Inventar speichern"
                } else if p.cached_snapshot {
                    "Vorläufigen Bestand abgleichen"
                } else {
                    "Dateien einlesen"
                }),
                counts(p.partitions_completed, p.partitions_total),
            );
        }
        if self.index_maintenance.busy() {
            return simple(Running, "index", "Bibliotheksindex wird neu aufgebaut");
        }
        if self.transcription_queue.mode() != Mode::Running {
            return simple(
                Paused,
                "paused",
                if self.transcription_queue.mode() == Mode::Stopped {
                    "Verarbeitung gestoppt"
                } else {
                    "Verarbeitung pausiert"
                },
            );
        }
        if let Some((task, p)) = self.maintenance_rotation.status() {
            return activity(
                Running,
                task.key(),
                task.label(),
                p.phase.label(),
                counts(p.checked, p.total),
            );
        }
        if self.maintenance_rotation.busy() {
            return simple(Running, "daily", "Fällige Tageswartung ermitteln");
        }
        if self.comments.has_unsaved()
            || self.comments.is_saving()
            || self.services.work_priority.audio_active()
        {
            return simple(
                Waiting,
                "audio_priority",
                "Wartet auf Aufnahme, Wiedergabe oder Speichern",
            );
        }
        if self.comments.is_rebuilding() {
            return simple(
                Running,
                "comments_rebuild",
                "Kommentarzuordnungen werden neu aufgebaut",
            );
        }
        if self.comments.is_loading() {
            return simple(Running, "comments", "Kommentarzuordnungen aus SQLite laden");
        }
        if self.organization.saving() {
            return simple(Running, "tags_save", "Tagänderungen werden gespeichert");
        }
        if self.organization.loading() {
            return simple(Running, "tags_load", "Tags aus SQLite laden");
        }
        if self.collection.progress().publication_failed {
            return simple(
                Failed,
                "collection_cache_error",
                "Bibliotheksbestand konnte nicht bestätigt werden",
            );
        }
        if self.organization.dirty() {
            return simple(
                Waiting,
                "tags_dirty",
                "Wartet auf ungespeicherte Tagänderungen",
            );
        }
        if let Some(sync) = self.transcription_seen.as_ref().filter(|sync| sync.busy()) {
            let p = sync.progress();
            return activity(
                Running,
                "candidates",
                "Medien für die Queue vorbereiten",
                None,
                counts(p.checked, p.total),
            );
        }
        if self.audio_library.busy() {
            let p = self.audio_library.progress();
            let stage = self
                .audio_library
                .loaded()
                .then(|| self.audio_library.stage())
                .flatten();
            return activity(
                Running,
                match stage {
                    Some(photosuite_application::audio_library::Stage::Inventory) => {
                        "audio_inventory"
                    }
                    Some(photosuite_application::audio_library::Stage::Durations) => {
                        "audio_durations"
                    }
                    Some(photosuite_application::audio_library::Stage::Metadata) => {
                        "media_associations"
                    }
                    Some(photosuite_application::audio_library::Stage::Years) => "audio_years",
                    None => "audio_snapshot",
                },
                stage.map_or("Audioübersicht aus SQLite laden", |stage| stage.label()),
                p.phase.label(),
                counts(p.checked, p.total),
            );
        }
        if self.geo_sweep.busy() {
            let p = self.geo_sweep.progress();
            return activity(
                Running,
                "gps",
                "GPS und Ortszuordnungen prüfen",
                None,
                counts(p.checked, p.total),
            );
        }
        if self.geodata.busy() {
            return simple(Running, "geodata", "Offline-Geodaten werden vorbereitet");
        }
        if self.transcription.busy() {
            return simple(Running, "model", "Whisper-Modell wird vorbereitet");
        }
        let (done, total, failed) = self.transcription_queue.counts();
        if self.transcription_queue.busy() {
            let planning = self.transcription_queue.planning();
            let phase = match self.transcription_queue.progress().phase {
                Phase::LoadingQueue => "Gespeicherte Aufträge lesen",
                Phase::Planning => "Aufträge planen",
                Phase::LoadingModel => "Audio und Modell vorbereiten",
                Phase::Transcribing => "Tonspur verschriftlichen",
                Phase::Saving if planning => "Aufträge in SQLite speichern",
                Phase::Saving => "Transkript speichern",
            };
            return activity(
                Running,
                if planning {
                    "planning"
                } else {
                    "transcription"
                },
                if planning {
                    "Transkriptionsplanung"
                } else {
                    "Transkription"
                },
                Some(phase),
                counts(done + failed, total),
            );
        }
        let errors = [
            (
                self.comments.error(),
                "comments_error",
                "Kommentarzuordnungen konnten nicht geladen werden",
            ),
            (
                self.organization.error(),
                "tags_error",
                "Tags konnten nicht verarbeitet werden",
            ),
            (
                self.audio_library.error(),
                "audio_error",
                "Audioverarbeitung benötigt Aufmerksamkeit",
            ),
            (
                self.geo_sweep.error(),
                "gps_error",
                "GPS-Prüfung benötigt Aufmerksamkeit",
            ),
            (
                self.transcription.error(),
                "model_error",
                "Whisper-Modell konnte nicht geprüft werden",
            ),
            (
                self.transcription_queue.error(),
                "queue_error",
                "Transkriptionswarteschlange benötigt Aufmerksamkeit",
            ),
        ];
        for (error, key, label) in errors {
            if !error.is_empty() {
                let phase =
                    if photosuite_application::processing::maintenance::sqlite_contention(error) {
                        Some("SQLite belegt · Fehler erneut versuchen")
                    } else {
                        Some("Details unter Fehler")
                    };
                return activity(Failed, key, label, phase, None);
            }
        }
        if self
            .transcription_seen
            .as_ref()
            .is_some_and(|sync| sync.error().is_some())
        {
            return simple(
                Failed,
                "candidates_error",
                "Queue-Vorbereitung fehlgeschlagen",
            );
        }
        if !self.transcription_complete {
            return simple(
                Waiting,
                "inventory_incomplete",
                "Medienbestand unvollständig · Dateien erneut prüfen",
            );
        }
        if self.processing_repeats.pending() {
            return simple(Waiting, "repeat", "Schritt zur Wiederholung vorgemerkt");
        }
        if !self.comments.is_loaded()
            || !self.audio_library.complete()
            || !self.geo_sweep.complete()
        {
            return simple(
                Waiting,
                "preflight",
                "Wartet auf die Vorbereitung der Bibliothek",
            );
        }
        if self.transcription_queue.waiting_for_model() {
            return simple(
                Waiting,
                "model_missing",
                "Whisper-Modell fehlt · Modell in den Einstellungen wählen",
            );
        }
        if !self.transcription_queue.planned() || self.transcription_queue.pending() > 0 {
            return simple(
                Waiting,
                "queue_pending",
                "Transkriptionsaufträge warten auf Freigabe",
            );
        }
        if failed > 0 {
            return simple(
                Failed,
                "jobs_failed",
                "Fehlgeschlagene Aufträge warten auf Wiederholung",
            );
        }
        if self.maintenance_rotation.error.is_some()
            || self
                .maintenance_rotation
                .last
                .as_ref()
                .is_some_and(|last| last.result.is_err())
        {
            return simple(
                Failed,
                "daily_error",
                "Tageswartung fehlgeschlagen · Details unter Fehler",
            );
        }
        simple(
            Idle,
            "ready",
            if total == 0 {
                "Keine Dateien zur Transkription"
            } else {
                "Alle Transkriptionsaufträge abgeschlossen"
            },
        )
    }

    fn trace_processing_activity(&mut self) {
        let Some(root) = self.root.as_deref() else {
            return;
        };
        let activity = self.processing_activity();
        let bucket = activity
            .counts
            .map(|(checked, total)| progress_bucket(checked, total));
        // Transcription media phases change for each file. Log the overall job progress instead.
        let phase = if activity.key == "transcription" {
            None
        } else {
            activity.phase
        };
        let state = format!(
            "state={:?} task={} phase={phase:?} bucket={bucket:?}",
            activity.state, activity.key
        );
        if state != self.diagnostics_processing_state {
            crate::diagnostics::event(root, format!("processing.transition {state}"));
            self.diagnostics_processing_state = state;
            self.diagnostics_activity_changed_at = std::time::Instant::now();
            self.diagnostics_activity_wait_reported = false;
        } else if activity.state == ActivityState::Running
            && !self.diagnostics_activity_wait_reported
            && self.diagnostics_activity_changed_at.elapsed() >= std::time::Duration::from_secs(30)
        {
            crate::diagnostics::event(
                root,
                format!(
                    "processing.long_phase {state} elapsed_ms={}",
                    self.diagnostics_activity_changed_at.elapsed().as_millis()
                ),
            );
            self.diagnostics_activity_wait_reported = true;
        }
    }

    pub(super) fn poll_transcription_queue(&mut self, ctx: &egui::Context) {
        use photosuite_application::processing::maintenance::{Input, Maintenance};
        let tick_started = std::time::Instant::now();
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.transcription_maintenance.advance");
        }
        let input = Input {
            root: self.root.as_deref(),
            items: &self.items,
            inventory_complete: self.transcription_complete && !self.collection.is_loading(),
            index_busy: self.index_maintenance.busy(),
            audio_active: self.services.work_priority.audio_active(),
        };
        let foreground_busy = self.collection.is_loading()
            || self.date_corrections.busy()
            || self.import_panel.running()
            || self.app_import.visible
            || self.gallery.job.running();
        let was_rotating = self.maintenance_rotation.busy();
        let mut maintenance = Maintenance {
            audio: &mut self.audio_library,
            geo: &mut self.geo_sweep,
            queue: &mut self.transcription_queue,
            model: &mut self.transcription,
            repeats: &mut self.processing_repeats,
            comments: &mut self.comments,
            organization: &mut self.organization,
            preparation: &mut self.audio_preparation,
        };
        let mut recovered_startup = false;
        maintenance.recover_startup(
            &input,
            &mut self.startup_processing_recovery,
            |dependency| {
                recovered_startup = true;
                if let Some(root) = input.root {
                    crate::diagnostics::event(
                        root,
                        format!(
                            "processing.startup.retry dependency={dependency} cause=sqlite_lock"
                        ),
                    );
                }
            },
        );
        if recovered_startup
            && photosuite_application::processing::maintenance::sqlite_contention(&self.status)
        {
            self.status.clear();
        }
        if maintenance.rotate(
            &mut self.maintenance_rotation,
            &self.services,
            &input,
            self.transcription_seen.as_ref(),
            foreground_busy,
            &mut self.collection,
        ) {
            if was_rotating && !self.maintenance_rotation.busy() {
                self.place_filter.refresh();
                self.geo_markers.clear();
                if self.collection.is_loading() {
                    self.transcription_complete = false;
                }
            }
            self.trace_processing_activity();
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
            return;
        }
        if self.root.is_some() && self.services.maintenance_state.is_some() {
            // Wake an idle open library to check UTC rollover.
            ctx.request_repaint_after(std::time::Duration::from_secs(30));
        }
        let was_geo_complete = maintenance.geo.complete();
        let update = maintenance.advance(
            input,
            &mut self.transcription_seen,
            &mut self.audio_library_revision,
        );
        if !was_geo_complete
            && self.geo_sweep.complete()
            && let Some(root) = self.root.as_deref()
        {
            let p = self.geo_sweep.progress();
            crate::diagnostics::event(
                root,
                format!(
                    "gps.sweep.complete checked={} found={} no_gps={} errors={}",
                    p.checked,
                    p.available,
                    p.missing,
                    p.failed + p.location_failed
                ),
            );
        }
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.transcription_maintenance.report");
        }
        self.trace_processing_activity();
        let tick_ms = tick_started.elapsed().as_millis();
        if tick_ms >= 50
            && let Some(root) = self.root.as_deref()
        {
            crate::diagnostics::slow_ui(root, "ui.processing_tick.slow", tick_ms);
        }
        if update.audio_changed {
            self.audio_header.draft = Default::default();
        }
        if let Some(error) = update.error {
            self.status = match error {
                photosuite_application::processing::maintenance::UpdateError::Inventory(error) => {
                    format!("Medienverarbeitung: {error}")
                }
                photosuite_application::processing::maintenance::UpdateError::Metadata(error) => {
                    error
                }
            };
        }
        if update.pending {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }
    }
    pub(super) fn transcription_button(&mut self, ui: &mut egui::Ui) {
        let activity = self.processing_activity();
        let state = match activity.state {
            ActivityState::Running => Indicator::Busy,
            ActivityState::Waiting | ActivityState::Failed | ActivityState::Paused => {
                Indicator::Paused
            }
            ActivityState::Idle => Indicator::Idle,
        };
        let response = crate::theme::transport_button(
            ui,
            true,
            egui::vec2(crate::theme::TRANSPORT_EDGE, crate::theme::TRANSPORT_EDGE),
            "",
        );
        paint(ui, &response, state);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Transkription öffnen")
        });
        let response = response.on_hover_text(activity.text());
        let width = (ui.ctx().content_rect().width() - 32.).clamp(240., 560.);
        // Pinned information panel: only its parent button changes visibility.
        // Popup's menu memory would otherwise close on action clicks or Escape.
        let open_id = response.id.with("transcription_pinned_open");
        let clicked = response.clicked();
        let open = ui.data_mut(|data| {
            let open = data.get_temp::<bool>(open_id).unwrap_or(false) ^ clicked;
            data.insert_temp(open_id, open);
            open
        });
        egui::Popup::from_response(&response)
            .open(open)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .width(width)
            .show(|ui| {
                ui.set_width(width - 16.);
                self.transcription_popup(ui);
            });
    }

    fn transcription_popup(&mut self, ui: &mut egui::Ui) {
        let references_wait = self.root.is_some() && !self.comments.is_loaded();
        crate::options_ui::spacing(ui);
        crate::theme::section_heading(ui, "Verarbeitung");
        let (_, _, failed) = self.transcription_queue.counts();
        let activity = self.processing_activity();
        let status = activity.text();
        let (label, color) = match activity.state {
            ActivityState::Running => ("Aktiv", crate::theme::ACCENT),
            ActivityState::Waiting => ("Wartet", crate::theme::MUTED),
            ActivityState::Failed => ("Fehler", crate::theme::DANGER),
            ActivityState::Paused => ("Pausiert", crate::theme::MUTED),
            ActivityState::Idle => ("Bereit", crate::theme::MUTED),
        };
        ui.horizontal(|ui| {
            crate::theme::status_label(ui, label, color);
            ui.add(egui::Label::new(&status).truncate())
                .on_hover_text(&status);
        });
        ui.add_space(4.);
        let failures = self.transcription_queue.failures();
        let audio_error = self.audio_library.error().to_owned();
        let audio_warnings = self.audio_library.snapshot().warnings.join("; ");
        let mut errors = self
            .geo_sweep
            .progress()
            .errors
            .iter()
            .map(|(p, e)| (p.as_str(), e.as_str()))
            .collect::<Vec<_>>();
        if !audio_error.is_empty() {
            errors.push(("Audioverarbeitung", audio_error.as_str()));
        }
        if !audio_warnings.is_empty() {
            errors.push(("Audiodateien", audio_warnings.as_str()));
        }
        if let Some(error) = self
            .transcription_seen
            .as_ref()
            .and_then(|inventory| inventory.error())
        {
            errors.push(("Queue-Vorbereitung", error));
        }
        if let Some(warning) = &self.geo_sweep.progress().data_warning {
            errors.push(("Offline-Geodaten", warning.as_str()));
        }
        if !self.geo_sweep.error().is_empty() {
            errors.push(("GPS-Prüfung", self.geo_sweep.error()));
        }
        if self.collection.progress().publication_failed
            && let Some(error) = &self.collection.progress().cache_warning
        {
            errors.push(("Bibliotheksbestand", error));
        }
        if !self.organization.error().is_empty() {
            errors.push(("Tags", self.organization.error()));
        }
        if references_wait && !self.comments.error().is_empty() {
            errors.push(("Kommentarzuordnungen", self.comments.error()));
        }
        if !self.transcription.error().is_empty() {
            errors.push(("Whisper-Modell", self.transcription.error()));
        }
        if !self.transcription.busy()
            && let Some(model) = self.transcription.prepared()
            && !model.warning.is_empty()
        {
            errors.push(("Whisper-Modell", model.warning.as_str()));
        }
        if !self.transcription_queue.error().is_empty() {
            errors.push(("Verarbeitung", self.transcription_queue.error()));
        }
        if let Some(error) = self.maintenance_rotation.error.as_deref().or_else(|| {
            self.maintenance_rotation
                .last
                .as_ref()
                .and_then(|last| last.result.as_ref().err().map(String::as_str))
        }) {
            errors.push(("Tageswartung", error));
        }
        errors.extend(failures.iter().map(|(path, error)| (path.as_str(), *error)));
        let has_log = !self.transcription_queue.log().is_empty();
        let section_id = ui.id().with("transcription_section");
        let mut section = ui.data_mut(|d| {
            d.get_temp::<u8>(section_id)
                .filter(|section| *section < 3)
                .unwrap_or(0)
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut section, 0, "Übersicht");
            ui.add_enabled_ui(!errors.is_empty(), |ui| {
                ui.selectable_value(&mut section, 1, format!("Fehler ({})", errors.len()));
            });
            ui.add_enabled_ui(has_log, |ui| {
                ui.selectable_value(&mut section, 2, "Ergebnislog");
            });
        });
        ui.add_space(4.);
        ui.data_mut(|d| d.insert_temp(section_id, section));
        match section {
            1 => {
                crate::theme::compact_group(ui, |ui| {
                    if errors.is_empty() {
                        ui.label("Keine Fehler vorhanden.");
                        return;
                    }
                    let page = page_selector(ui, "transcription_error", errors.len());
                    let (path, error) = errors[page];
                    processing_ui::file(ui, "Betroffene Datei / Bereich", path);
                    ui.add_space(4.);
                    paged_text(
                        ui,
                        egui::Id::new(("transcription_error_text", path, error)),
                        error,
                        true,
                    );
                    if references_wait && ui.button("Kommentar-Einstellungen …").clicked() {
                        self.settings_view.page = crate::options_ui::SettingsPage::Database;
                        self.options_open = true;
                    }
                });
            }
            2 => {
                crate::theme::compact_group(ui, |ui| {
                    ui.strong("Ergebnislog");
                    if has_log {
                        result_log(ui, self.transcription_queue.log());
                    } else {
                        ui.label("Während der Verarbeitung erscheinen hier Status, Ergebnisse und Fehler.");
                    }
                });
            }
            _ => {
                let rows = photosuite_application::processing::steps(
                    &self.audio_library,
                    &self.geo_sweep,
                    &self.transcription_queue,
                    &self.transcription,
                    self.transcription_seen.as_ref(),
                );
                let daily_progress = self.maintenance_rotation.status();
                let height = (ui.ctx().content_rect().height() - 288.).max(100.);
                let scope = egui::Id::new(("queue_cards", self.root.as_ref()));
                egui::ScrollArea::vertical()
                    .id_salt("queue_step_cards")
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.push_id(scope, |ui| {
                            if self.services.maintenance_state.is_some() && self.root.is_some() {
                                processing_ui::rotation(ui, &self.maintenance_rotation);
                                ui.add_space(3.);
                            }
                            if self.collection.is_loading() {
                                processing_ui::collection(ui, self.collection.progress());
                                ui.add_space(3.);
                            }
                            for mut row in rows {
                                use photosuite_application::{
                                    processing::{Step, StepState},
                                    runtime::MaintenanceTask,
                                };
                                if row.step == Step::Metadata
                                    && let Some((MaintenanceTask::MediaAssociations, progress)) =
                                        &daily_progress
                                {
                                    row.state = if self.transcription_queue.mode() == Mode::Running
                                    {
                                        StepState::Active
                                    } else {
                                        StepState::Paused
                                    };
                                    row.checked = progress.checked;
                                    row.total = progress.total;
                                    if let Some(phase) = progress.phase.label() {
                                        row.info = phase.into();
                                    }
                                }
                                if row.step == photosuite_application::processing::Step::Model
                                    && let Some(model) = self.transcription.prepared()
                                {
                                    let code = model.settings.language();
                                    let language =
                                        photosuite_application::transcription::catalog::LANGUAGES
                                            .iter()
                                            .find(|(key, _)| *key == code)
                                            .map(|(_, name)| *name)
                                            .unwrap_or(code);
                                    row.info =
                                        format!("{} · {}", model.settings.model().id, language);
                                }
                                let actions = processing_ui::step(
                                    ui,
                                    &row,
                                    self.root.is_some() && !self.index_maintenance.busy(),
                                    self.processing_repeats.contains(row.step),
                                    self.transcription_queue.last(),
                                );
                                if actions.repeat {
                                    self.processing_repeats.request(row.step);
                                }
                                if actions.model_settings {
                                    self.settings_view.page =
                                        crate::options_ui::SettingsPage::Transcription;
                                    self.options_open = true;
                                }
                                if actions.geo_settings {
                                    self.settings_view.page =
                                        crate::options_ui::SettingsPage::Geodata;
                                    self.options_open = true;
                                }
                                if actions.reveal
                                    && let Some(result) = self.transcription_queue.last()
                                    && let Some(root) = &self.root
                                {
                                    match self.services.opener.reveal_record(root, &result.record) {
                                        Ok(()) => {}
                                        Err(error) => self.status = error,
                                    }
                                }
                                ui.add_space(3.);
                            }
                        });
                    });
            }
        }
        ui.add_space(6.);
        ui.horizontal(|ui| {
            use super::icons::{self, Icon};
            use photosuite_application::processing::{self, Control};
            let primary = if !self.audio_library.error().is_empty() {
                Control::Resume
            } else {
                processing::primary_control(
                    &self.geo_sweep,
                    &self.transcription_queue,
                    &self.transcription,
                )
            };
            let pause = primary == Control::Pause;
            if icons::button(
                ui,
                if pause { Icon::Pause } else { Icon::Play },
                self.root.is_some(),
                if pause {
                    "Verarbeitung pausieren"
                } else {
                    "Verarbeitung fortsetzen"
                },
            )
            .clicked()
            {
                if !pause && !self.audio_library.error().is_empty() {
                    self.audio_library.retry();
                }
                processing::control(
                    primary,
                    &mut self.geo_sweep,
                    &mut self.transcription_queue,
                    &mut self.transcription,
                );
            }
            if icons::button(
                ui,
                Icon::Reload,
                self.root.is_some(),
                "Dateien erneut prüfen",
            )
            .clicked()
            {
                if !self.transcription_complete
                    && !self.collection.is_loading()
                    && let Some(root) = self.root.clone()
                {
                    self.load_library(root, true, true);
                    self.transcription.defer_reload();
                } else {
                    self.audio_library.retry();
                    processing::control(
                        Control::Rescan,
                        &mut self.geo_sweep,
                        &mut self.transcription_queue,
                        &mut self.transcription,
                    );
                }
            }
            let can_retry = self.root.is_some()
                && (self.collection.progress().publication_failed
                    || !self.comments.error().is_empty()
                    || !self.organization.error().is_empty()
                    || !self.geo_sweep.error().is_empty()
                    || !self.audio_library.error().is_empty()
                    || !self.audio_library.snapshot().warnings.is_empty()
                    || self
                        .transcription_seen
                        .as_ref()
                        .is_some_and(|inventory| inventory.error().is_some())
                    || !self.transcription_queue.error().is_empty()
                    || !self.transcription.error().is_empty()
                    || failed > 0
                    || self.geo_sweep.progress().failed > 0
                    || self.geo_sweep.progress().location_failed > 0
                    || self.geo_sweep.progress().data_warning.is_some());
            let width = ui.available_width().min(190.);
            if crate::theme::transport_button(
                ui,
                can_retry,
                egui::vec2(width, crate::theme::TRANSPORT_EDGE),
                "Fehler erneut versuchen",
            )
            .clicked()
            {
                if self.collection.progress().publication_failed
                    && !self.collection.is_loading()
                    && let Some(root) = self.root.clone()
                {
                    self.load_library(root, true, true);
                    return;
                }
                if let Some(root) = self.root.clone() {
                    if !self.comments.error().is_empty()
                        && !self.comments.is_loaded()
                        && !self.comments.busy()
                    {
                        self.comments.load_cached(root.clone());
                    }
                    if !self.organization.error().is_empty() && !self.organization.saving() {
                        let result = if self.organization.dirty() {
                            self.organization.retry()
                        } else {
                            self.organization.open_cached(root)
                        };
                        if let Err(error) = result {
                            self.status = error;
                        }
                    }
                }
                if !self.audio_library.error().is_empty()
                    || !self.audio_library.snapshot().warnings.is_empty()
                {
                    if self.audio_library.error().is_empty() {
                        self.audio_library.retry();
                    } else {
                        self.audio_library.retry_current();
                    }
                }
                if self
                    .transcription_seen
                    .as_ref()
                    .is_some_and(|inventory| inventory.error().is_some())
                {
                    self.transcription_seen = None;
                }
                processing::control(
                    Control::Retry,
                    &mut self.geo_sweep,
                    &mut self.transcription_queue,
                    &mut self.transcription,
                );
            }
        });
        if ui.add_enabled(self.transcription_complete && self.transcription_queue.can_restart_all(), egui::Button::new("Alle Transkriptionen neu erstellen"))
                .on_hover_text("Alle Audio- und Videodateien dieser Bibliothek erneut erkennen. Vorhandene Texte werden erst nach einem erfolgreichen Ergebnis ersetzt. Bei laufender Verarbeitung zuerst pausieren.")
                .clicked() {
                match self.transcription_queue.restart_all() {
                    Ok(count) => self.status = format!("Neutranskription für {count} Dateien gestartet"),
                    Err(error) => self.status = error,
                }
            }
    }
}

fn result_log(
    ui: &mut egui::Ui,
    log: &std::collections::VecDeque<photosuite_application::transcription::queue::LogEntry>,
) {
    use photosuite_application::transcription::queue::{LogCategory, LogStatus};
    const STATUS: u8 = 1;
    const INFO: u8 = 2;
    const ERROR: u8 = 4;
    const TRANSCRIPT: u8 = 8;
    const ALL: u8 = STATUS | INFO | ERROR | TRANSCRIPT;
    let filter_id = ui.id().with("result_log_filter");
    let mut selected = ui
        .ctx()
        .data_mut(|data| data.get_temp::<u8>(filter_id).unwrap_or(ALL));
    ui.horizontal_wrapped(|ui| {
        for (bit, label) in [
            (STATUS, "Status"),
            (INFO, "Informationen"),
            (ERROR, "Fehler"),
            (TRANSCRIPT, "Transkripte"),
        ] {
            let mut enabled = selected & bit != 0;
            if ui.checkbox(&mut enabled, label).changed() {
                if enabled {
                    selected |= bit;
                } else {
                    selected &= !bit;
                }
            }
        }
    });
    ui.ctx()
        .data_mut(|data| data.insert_temp(filter_id, selected));
    let visible = log
        .iter()
        .filter(|entry| {
            let bit = match entry.category {
                LogCategory::Status => STATUS,
                LogCategory::Information => INFO,
                LogCategory::Error => ERROR,
                LogCategory::Transcript => TRANSCRIPT,
            };
            selected & bit != 0
        })
        .collect::<Vec<_>>();
    let row_height = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
    egui::ScrollArea::vertical()
        .id_salt("processing_result_log")
        .max_height((ui.ctx().content_rect().height() - 360.).max(100.))
        .stick_to_bottom(true)
        .show_rows(ui, row_height, visible.len(), |ui, range| {
            for entry in &visible[range] {
                let category = match entry.category {
                    LogCategory::Status => "Status",
                    LogCategory::Information => "Info",
                    LogCategory::Error => "Fehler",
                    LogCategory::Transcript => "Transkript",
                };
                let status = match entry.status {
                    LogStatus::Active => "Aktiv",
                    LogStatus::Completed => "Abgeschlossen",
                    LogStatus::Failed => "Fehlgeschlagen",
                };
                let file = entry
                    .source
                    .as_str()
                    .rsplit('/')
                    .next()
                    .unwrap_or(entry.source.as_str());
                let detail = entry
                    .error
                    .as_deref()
                    .or(entry.text.as_deref())
                    .unwrap_or("");
                let line =
                    format!("{category} · {status} · {file}  {detail}").replace(['\r', '\n'], " ");
                let color = if entry.category == LogCategory::Error {
                    crate::theme::DANGER
                } else {
                    crate::theme::TEXT
                };
                ui.add(egui::Label::new(egui::RichText::new(line).color(color)).truncate())
                    .on_hover_text(format!("{}\n{}", entry.source.as_str(), detail));
            }
        });
}

fn paint(ui: &egui::Ui, response: &egui::Response, state: Indicator) {
    let center = response.rect.center();
    let stroke = egui::Stroke::new(1.5_f32, crate::theme::TEXT);
    let p = ui.painter();
    match state {
        Indicator::Busy => egui::Spinner::new()
            .size(17.)
            .color(crate::theme::TEXT)
            .paint_at(
                ui,
                egui::Rect::from_center_size(center, egui::vec2(17., 17.)),
            ),
        Indicator::Paused => {
            for x in [-3.5, 3.5] {
                p.rect_filled(
                    egui::Rect::from_center_size(center + egui::vec2(x, 0.), egui::vec2(3., 13.)),
                    0.,
                    crate::theme::TEXT,
                );
            }
        }
        Indicator::Idle => {
            p.rect_stroke(
                egui::Rect::from_center_size(center, egui::vec2(14., 18.)),
                1.,
                stroke,
                egui::StrokeKind::Inside,
            );
            for y in [-4., 0., 4.] {
                p.line_segment(
                    [center + egui::vec2(-4., y), center + egui::vec2(4., y)],
                    stroke,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn production_rotation_updates_sqlite_and_publishes_the_confirmed_collection() {
        use photosuite_application::{
            processing::{
                maintenance::{Input, Maintenance},
                rotation::Store,
            },
            runtime::{MaintenanceRunState, MaintenanceTask},
        };
        use std::{
            sync::Arc,
            time::{Duration, Instant},
        };
        let mut suite = super::super::layout_tests::test_suite();
        let library = tempfile::tempdir().unwrap();
        let root = library.path();
        let store = Arc::new(crate::runtime_state_fs::MaintenanceStore);
        suite.services.maintenance_state = Some(store.clone());
        suite.services.repository = Arc::new(crate::infrastructure::FileSystemRepository {
            priority: suite.services.work_priority.clone(),
            audio: suite.services.audio_source.clone(),
        });
        let stop = std::sync::atomic::AtomicBool::new(false);
        let gone = root.join("2025/03/gone.jpg");
        suite
            .services
            .repository
            .store_collection_inventory(root, std::slice::from_ref(&gone), &stop)
            .unwrap();
        std::fs::create_dir_all(root.join("2026/04")).unwrap();
        let added = root.join("2026/04/new.jpg");
        std::fs::write(&added, b"collection scan uses paths only").unwrap();
        suite.maintenance_rotation.start(root, &suite.services);
        let deadline = Instant::now() + Duration::from_secs(3);
        while suite.maintenance_rotation.busy() {
            assert!(Instant::now() < deadline);
            Maintenance {
                audio: &mut suite.audio_library,
                geo: &mut suite.geo_sweep,
                queue: &mut suite.transcription_queue,
                model: &mut suite.transcription,
                repeats: &mut suite.processing_repeats,
                comments: &mut suite.comments,
                organization: &mut suite.organization,
                preparation: &mut suite.audio_preparation,
            }
            .rotate(
                &mut suite.maintenance_rotation,
                &suite.services,
                &Input {
                    root: Some(root),
                    items: &[],
                    inventory_complete: true,
                    index_busy: false,
                    audio_active: false,
                },
                None,
                false,
                &mut suite.collection,
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let state = store.load(root).unwrap().0;
        assert_eq!(state.last_step, Some(MaintenanceTask::CollectionInventory));
        assert_eq!(state.state, Some(MaintenanceRunState::Completed));
        assert_eq!(state.number_of_files, Some(1));
        assert!(!suite.maintenance_rotation.due(root, store.as_ref()));
        let mut seen_addition = false;
        let mut seen_removal = false;
        while suite.collection.is_loading() {
            assert!(Instant::now() < deadline);
            if let Some(result) = suite.collection.poll() {
                let batch = result.unwrap();
                seen_addition |= batch.items.iter().any(|media| media.path() == added);
                seen_removal |= batch.removed.contains(&gone);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(seen_addition && seen_removal);
        let cached = suite
            .services
            .repository
            .cached_media(root)
            .unwrap()
            .unwrap();
        assert_eq!(cached.len(), 1);
        assert_eq!(cached[0].path(), added);
    }

    #[test]
    fn shared_activity_reports_the_playback_block_instead_of_spinning() {
        let mut suite = super::super::layout_tests::test_suite();
        suite.root = Some("/Photos".into());
        suite.transcription_complete = true;
        let playback = suite.services.work_priority.audio();
        let activity = suite.processing_activity();
        assert_eq!(activity.state, ActivityState::Waiting);
        assert!(activity.text().contains("Wiedergabe"));
        drop(playback);
        assert_ne!(suite.processing_activity().key, "audio_priority");
    }

    #[test]
    fn startup_retries_a_locked_audio_snapshot_after_collection_publication() {
        use photosuite_application::audio_library::{
            Progress, Repository, Session, Snapshot, Stage,
        };
        use std::{
            path::Path,
            sync::{
                Arc,
                atomic::{AtomicBool, AtomicUsize, Ordering},
            },
        };

        #[derive(Default)]
        struct LockedOnce(AtomicUsize);
        impl Repository for LockedOnce {
            fn read(&self, _: &Path) -> Result<Snapshot, String> {
                if self.0.fetch_add(1, Ordering::Relaxed) == 0 {
                    Err("database is locked".into())
                } else {
                    Ok(Snapshot::default())
                }
            }
            fn run(
                &self,
                _: &Path,
                _: Stage,
                _: &AtomicBool,
                _: &dyn Fn(Progress),
            ) -> Result<(), String> {
                panic!("maintenance waits for comment references")
            }
        }
        let mut suite = super::super::layout_tests::test_suite();
        let root = Path::new("/Photos");
        suite.root = Some(root.to_owned());
        let repo = Arc::new(LockedOnce::default());
        suite.audio_library = Session::new(Some(repo.clone()));
        suite.audio_library.open(root);
        let ctx = egui::Context::default();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while suite.audio_library.error().is_empty() {
            suite.poll_transcription_queue(&ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        suite.poll_transcription_queue(&ctx);
        assert!(suite.processing_activity().text().contains("SQLite belegt"));
        assert_eq!(repo.0.load(Ordering::Relaxed), 1);

        suite.transcription_complete = true;
        while !suite.audio_library.loaded() {
            suite.poll_transcription_queue(&ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert_eq!(repo.0.load(Ordering::Relaxed), 2);
        assert!(suite.audio_library.error().is_empty());
    }

    #[test]
    fn diagnostics_progress_is_bucketed_into_five_percent_steps() {
        assert_eq!(progress_bucket(0, 100), 0);
        assert_eq!(progress_bucket(4, 100), 0);
        assert_eq!(progress_bucket(5, 100), 1);
        assert_eq!(progress_bucket(100, 100), 20);
        assert_eq!(progress_bucket(100, 0), 0);
    }

    #[test]
    fn result_log_shows_categories_status_and_transcripts_with_working_filters() {
        use photosuite_application::transcription::queue::{LogCategory, LogEntry, LogStatus};
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let source = crate::domain::tags::LibraryFile::new("2026/01/interview.wav".into()).unwrap();
        let log = std::collections::VecDeque::from([
            LogEntry {
                source: source.clone(),
                text: None,
                category: LogCategory::Status,
                status: LogStatus::Active,
                error: None,
            },
            LogEntry {
                source: source.clone(),
                text: None,
                category: LogCategory::Information,
                status: LogStatus::Completed,
                error: None,
            },
            LogEntry {
                source: source.clone(),
                text: None,
                category: LogCategory::Error,
                status: LogStatus::Failed,
                error: Some("Codecfehler".into()),
            },
            LogEntry {
                source,
                text: Some("Transkribierter Beispielsatz".into()),
                category: LogCategory::Transcript,
                status: LogStatus::Completed,
                error: None,
            },
        ]);
        let frame = |events| {
            ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(600., 700.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| result_log(ui, &log));
                },
            )
        };
        let output = frame(vec![]);
        let texts = || {
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let rows = texts();
        assert!(rows.iter().any(|text| text.contains("Status · Aktiv")));
        assert!(
            rows.iter()
                .any(|text| text.contains("Info · Abgeschlossen"))
        );
        assert!(
            rows.iter()
                .any(|text| text.contains("Fehler · Fehlgeschlagen"))
        );
        assert!(rows.iter().any(|text| text.contains("Codecfehler")));
        assert!(
            rows.iter()
                .any(|text| text.contains("Transkribierter Beispielsatz"))
        );
        let checkbox = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "Transkripte" => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap();
        let _ = frame(vec![
            egui::Event::PointerMoved(checkbox),
            egui::Event::PointerButton {
                pos: checkbox,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            egui::Event::PointerButton {
                pos: checkbox,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ]);
        let filtered = frame(vec![]);
        assert!(!filtered.shapes.iter().any(|shape| matches!(
            &shape.shape,
            egui::Shape::Text(text) if text.galley.text().contains("Transkribierter Beispielsatz")
        )));
    }

    #[test]
    fn overview_keeps_all_eight_rows_and_transport_buttons_toggle_pause_resume() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.style_mut(|style| style.animation_time = 0.);
        let mut suite = super::super::layout_tests::test_suite();
        suite.root = Some("/Photos".into());
        let frame = |suite: &mut Suite, events| {
            ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(600., 1800.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| suite.transcription_popup(ui));
                },
            )
        };
        let output = frame(&mut suite, vec![]);
        assert!(!output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.text()=="Details")),"details belong in the corresponding step card");
        for label in [
            "Audiobestand",
            "Audiodauern",
            "Medienzuordnungen",
            "Audio-Jahresübersicht",
            "GPS & Orte",
            "Whisper-Modell",
            "Transkriptionsprüfung",
            "Transkription",
        ] {
            assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.text()==label)),"missing queue step {label}");
        }
        let mut buttons = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.rect.size() == egui::vec2(34., 34.)
                        && shape.clip_rect.contains_rect(rect.rect) =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let footer_y = buttons
            .iter()
            .map(|rect| rect.top())
            .max_by(f32::total_cmp)
            .unwrap();
        buttons.retain(|rect| (rect.top() - footer_y).abs() < 0.1);
        buttons.sort_by(|a, b| a.left().total_cmp(&b.left()));
        buttons.dedup();
        assert_eq!(buttons.len(), 2);
        assert_eq!(buttons[0].top(), buttons[1].top());
        let retry = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "Fehler erneut versuchen" => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap();
        assert!((retry.y - buttons[0].center().y).abs() < 2.);
        let card_title = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "Audio-Jahresübersicht" => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap();
        for pressed in [true, false] {
            let _ = frame(
                &mut suite,
                vec![
                    egui::Event::PointerMoved(card_title),
                    egui::Event::PointerButton {
                        pos: card_title,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        let unchanged = frame(&mut suite, vec![]);
        let repeat = unchanged
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.rect.size() == egui::vec2(34., 34.)
                        && (rect.rect.center().y - card_title.y).abs() < 3.
                        && rect.rect.center().x > card_title.x =>
                {
                    Some(rect.rect.center())
                }
                _ => None,
            })
            .unwrap();
        for pressed in [true, false] {
            let _ = frame(
                &mut suite,
                vec![
                    egui::Event::PointerMoved(repeat),
                    egui::Event::PointerButton {
                        pos: repeat,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        assert!(
            suite
                .processing_repeats
                .contains(photosuite_application::processing::Step::Years)
        );
        let after_repeat = frame(&mut suite, vec![]);
        let pos = after_repeat
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.rect.size() == egui::vec2(34., 34.)
                        && shape.clip_rect.contains_rect(rect.rect) =>
                {
                    Some(rect.rect.center())
                }
                _ => None,
            })
            .max_by(|a, b| a.y.total_cmp(&b.y).then_with(|| b.x.total_cmp(&a.x)))
            .unwrap();
        for expected in [Mode::Paused, Mode::Running] {
            for pressed in [true, false] {
                let _ = frame(
                    &mut suite,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
            assert_eq!(suite.transcription_queue.mode(), expected);
        }
        let rows = photosuite_application::processing::steps(
            &suite.audio_library,
            &suite.geo_sweep,
            &suite.transcription_queue,
            &suite.transcription,
            suite.transcription_seen.as_ref(),
        );
        assert_eq!(rows.len(), 8);
        assert!(
            rows[..4]
                .iter()
                .all(|row| row.state == photosuite_application::processing::StepState::Complete)
        );
    }
    #[test]
    fn model_errors_are_visible_and_restart_rechecks_the_model_without_restarting_finished_gps() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.style_mut(|s| s.animation_time = 0.);
        let mut suite = super::super::layout_tests::test_suite();
        suite.root = Some("/Fotos".into());
        suite.transcription_complete = true;
        suite.geo_sweep.sync(std::path::Path::new("/Fotos"), vec![]);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while !suite.geo_sweep.complete() {
            suite.geo_sweep.poll(true);
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        suite
            .transcription
            .report_error("Modellprüfung fehlgeschlagen".into());
        let frame = |suite: &mut Suite, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(360., 400.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| suite.transcription_popup(ui));
                },
            )
        };
        fn position(output: &egui::FullOutput, label: &str) -> Option<egui::Pos2> {
            output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == label => {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
        }
        let output = frame(&mut suite, vec![]);
        assert!(
            position(
                &output,
                "Whisper-Modell konnte nicht geprüft werden · Details unter Fehler"
            )
            .is_some()
        );
        assert!(position(&output, "Fehler (1)").is_some());
        let pos = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect)
                    if rect.rect.size() == egui::vec2(34., 34.)
                        && shape.clip_rect.contains_rect(rect.rect) =>
                {
                    Some(rect.rect.center())
                }
                _ => None,
            })
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap();
        for pressed in [true, false] {
            let _ = frame(
                &mut suite,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        assert!(suite.transcription.error().is_empty());
        assert!(suite.geo_sweep.complete());
        while suite.transcription.busy() || suite.transcription.prepared().is_none() {
            suite.poll_transcription_queue(&ctx);
            suite.transcription.poll();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(suite.transcription.prepared().is_some());
        assert_eq!(suite.transcription_queue.mode(), Mode::Running);
    }
    #[test]
    fn pinned_popup_only_closes_when_its_parent_button_is_clicked_again() {
        fn frame(
            ctx: &egui::Context,
            suite: &mut Suite,
            events: Vec<egui::Event>,
        ) -> egui::FullOutput {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(800., 600.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        suite.transcription_button(ui);
                        ui.add_space(440.);
                        let _ = ui.button("Außerhalb");
                    });
                },
            )
        }
        fn text_position(output: &egui::FullOutput, text: &str) -> Option<egui::Pos2> {
            output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == text => {
                    Some(t.pos + t.galley.size() / 2.)
                }
                _ => None,
            })
        }
        fn click(ctx: &egui::Context, suite: &mut Suite, pos: egui::Pos2) -> egui::FullOutput {
            for pressed in [true, false] {
                let _ = frame(
                    ctx,
                    suite,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
            frame(ctx, suite, vec![])
        }
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.style_mut(|s| s.animation_time = 0.);
        let mut suite = super::super::layout_tests::test_suite();
        let output = frame(&ctx, &mut suite, vec![]);
        let parent = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.rect.size() == egui::vec2(14., 18.) => {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .unwrap();
        let title = "Verarbeitung";
        assert!(text_position(&output, title).is_none());
        let output = click(&ctx, &mut suite, parent);
        assert!(text_position(&output, title).is_some());
        let action = text_position(&output, "Übersicht").unwrap();
        let output = click(&ctx, &mut suite, action);
        assert!(
            text_position(&output, title).is_some(),
            "internal action closed popup"
        );
        let outside = text_position(&output, "Außerhalb").unwrap();
        let output = click(&ctx, &mut suite, outside);
        assert!(
            text_position(&output, title).is_some(),
            "outside click closed popup"
        );
        let _ = frame(
            &ctx,
            &mut suite,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        let output = frame(&ctx, &mut suite, vec![]);
        assert!(
            text_position(&output, title).is_some(),
            "Escape closed popup"
        );
        let output = click(&ctx, &mut suite, parent);
        assert!(
            text_position(&output, title).is_none(),
            "parent failed to close popup"
        );
    }

    #[test]
    fn popup_sections_and_controls_fit_with_long_gps_errors_at_all_supported_sizes() {
        use crate::domain::tags::LibraryFile;
        use photosuite_application::media_geo::{
            Fingerprint, Position, Repository, ResolvedPlace, Snapshot,
        };
        use std::{
            path::Path,
            sync::{Arc, atomic::AtomicBool},
        };
        struct Invalid;
        impl Repository for Invalid {
            fn inspect(
                &self,
                _: &Path,
                _: &LibraryFile,
                _: &AtomicBool,
            ) -> Result<Snapshot, String> {
                Ok(Snapshot {
                    fingerprint: Fingerprint {
                        bytes: 1,
                        modified: "now".into(),
                    },
                    position: Position::Invalid(
                        "Datei konnte nicht gelesen werden 日本語\n".repeat(200),
                    ),
                    resolved: None,
                    place_dataset: None,
                })
            }
            fn save_place(
                &self,
                _: &Path,
                _: &LibraryFile,
                _: &Fingerprint,
                _: &ResolvedPlace,
                _: &AtomicBool,
            ) -> Result<(), String> {
                unreachable!()
            }
        }
        struct BrokenGeodata;
        impl photosuite_application::geodata::Store for BrokenGeodata {
            fn locations(&self) -> photosuite_application::geodata::Locations {
                photosuite_application::geodata::Locations {
                    archive: "archive.zip".into(),
                    database: "places.sqlite".into(),
                    preferences: "preferences.plist".into(),
                }
            }
            fn inspect(
                &self,
                _: &AtomicBool,
                _: &(dyn Fn(photosuite_application::geodata::Progress) + Sync),
            ) -> Result<photosuite_application::geodata::Prepared, String> {
                Err("Die lokalen Ortsdaten konnten nicht geprüft werden 日本語".repeat(100))
            }
            fn prepare(
                &self,
                _: bool,
                _: &AtomicBool,
                _: &(dyn Fn(photosuite_application::geodata::Progress) + Sync),
            ) -> Result<photosuite_application::geodata::Prepared, String> {
                unreachable!()
            }
        }
        for (width, height) in [(360., 400.), (600., 400.), (1280., 720.)] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            ctx.style_mut(|s| s.animation_time = 0.);
            let mut suite = super::super::layout_tests::test_suite();
            suite.root = Some("/Fotos".into());
            suite.transcription_complete = true;
            suite.geo_sweep =
                photosuite_application::geo_sweep::Session::new(Arc::new(Invalid), Arc::default())
                    .with_places(Arc::new(BrokenGeodata), suite.services.places.clone());
            suite.geo_sweep.sync(
                Path::new("/Fotos"),
                vec![LibraryFile::new(format!("2023/01/{}.jpg", "lang".repeat(100))).unwrap()],
            );
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while !suite.geo_sweep.complete() {
                suite.geo_sweep.poll(true);
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            for mode in [Mode::Running, Mode::Paused, Mode::Stopped] {
                suite.transcription_queue.set_mode(mode);
                for section in 0..3u8 {
                    for frame in 0..3 {
                        let mut bounds = None;
                        let output = ctx.run(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(width, height),
                                )),
                                ..Default::default()
                            },
                            |ctx| {
                                let shown = egui::Popup::new(
                                    egui::Id::new("section_popup"),
                                    ctx.clone(),
                                    egui::pos2(width - 20., 40.),
                                    egui::LayerId::background(),
                                )
                                .width((width - 32.).min(560.))
                                .show(|ui| {
                                    ui.set_width((width - 48.).min(544.));
                                    ui.data_mut(|d| {
                                        d.insert_temp(
                                            ui.id().with("transcription_section"),
                                            section,
                                        )
                                    });
                                    suite.transcription_popup(ui);
                                    ui.min_rect()
                                })
                                .unwrap();
                                bounds = Some((shown.response.rect, shown.inner));
                            },
                        );
                        let (outer, inner) = bounds.unwrap();
                        assert!(outer.contains_rect(inner));
                        assert!(
                            outer.width() <= width && outer.height() < height - 40.,
                            "section {section}, {mode:?}: {outer:?}"
                        );
                        if frame >= 2 {
                            assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(t) if t.galley.job.text=="Fehler erneut versuchen")),"controls must remain reachable: section {section}, {mode:?}");
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn progress_popup_grows_to_its_content_and_fits_small_windows() {
        for (width, height) in [(360., 400.), (600., 400.), (1280., 720.)] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            ctx.style_mut(|s| s.animation_time = 0.);
            let mut suite = super::super::layout_tests::test_suite();
            for _ in 0..4 {
                let mut bounds = None;
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, height),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        let popup_width = (width - 32.).clamp(240., 560.);
                        let shown = egui::Popup::new(
                            egui::Id::new("layout_popup"),
                            ctx.clone(),
                            egui::pos2(width - 20., 40.),
                            egui::LayerId::background(),
                        )
                        .width(popup_width)
                        .show(|ui| {
                            ui.set_width(popup_width - 16.);
                            suite.transcription_popup(ui);
                            ui.min_rect()
                        })
                        .unwrap();
                        bounds = Some((shown.response.rect, shown.inner));
                    },
                );
                let (outer, content) = bounds.unwrap();
                assert!(
                    outer.contains_rect(content),
                    "content clipped: {outer:?} {content:?}"
                );
                assert!(outer.height() < height - 40.);
                assert!(outer.width() <= width);
            }
        }
    }

    #[test]
    fn long_multiline_unicode_details_remain_compact_and_can_be_paged() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let text = "ÄÖÜ 日本語 😀\n".repeat(1000);
        let id = egui::Id::new("long_text");
        let mut next = None;
        for frame in 0..4 {
            let mut events = vec![];
            if frame == 2 || frame == 3 {
                let pos = next.unwrap();
                events.push(egui::Event::PointerMoved(pos));
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: frame == 2,
                    modifiers: Default::default(),
                });
            }
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(360., 400.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::Area::new(egui::Id::new("details"))
                        .fixed_pos(egui::pos2(10., 10.))
                        .show(ctx, |ui| {
                            ui.set_width(300.);
                            paged_text(ui, id, &text, true);
                            assert!(ui.min_rect().height() < 200.);
                        });
                },
            );
            for shape in &output.shapes {
                if let egui::Shape::Text(t) = &shape.shape
                    && t.galley.text() == "Weiter"
                {
                    next = Some(t.pos + t.galley.size() / 2.);
                }
            }
        }
        assert!(next.is_some());
        // The visible page changed through the real button, not a mutated test snapshot.
        assert!(
            ctx.data(|d| d.get_temp::<usize>(egui::Id::new("details").with(id)))
                .is_some_and(|page| page == 1)
        );
    }

    #[test]
    fn document_spinner_and_pause_share_geometry_and_busy_requests_animation() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for state in [Indicator::Idle, Indicator::Busy, Indicator::Paused] {
            let mut bounds = None;
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let response =
                        crate::theme::transport_button(ui, true, egui::vec2(34., 34.), "");
                    bounds = Some(response.rect);
                    paint(ui, &response, state);
                });
            });
            assert_eq!(bounds.unwrap().size(), egui::vec2(34., 34.));
            let lines = output
                .shapes
                .iter()
                .filter(|s| matches!(s.shape, egui::Shape::LineSegment { .. }))
                .count();
            let bars=output.shapes.iter().filter(|s|matches!(&s.shape,egui::Shape::Rect(r) if r.rect.size()==egui::vec2(3.,13.))).count();
            match state {
                Indicator::Idle => {
                    assert_eq!(lines, 3);
                    assert_eq!(bars, 0);
                }
                Indicator::Paused => assert_eq!(bars, 2),
                Indicator::Busy => assert!(
                    output
                        .shapes
                        .iter()
                        .any(|s| matches!(&s.shape,egui::Shape::Path(p) if p.points.len()>5))
                ),
            }
        }
    }
    #[test]
    fn incomplete_inventory_and_gps_preflight_hold_transcription() {
        let mut suite = super::super::layout_tests::test_suite();
        suite.root = Some("/Fotos".into());
        let ctx = egui::Context::default();
        suite.poll_transcription_queue(&ctx);
        assert!(suite.transcription_queue.held());
        suite.transcription_complete = true;
        suite.poll_transcription_queue(&ctx);
        assert!(
            suite.transcription_queue.held(),
            "GPS must finish before inference"
        );
    }
    #[test]
    fn overview_places_transcription_to_the_right_of_the_player_without_overflow() {
        for width in [360., 600., 1280.] {
            let mut suite = super::super::layout_tests::test_suite();
            suite.root = Some("/Fotos".into());
            suite.transcription_complete = true;
            suite.geo_sweep.sync(std::path::Path::new("/Fotos"), vec![]);
            let ready_deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while !suite.geo_sweep.complete() {
                suite.geo_sweep.poll(true);
                assert!(std::time::Instant::now() < ready_deadline);
                std::thread::yield_now();
            }
            suite.comments.load("/Fotos".into());
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while !suite.comments.is_loaded() {
                suite.comments.poll();
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            suite
                .transcription_queue
                .sync(std::path::Path::new("/Fotos"), vec![], true);
            while !suite.transcription_queue.planned() {
                suite.transcription_queue.poll();
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            assert_eq!(suite.processing_activity().state, ActivityState::Idle);
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            ctx.style_mut(|s| s.animation_time = 0.);
            for frame in 0..3 {
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 600.),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default()
                            .show(ctx, |ui| suite.page_heading(ui, "November 2026"));
                    },
                );
                if frame == 0 {
                    continue;
                }
                let boxes = output
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Rect(r) if r.rect.size() == egui::vec2(34., 34.) => {
                            Some(r.rect)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert!(boxes.len() >= 3);
                for rect in &boxes {
                    assert!(rect.right() <= width + 1.);
                    assert!((rect.center().y - boxes[0].center().y).abs() < 0.5);
                }
                let icon = output
                    .shapes
                    .iter()
                    .find_map(|s| match &s.shape {
                        egui::Shape::Rect(r) if r.rect.size() == egui::vec2(14., 18.) => {
                            Some(r.rect)
                        }
                        _ => None,
                    })
                    .unwrap();
                assert!(icon.center().x > boxes[1].center().x);
            }
        }
    }
}
