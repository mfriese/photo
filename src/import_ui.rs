use crate::import::{self, Event};
use eframe::egui;
use std::path::PathBuf;

const IMPORT_CARD_HEIGHT: f32 = 188.;
#[derive(Default)]
pub struct ImportPanel {
    cleanup: crate::import_cleanup_ui::SourceCleanupDialog,
    pub visible: bool,
    source: Option<PathBuf>,
    target: Option<PathBuf>,
    session: photosuite_application::import_session::ImportSession,
    results_open: bool,
    trash_sources: bool,
    cleanup_pending: bool,
    tags: std::collections::BTreeSet<String>,
    created_tags: std::collections::BTreeSet<String>,
    new_tag: String,
    photo_layout: import::PhotoImportLayout,
    start_error: Option<String>,
}
impl ImportPanel {
    pub fn running(&self) -> bool {
        self.session.running() || self.cleanup.busy()
    }
    pub fn open(&mut self, library: Option<PathBuf>) {
        self.visible = true;
        if !self.session.running() {
            self.target = library;
        }
    }
    /// Both columns reserve exactly half of the available content width.
    fn source_and_target(&mut self, ui: &mut egui::Ui) -> (egui::Rect, f32) {
        let top = ui.cursor().min;
        let width = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        let card_height = IMPORT_CARD_HEIGHT;
        ui.spacing_mut().item_spacing.x = 12.;
        let content_height = ui.columns(2, |columns| {
            let source = crate::theme::content_group(&mut columns[0], |ui| {
                let top = ui.cursor().top();
                ui.set_min_height(card_height);
                crate::theme::section_heading(ui, "Quelle");
                ui.small("Aus diesem Ordner werden alle bekannten Formate in die Bibliothek kopiert. Bilder, Audio und Video werden unterstützt.");
                ui.add_space(8.);
                let text = self
                    .source
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "Keine Quelle gewählt".into());
                ui.add(egui::TextEdit::singleline(&mut text.as_str()).desired_width(f32::INFINITY))
                    .on_hover_text(text);

                ui.add_space(
                    (top + card_height - ui.cursor().top() - crate::theme::TRANSPORT_EDGE
                        - ui.spacing().item_spacing.y)
                        .max(0.),
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), crate::theme::TRANSPORT_EDGE),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                    use crate::presentation::icons::{self, Icon};
                    let enabled = ui.is_enabled();
                    if icons::button(ui, Icon::Reveal, enabled, "Quellordner wählen …")
                        .clicked()
                        && let Some(path) = rfd::FileDialog::new().pick_folder()
                    {
                        self.source = Some(path);
                    }
                });
                ui.min_rect().height()
            });
            let target = crate::theme::content_group(&mut columns[1], |ui| {
                ui.set_min_height(card_height);
                crate::theme::section_heading(ui, "Ziel");
                ui.small("Ziel ist die aktuell gewählte Bibliothek. Fotos können nach Jahr/Monat sortiert oder bei Digitalisierungen aus anderen Jahren im gesonderten Ordner „scans“ des ermittelten Jahres abgelegt werden.");
                ui.add_space(12.);
                let text = self
                    .target
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "Keine Bibliothek geöffnet".into());
                ui.add(egui::TextEdit::singleline(&mut text.as_str()).desired_width(f32::INFINITY))
                    .on_hover_text(text);
                ui.add_space(12.);
                ui.radio_value(
                    &mut self.photo_layout,
                    import::PhotoImportLayout::YearMonth,
                    "[Jahr]/[Monat]",
                );
                ui.radio_value(
                    &mut self.photo_layout,
                    import::PhotoImportLayout::Scans,
                    "[Jahr]/scans",
                );
                ui.min_rect().height()
            });
            source.inner.max(target.inner)
        });
        ui.spacing_mut().item_spacing.x = gap;
        (
            egui::Rect::from_min_max(
                top,
                egui::pos2(
                    top.x + width,
                    ui.cursor().top() - ui.spacing().item_spacing.y,
                ),
            ),
            content_height,
        )
    }
    fn tags(
        &mut self,
        ui: &mut egui::Ui,
        choices: &[String],
        card_height: f32,
    ) -> egui::scroll_area::ScrollAreaOutput<()> {
        crate::theme::content_group(ui, |ui| {
            ui.set_min_height(card_height);
            ui.columns(2, |columns| {
                let ui = &mut columns[0];
                crate::theme::section_heading(ui, "Tags");
                ui.small("Medien beim Import automatisch Tags zuweisen. Sie können neue Tags anlegen oder vorhandene auswählen. Jedes Medium in diesem Import wird mit diesen Tags versehen.");
                ui.add_space(12.);
                let submit = ui.horizontal(|ui| {
                    let height = 28.;
                    let available = ui.available_width() - ui.spacing().item_spacing.x;
                    let button_width = (available - 32.).clamp(0., 100.);
                    let input_width = available - button_width;
                    let input = ui.add(
                        egui::TextEdit::singleline(&mut self.new_tag)
                            .hint_text("Neuer Tag")
                            .vertical_align(egui::Align::Center)
                            .desired_width((input_width - 8.).max(0.))
                            .min_size(egui::vec2(input_width, height)),
                    );
                    let button = ui.add_sized(
                        [button_width, height],
                        egui::Button::new("Hinzufügen").wrap_mode(egui::TextWrapMode::Truncate),
                    );
                    button.clicked()
                        || ((input.has_focus() || input.lost_focus())
                            && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                }).inner;
                if submit {
                    match crate::domain::tags::normalize_tag_name(&self.new_tag) {
                        Ok(tag) => {
                            if !choices.contains(&tag) {
                                self.created_tags.insert(tag.clone());
                            }
                            self.tags.insert(tag);
                            self.new_tag.clear();
                            self.start_error = None;
                        }
                        Err(error) => self.start_error = Some(error),
                    }
                }

                let query = self.new_tag.trim().to_lowercase();
                let all: std::collections::BTreeSet<_> =
                    choices.iter().chain(self.created_tags.iter()).chain(self.tags.iter()).cloned().collect();
                egui::ScrollArea::vertical()
                    .id_salt("import_tag_cloud")
                    .max_height(card_height)
                    .min_scrolled_height(card_height)
                    .auto_shrink([false, false])
                    .show(&mut columns[1], |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(3., 3.);
                            for tag in all {
                                if !tag.to_lowercase().contains(&query) {
                                    continue;
                                }
                                if crate::theme::tag_chip(ui, &tag, self.tags.contains(&tag)).clicked()
                                    && !self.tags.remove(&tag)
                                {
                                    self.tags.insert(tag);
                                }
                            }
                        });
                    })
            })
        }).inner
    }
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        services: &crate::application::Services,
        library: Option<&std::path::Path>,
        tag_choices: Vec<String>,
    ) -> Option<PathBuf> {
        self.session.poll();
        let refresh = self.session.take_refresh();
        if self.session.running() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        } else {
            self.target = library.map(std::path::Path::to_path_buf);
            if std::mem::take(&mut self.cleanup_pending) {
                match self.session.copied_cleanup_request() {
                    Ok(Some(request)) => {
                        self.cleanup.open(request, services.import_cleanup.clone())
                    }
                    Ok(None) => {}
                    Err(error) => self.start_error = Some(error),
                }
            }
        }

        if self.cleanup.busy() {
            self.cleanup.show(ctx, services.import_cleanup.clone());
        } else if self.results_open {
            self.show_results(ctx);
        } else {
            self.show_configuration(ctx, services, &tag_choices);
        }
        refresh
    }

    fn show_configuration(
        &mut self,
        ctx: &egui::Context,
        services: &crate::application::Services,
        tag_choices: &[String],
    ) {
        let mut visible = self.visible;
        configuration_dialog(ctx, &mut visible, |ui| {
            crate::options_ui::spacing(ui);
            if self.target.is_none() {
                ui.label("Zum Importieren zuerst eine Bibliothek öffnen.");
            }
            ui.add_enabled_ui(!self.running(), |ui| {
                    let (_, card_height) = self.source_and_target(ui);
                    ui.add_space(8.);
                    self.tags(ui, tag_choices, card_height);
                    ui.add_space(8.);
                    ui.horizontal_wrapped(|ui| {
                        let ready = self.source.is_some() && self.target.is_some();
                        for (title, preview) in [("Testlauf", true), ("Importieren", false)] {
                            if ui.add_enabled(ready, egui::Button::new(title)).clicked() {
                                match self.session.start_configured(
                                    services.importer.clone(),
                                    self.source.clone().unwrap(),
                                    self.target.clone().unwrap(),
                                    import::ImportOptions {
                                        preview,
                                        photo_layout: self.photo_layout,
                                        tagging: (!self.tags.is_empty()).then(|| import::TaggingOptions {
                                            repository: services.organization.clone(),
                                            tags: self.tags.iter().cloned().collect(),
                                        }),
                                    },
                                ) {
                                    Ok(()) => {
                                        self.start_error = None;
                                        self.cleanup_pending = !preview && self.trash_sources;
                                        self.results_open = true;
                                        ctx.request_repaint();
                                    }
                                    Err(error) => self.start_error = Some(error),
                                }
                            }
                        }
                        ui.checkbox(&mut self.trash_sources, "Erfolgreich importierte Quellen in den Papierkorb legen")
                            .on_hover_text("Nach dem Import werden die erfolgreich kopierten Dateien erneut bytegenau geprüft. Die Papierkorbaktion wird separat bestätigt.");
                    });
                    if let Some(error) = &self.start_error {
                        ui.colored_label(crate::theme::IMPORT_ERROR, error);
                    }
                });
        });
        self.visible = visible;
    }

    fn show_results(&mut self, ctx: &egui::Context) {
        let title = if self.session.is_preview() {
            "Testlauf · Ergebnisse"
        } else {
            "Import · Ergebnisse"
        };
        let mut open = self.results_open;
        close_on_escape(ctx, &mut open, self.session.running());
        let mut window = crate::theme::dialog(title)
            .collapsible(false)
            .default_size([950., 560.])
            .max_width((ctx.content_rect().width() - 32.).max(260.))
            .max_height((ctx.content_rect().height() - 48.).max(240.));
        // While running, keep the progress and cancel action accessible.
        if !self.session.running() {
            window = window.open(&mut open);
        }
        window.show(ctx, |ui| {
            crate::options_ui::spacing(ui);
            ui.horizontal_wrapped(|ui| {
                if self.session.running() {
                    if ui.button("Abbrechen").clicked() {
                        self.session.cancel();
                    }
                    let (current, total) = self.session.progress();
                    if total > 0 {
                        ui.add(
                            egui::ProgressBar::new(current as f32 / total as f32)
                                .text(format!("Datei {current} / {total}")),
                        );
                    } else {
                        ui.spinner();
                        ui.label("Dateien werden gesucht …");
                    }
                } else if !self.session.status().is_empty() {
                    ui.label(self.session.status());
                }
            });
            if let Some(error) = &self.start_error {
                ui.colored_label(crate::theme::IMPORT_ERROR, error);
            }
            ui.add_space(6.);
            let height = (ctx.content_rect().height() - 160.).clamp(100., 480.);
            show_results_table(ui, self.session.log(), self.session.target(), height);
        });
        self.results_open = open;
    }
}

fn close_on_escape(ctx: &egui::Context, open: &mut bool, running: bool) {
    if *open
        && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        && !running
    {
        *open = false;
    }
}

/// Resize horizontally as usual, but let the vertical scroll area shrink to its content.
fn configuration_dialog(
    ctx: &egui::Context,
    open: &mut bool,
    body: impl FnOnce(&mut egui::Ui),
) -> Option<egui::InnerResponse<Option<()>>> {
    close_on_escape(ctx, open, false);
    let max_height = (ctx.content_rect().height() - 64.).max(120.);
    crate::theme::dialog("Importieren")
        .open(open)
        .collapsible(false)
        .default_width(700.)
        .max_width((ctx.content_rect().width() - 32.).max(260.))
        .min_height(max_height)
        .max_height(max_height)
        .resizable([true, false])
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("import_configuration")
                .max_height(max_height)
                .min_scrolled_height(0.)
                .auto_shrink([false, true])
                .show(ui, body);
        })
}

fn decision_text(decision: &import::FileDecision) -> &str {
    match decision {
        import::FileDecision::Planned => "Import geplant",
        import::FileDecision::Copied => "Importiert",
        import::FileDecision::SkippedIdentical => "Identisch · übersprungen",
        import::FileDecision::SkippedVideoName => "Videoname vorhanden · übersprungen",
        import::FileDecision::Failed(_) => "Fehler",
        import::FileDecision::Cancelled => "Abgebrochen",
    }
}

fn result_notes(report: &import::FileReport) -> String {
    let mut notes = Vec::new();
    if let import::FileDecision::Failed(error) = &report.decision {
        notes.push(error.clone());
    }
    if let Some(error) = &report.tag_error {
        notes.push(format!("Tagfehler: {error}"));
    }
    if report.decision == import::FileDecision::SkippedVideoName {
        notes.push("Inhalt wurde nicht verglichen".into());
    }
    if report.collision_renamed {
        notes.push("Namenskollision: Nummernzusatz".into());
    }
    if let Some(time) = &report.captured {
        notes.push(format!(
            "Datum: {}{}",
            if time.is_fallback() {
                "Fallback · "
            } else {
                ""
            },
            time.origin()
        ));
    }
    if !report.tags.is_empty() {
        notes.push(format!("Tags: {}", report.tags.join(", ")));
    }
    notes.join(" · ").replace(['\n', '\r', '\t'], " ")
}

fn show_results_table(
    ui: &mut egui::Ui,
    events: &[Event],
    root: Option<&std::path::Path>,
    max_height: f32,
) {
    use egui_extras::{Column, TableBuilder};
    let reports: Vec<_> = events
        .iter()
        .filter_map(|event| event.file_report.as_ref())
        .collect();
    let width = ui.available_width();
    TableBuilder::new(ui)
        .id_salt("import_results")
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(width * 0.25).at_least(48.).clip(true))
        .column(Column::initial(width * 0.37).at_least(64.).clip(true))
        .column(Column::remainder().at_least(64.).clip(true))
        .max_scroll_height(max_height)
        .header(26., |mut header| {
            for label in ["Quelldatei", "Ziel", "Ergebnis"] {
                header.col(|ui| {
                    ui.strong(label);
                });
            }
        })
        .body(|body| {
            body.rows(46., reports.len(), |mut row| {
                let report = reports[row.index()];
                row.col(|ui| {
                    let source = report
                        .source
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    ui.add(egui::Label::new(source).truncate())
                        .on_hover_text(report.source.display().to_string());
                });
                row.col(|ui| {
                    let relative = report
                        .target
                        .as_deref()
                        .and_then(|path| root.and_then(|root| path.strip_prefix(root).ok()))
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| "–".into());
                    ui.add(egui::Label::new(&relative).truncate())
                        .on_hover_text(relative);
                });
                row.col(|ui| {
                    let notes = result_notes(report);
                    ui.vertical(|ui| {
                        let decision = decision_text(&report.decision);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(decision)
                                    .color(crate::theme::import_log_color(report.level())),
                            )
                            .truncate(),
                        )
                        .on_hover_text(decision);
                        if !notes.is_empty() {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&notes).small()).truncate(),
                            )
                            .on_hover_text(notes);
                        }
                    });
                });
            });
        });
}

#[cfg(test)]
mod result_tests {
    use super::*;
    #[test]
    fn result_table_shows_one_row_per_report_relative_targets_and_semantic_colors() {
        for width in [280., 950.] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let events = vec![
                Event {
                    file: 1,
                    total: 2,
                    message: "Metadaten lesen …".into(),
                    outcome: None,
                    file_report: None,
                },
                Event {
                    file: 1,
                    total: 2,
                    message: String::new(),
                    outcome: None,
                    file_report: Some(import::FileReport {
                        source: "/Quelle/photo.jpg".into(),
                        target: Some("/Bibliothek/2026/11/img_20261114_120000.jpg".into()),
                        captured: Some(
                            crate::domain::CaptureTime::parse(
                                "2026:11:14 12:00:00",
                                "Dateisystemdatum",
                            )
                            .unwrap()
                            .with_source(crate::domain::DateSource::FileSystem),
                        ),
                        decision: import::FileDecision::Planned,
                        tags: vec!["scan".into()],
                        tag_error: None,
                        collision_renamed: true,
                    }),
                },
                Event {
                    file: 2,
                    total: 2,
                    message: String::new(),
                    outcome: None,
                    file_report: Some(import::FileReport {
                        source: "/Quelle/broken.wav".into(),
                        target: None,
                        captured: None,
                        decision: import::FileDecision::Failed("Ungültiges Audioformat".into()),
                        tags: vec![],
                        tag_error: None,
                        collision_renamed: false,
                    }),
                },
            ];
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 500.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        show_results_table(
                            ui,
                            &events,
                            Some(std::path::Path::new("/Bibliothek")),
                            300.,
                        );
                    });
                },
            );
            let labels: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| {
                    if let egui::Shape::Text(text) = &shape.shape {
                        Some(text)
                    } else {
                        None
                    }
                })
                .collect();
            for label in [
                "photo.jpg",
                "broken.wav",
                "2026/11/img_20261114_120000.jpg",
                "Import geplant",
                "Fehler",
            ] {
                assert_eq!(
                    labels
                        .iter()
                        .filter(|text| text.galley.job.text == label)
                        .count(),
                    1,
                    "{label}"
                );
            }
            assert!(
                !labels
                    .iter()
                    .any(|text| text.galley.job.text.contains("/Quelle/")
                        || text.galley.job.text.contains("/Bibliothek/")
                        || text.galley.job.text.contains("Metadaten lesen"))
            );
            for color in [crate::theme::IMPORT_WARNING, crate::theme::IMPORT_ERROR] {
                assert!(labels.iter().any(|text| {
                    text.galley
                        .job
                        .sections
                        .iter()
                        .any(|section| section.format.color == color)
                }));
            }
            let notes = result_notes(events[1].file_report.as_ref().unwrap());
            assert!(
                notes.contains("Namenskollision")
                    && notes.contains("Fallback")
                    && notes.contains("Tags: scan")
            );
            assert_eq!(
                result_notes(events[2].file_report.as_ref().unwrap()),
                "Ungültiges Audioformat"
            );
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    #[test]
    fn source_target_cards_are_balanced_and_share_heading_typography() {
        for width in [280., 360., 800.] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut panel = ImportPanel {
                source: Some("/Sehr/langer/Pfad/zur/Quelle".into()),
                target: Some("/Sehr/langer/Pfad/zur/Bibliothek".into()),
                ..Default::default()
            };
            let mut region = egui::Rect::NOTHING;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 600.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        crate::options_ui::spacing(ui);
                        let (top_cards, card_height) = panel.source_and_target(ui);
                        region = top_cards;
                        if width == 800. {
                            ui.add_space(8.);
                            let choices: Vec<_> = (0..100).map(|i| format!("tag {i}")).collect();
                            panel.tags(ui, &choices, card_height);
                        }
                    });
                },
            );
            let cards: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(card)
                        if card.fill == crate::theme::SURFACE
                            && card.stroke.color == crate::theme::BORDER =>
                    {
                        Some(card.rect)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(cards.len(), if width == 800. { 3 } else { 2 });
            assert!(
                cards[0].height() < 300.,
                "source card fills the window: {:?}",
                cards[0]
            );
            if width == 800. {
                assert!(
                    (cards[0].height() - cards[1].height()).abs() < 1.,
                    "card heights: {cards:?}"
                );
                assert!(
                    (cards[2].height() - cards[0].height()).abs() < 1.,
                    "tag cloud changes the card height: {cards:?}"
                );
            }
            assert!((cards[0].width() - cards[1].width()).abs() < 0.1);
            assert!(cards[0].right() < region.center().x && cards[1].left() > region.center().x);
            assert!(!output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::LineSegment{points,..} if (points[0].x-region.center().x).abs()<0.1 && points[0].x==points[1].x)));
            for heading in ["Quelle", "Ziel"] {
                let text = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == heading => Some(text),
                        _ => None,
                    })
                    .unwrap();
                assert!(text.galley.job.sections.iter().all(
                    |section| section.format.font_id.size == crate::theme::SECTION_HEADING_SIZE
                ));
                if heading == "Quelle" {
                    assert!(text.visual_bounding_rect().right() < region.center().x);
                } else {
                    assert!(text.visual_bounding_rect().left() > region.center().x);
                }
            }
        }
    }
    #[test]
    fn escape_closes_idle_import_windows_and_preserves_running_operations() {
        for (initially_open, running, expected_open) in [
            (true, false, false),
            (true, true, true),
            (false, false, false),
        ] {
            let ctx = egui::Context::default();
            let mut open = initially_open;
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ctx| {
                    close_on_escape(ctx, &mut open, running);
                    assert_eq!(open, expected_open);
                    assert_eq!(
                        ctx.input(|input| input.key_pressed(egui::Key::Escape)),
                        !initially_open
                    );
                },
            );
        }
    }
    #[test]
    fn configuration_fits_content_and_long_tag_cloud_scrolls_independently() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut panel = ImportPanel::default();
        let mut open = true;
        let short = vec!["scan".into()];
        let long: Vec<_> = (0..300).map(|i| format!("tag {i:03}")).collect();
        let mut render = |choices: &[String], extra_height: f32, events: Vec<egui::Event>| {
            let mut window_height = 0.;
            let mut cloud = None;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1200., 900.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    let response = configuration_dialog(ctx, &mut open, |ui| {
                        crate::options_ui::spacing(ui);
                        let (_, height) = panel.source_and_target(ui);
                        ui.add_space(8.);
                        cloud = Some(panel.tags(ui, choices, height));
                        ui.add_space(extra_height);
                        ui.label("Testlauf");
                    });
                    window_height = response.unwrap().response.rect.height();
                },
            );
            (window_height, cloud.unwrap())
        };

        render(&short, 0., vec![]);
        let (short_height, short_cloud) = render(&short, 0., vec![]);
        assert!(short_height < 650., "window height: {short_height}");
        assert!(short_cloud.content_size.y <= short_cloud.inner_rect.height());
        let (long_height, long_cloud) = render(&long, 0., vec![]);
        assert!((short_height - long_height).abs() < 2.);
        assert!(long_cloud.content_size.y > long_cloud.inner_rect.height());
        let position = long_cloud.inner_rect.center();
        render(&long, 0., vec![egui::Event::PointerMoved(position)]);
        render(
            &long,
            0.,
            vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0., -120.),
                modifiers: egui::Modifiers::NONE,
            }],
        );
        let (_, scrolled) = render(&long, 0., vec![]);
        assert!(scrolled.state.offset.y > 0.);

        let (expanded, _) = render(&short, 80., vec![]);
        let (shrunk, _) = render(&short, 0., vec![]);
        assert!(expanded > short_height + 70.);
        assert!((shrunk - short_height).abs() < 2.);
    }
    #[test]
    fn import_tag_input_filters_and_selects_existing_or_new_tags() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut panel = ImportPanel::default();
        let choices = [
            "scan".to_string(),
            "scancode".to_string(),
            "dia".to_string(),
        ];
        let render = |panel: &mut ImportPanel, events: Vec<egui::Event>| {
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
                        crate::options_ui::spacing(ui);
                        panel.tags(ui, &choices, IMPORT_CARD_HEIGHT);
                    });
                },
            )
        };
        let text_position = |output: &egui::FullOutput, label: &str| {
            output.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == label => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
        };
        let click = |pos| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        };
        let output = render(&mut panel, vec![]);
        let input = text_position(&output, "Neuer Tag").unwrap();
        render(&mut panel, click(input));
        let output = render(&mut panel, vec![egui::Event::Text("SCAN".into())]);
        assert!(text_position(&output, "scan").is_some());
        assert!(text_position(&output, "scancode").is_some());
        assert!(text_position(&output, "dia").is_none());
        assert!(panel.tags.is_empty());
        let enter = egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let output = render(&mut panel, vec![enter]);
        assert!(panel.tags.contains("scan"));
        assert!(panel.created_tags.is_empty());
        assert!(panel.new_tag.is_empty());
        assert!(text_position(&output, "dia").is_some());

        panel.new_tag = "Urlaub".into();
        let output = render(&mut panel, vec![]);
        assert!(text_position(&output, "scan").is_none());
        assert!(text_position(&output, "urlaub").is_none());
        let add = text_position(&output, "Hinzufügen").unwrap();
        let output = render(&mut panel, click(add));
        assert!(panel.tags.contains("urlaub"));
        assert!(panel.created_tags.contains("urlaub"));
        let chip = text_position(&output, "urlaub").unwrap();
        let output = render(&mut panel, click(chip));
        assert!(!panel.tags.contains("urlaub"));
        let chip = text_position(&output, "urlaub").unwrap();
        render(&mut panel, click(chip));
        assert!(panel.tags.contains("urlaub"));
        assert!(panel.tags.contains("scan"));
    }
    #[test]
    fn compact_import_tag_chips_are_not_duplicated_and_keep_selection_visible() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut panel = ImportPanel::default();
        panel.tags.insert("scan".into());
        let output = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                panel.tags(ui, &["scan".into(), "dia".into()], IMPORT_CARD_HEIGHT)
            });
        });
        let tags: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if ["scan", "dia"].contains(&text.galley.job.text.as_str()) =>
                {
                    Some(text)
                }
                _ => None,
            })
            .collect();
        assert_eq!(tags.len(), 2);
        assert!(tags.iter().all(|text| {
            text.galley
                .job
                .sections
                .iter()
                .all(|section| section.format.font_id.size == crate::theme::BADGE_FONT_SIZE)
        }));
        assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Rect(rect) if rect.fill==crate::theme::SELECTED && rect.rect.height()<=22.)));
    }
}
