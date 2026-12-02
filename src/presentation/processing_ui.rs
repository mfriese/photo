//! Shared formatting only; no I/O, persistence or workflow decisions.
use crate::theme;
use eframe::egui;
pub(super) fn file(ui: &mut egui::Ui, label: &str, path: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).small().color(theme::MUTED));
        ui.add(
            egui::Label::new(egui::RichText::new(path.rsplit('/').next().unwrap_or(path)).strong())
                .truncate(),
        )
        .on_hover_text(path);
    });
}
pub(super) fn value(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(theme::MUTED));
        ui.add(egui::Label::new(value).truncate())
            .on_hover_text(value);
    });
}
#[derive(Default)]
pub(super) struct StepActions {
    pub repeat: bool,
    pub model_settings: bool,
    pub geo_settings: bool,
    pub reveal: bool,
}

#[derive(Clone, Copy)]
enum Extra {
    Model,
    Places,
    Reveal,
}

pub(super) fn step(
    ui: &mut egui::Ui,
    row: &photosuite_application::processing::StepStatus,
    enabled: bool,
    queued: bool,
    last_result: Option<&photosuite_application::transcription::queue::Receipt>,
) -> StepActions {
    use photosuite_application::processing::{Step, StepState};
    let label = match row.step {
        Step::AudioInventory => "Audiobestand",
        Step::AudioDurations => "Audiodauern",
        Step::Metadata => "Medienzuordnungen",
        Step::Years => "Audio-Jahresübersicht",
        Step::Locations => "GPS & Orte",
        Step::Model => "Whisper-Modell",
        Step::Planning => "Transkriptionsprüfung",
        Step::Transcription => "Transkription",
    };
    let (state, color) = if queued {
        ("Vorgemerkt", theme::ACCENT)
    } else {
        match row.state {
            StepState::Pending => ("Wartet", theme::MUTED),
            StepState::Active => ("Aktiv", theme::ACCENT),
            StepState::Paused => ("Pausiert", theme::MUTED),
            StepState::Complete => ("Fertig", theme::LEVEL_GREEN),
            StepState::Warning => ("Hinweis", theme::LEVEL_YELLOW),
            StepState::Error => ("Fehler", theme::DANGER),
        }
    };
    let extra = match row.step {
        Step::Model => Some(Extra::Model),
        Step::Locations => Some(Extra::Places),
        Step::Transcription if last_result.is_some() => Some(Extra::Reveal),
        _ => None,
    };
    let path = row
        .current
        .as_deref()
        .map(|path| path.to_string_lossy())
        .or_else(|| {
            last_result
                .filter(|_| row.step == Step::Transcription)
                .map(|result| result.source.as_str().into())
        });
    let count = if row.total > 0
        || (row.step == Step::Metadata
            && matches!(row.state, StepState::Active | StepState::Complete))
    {
        format!("{} / {}", row.checked, row.total)
    } else {
        String::new()
    };
    let detail = path
        .as_deref()
        .map(|path| path.rsplit('/').next().unwrap_or(path))
        .unwrap_or(&row.info);
    let detail = detail.lines().next().unwrap_or("");
    let help = match &path {
        Some(path) => format!("{label} · {state}\n{}\n{path}", row.info),
        None => format!("{label} · {state}\n{}", row.info),
    };
    queue_row(
        ui,
        Row {
            label,
            count: &count,
            detail,
            help: &help,
            state,
            color,
            repeat: Some(enabled),
            extra,
        },
    )
}

struct Row<'a> {
    label: &'a str,
    count: &'a str,
    detail: &'a str,
    help: &'a str,
    state: &'a str,
    color: egui::Color32,
    repeat: Option<bool>,
    extra: Option<Extra>,
}

fn queue_row(ui: &mut egui::Ui, row: Row<'_>) -> StepActions {
    let mut actions = StepActions::default();
    theme::queue_step_group(ui, |ui| {
        ui.horizontal(|ui| {
            let gap = ui.spacing().item_spacing.x;
            let controls = usize::from(row.repeat.is_some()) + usize::from(row.extra.is_some());
            let button_gap = f32::from(theme::QUEUE_BUTTON_GAP);
            let controls_width = if controls == 0 {
                0.
            } else {
                gap + controls as f32 * theme::TRANSPORT_EDGE + (controls - 1) as f32 * button_gap
            };
            let width = (ui.available_width() - controls_width).max(1.);
            let response = ui.allocate_response(
                egui::vec2(width, theme::TRANSPORT_EDGE),
                egui::Sense::hover(),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Label,
                    true,
                    format!("{} {} · {}", row.label, row.count, row.state),
                )
            });
            let rect = response.rect;
            let font = egui::FontId::proportional(12.);
            let state = ui
                .painter()
                .layout_no_wrap(row.state.into(), font.clone(), row.color);
            let count = ui
                .painter()
                .layout_no_wrap(row.count.into(), font, theme::MUTED);
            let state_x = rect.right() - state.size().x;
            let text_right = state_x - gap;
            let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
            let paint = |x, galley: std::sync::Arc<egui::Galley>, color| {
                let y = rect.center().y - galley.size().y / 2.;
                painter.galley(egui::pos2(x, y), galley, color);
            };
            let count_space = if row.count.is_empty() {
                0.
            } else {
                count.size().x + gap
            };
            let title = egui::WidgetText::from(egui::RichText::new(row.label).strong())
                .into_galley(
                    ui,
                    Some(egui::TextWrapMode::Truncate),
                    (text_right - rect.left() - count_space).max(1.),
                    egui::TextStyle::Body,
                );
            let mut x = rect.left() + title.size().x + gap;
            paint(rect.left(), title, theme::TEXT);
            if !row.count.is_empty() {
                let next_x = x + count.size().x + gap;
                paint(x, count, theme::MUTED);
                x = next_x;
            }
            if text_right - x > 30. && !row.detail.is_empty() {
                let detail = egui::WidgetText::from(egui::RichText::new(row.detail).small())
                    .into_galley(
                        ui,
                        Some(egui::TextWrapMode::Truncate),
                        text_right - x,
                        egui::TextStyle::Small,
                    );
                paint(x, detail, theme::MUTED);
            }
            paint(state_x, state, row.color);
            response.on_hover_text(row.help);
            ui.spacing_mut().item_spacing.x = button_gap;
            if let Some(extra) = row.extra {
                match extra {
                    Extra::Reveal => {
                        actions.reveal = super::icons::button(
                            ui,
                            super::icons::Icon::Reveal,
                            true,
                            "Ergebnis im Finder anzeigen",
                        )
                        .clicked();
                    }
                    Extra::Model | Extra::Places => {
                        let description = match extra {
                            Extra::Model => "Transkriptionseinstellungen öffnen",
                            _ => "Geodateneinstellungen öffnen",
                        };
                        let button = theme::transport_button(
                            ui,
                            true,
                            egui::Vec2::splat(theme::TRANSPORT_EDGE),
                            "…",
                        );
                        button.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, description)
                        });
                        let clicked = button.on_hover_text(description).clicked();
                        actions.model_settings = clicked && matches!(extra, Extra::Model);
                        actions.geo_settings = clicked && matches!(extra, Extra::Places);
                    }
                }
            }
            if let Some(enabled) = row.repeat {
                actions.repeat = super::icons::button(
                    ui,
                    super::icons::Icon::Reload,
                    enabled,
                    &format!("{} wiederholen", row.label),
                )
                .clicked();
            }
        });
    });
    actions
}

pub(super) fn collection(
    ui: &mut egui::Ui,
    progress: &photosuite_application::collection::CollectionProgress,
) {
    let count = if progress.partitions_total > 0 {
        format!(
            "{} / {}",
            progress.partitions_completed, progress.partitions_total
        )
    } else {
        String::new()
    };
    let detail = if progress.publishing_snapshot {
        "SQLite-Inventar speichern".into()
    } else if let Some(year) = &progress.current_partition {
        format!("Jahr {year} · {} Einträge", progress.entries_inspected)
    } else {
        format!("{} Medien", progress.media_loaded)
    };
    queue_row(
        ui,
        Row {
            label: "Bibliotheksbestand",
            count: &count,
            detail: &detail,
            help: &detail,
            state: "Aktiv",
            color: theme::ACCENT,
            repeat: None,
            extra: None,
        },
    );
}

pub(super) fn rotation(
    ui: &mut egui::Ui,
    rotation: &photosuite_application::processing::rotation::Rotation,
) {
    let active = rotation.status();
    let last = rotation.last.as_ref();
    let task = active
        .as_ref()
        .map(|(task, _)| *task)
        .or_else(|| last.map(|last| last.task));
    let detail = task.map_or("Ein Schritt pro UTC-Tag", |task| task.label());
    let count = if let Some((_, progress)) = &active {
        if progress.total > 0 {
            format!("{} / {}", progress.checked, progress.total)
        } else if progress.checked > 0 {
            format!("{}", progress.checked)
        } else {
            String::new()
        }
    } else {
        last.and_then(|last| last.result.as_ref().ok())
            .map_or_else(String::new, ToString::to_string)
    };
    let (state, color) = if rotation.busy() {
        ("Aktiv", theme::ACCENT)
    } else if rotation.error.is_some() || last.is_some_and(|last| last.result.is_err()) {
        ("Fehler", theme::DANGER)
    } else if last.is_some() {
        ("Fertig", theme::LEVEL_GREEN)
    } else {
        ("Wartet", theme::MUTED)
    };
    queue_row(
        ui,
        Row {
            label: "Tageswartung",
            count: &count,
            detail,
            help: detail,
            state,
            color,
            repeat: None,
            extra: None,
        },
    );
}

// Pagination bounds even arbitrarily long error lists/text without a scroll area.
// State is transient presentation state; no library or application data is changed.
pub(super) fn page_selector(ui: &mut egui::Ui, salt: impl std::hash::Hash, count: usize) -> usize {
    let id = ui.id().with(salt);
    let mut page = ui
        .data_mut(|d| d.get_temp::<usize>(id).unwrap_or(0))
        .min(count.saturating_sub(1));
    if count > 1 {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(page > 0, egui::Button::new("Zurück"))
                .clicked()
            {
                page -= 1;
            }
            ui.label(format!("{} / {count}", page + 1));
            if ui
                .add_enabled(page + 1 < count, egui::Button::new("Weiter"))
                .clicked()
            {
                page += 1;
            }
        });
    }
    ui.data_mut(|d| d.insert_temp(id, page));
    page
}

pub(super) fn paged_text(ui: &mut egui::Ui, id: egui::Id, text: &str, error: bool) {
    // Count line breaks as a full line, avoiding tall pages from many short lines.
    let mut pages = vec![String::new()];
    let mut used = 0;
    // Leave room for both issue navigation and shared processing controls on compact windows.
    let budget = if ui.ctx().content_rect().height() < 480. {
        120
    } else {
        200
    };
    for character in text.chars() {
        let cost = if character == '\n' { 40 } else { 1 };
        if used + cost > budget && used > 0 {
            pages.push(String::new());
            used = 0;
        }
        pages.last_mut().unwrap().push(character);
        used += cost;
    }
    let page = page_selector(ui, id, pages.len());
    let label = egui::RichText::new(&pages[page]);
    ui.add(
        egui::Label::new(if error {
            label.color(crate::theme::DANGER)
        } else {
            label
        })
        .sense(egui::Sense::hover())
        .wrap(),
    );
}

#[cfg(test)]
mod step_tests {
    use super::*;
    use photosuite_application::processing::{Step, StepState, StepStatus};

    #[test]
    fn queue_button_gaps_match_the_top_inset() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(340., 120.),
                )),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    step(
                        ui,
                        &StepStatus {
                            step: Step::Model,
                            state: StepState::Complete,
                            checked: 1,
                            total: 1,
                            info: String::new(),
                            current: None,
                        },
                        true,
                        false,
                        None,
                    );
                });
            },
        );
        let boxes: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect) => Some(rect),
                _ => None,
            })
            .collect();
        let frame = boxes
            .iter()
            .find(|rect| rect.fill == theme::CANVAS && rect.stroke.color == theme::BORDER)
            .unwrap();
        let mut buttons: Vec<_> = boxes
            .iter()
            .filter(|rect| rect.rect.size() == egui::Vec2::splat(theme::TRANSPORT_EDGE))
            .map(|rect| rect.rect)
            .collect();
        buttons.sort_by(|a, b| a.left().total_cmp(&b.left()));
        let [first, last] = buttons.as_slice() else {
            panic!("expected two queue buttons")
        };
        let top = first.top() - frame.rect.top() - frame.stroke.width;
        let right = frame.rect.right() - frame.stroke.width - last.right();
        assert!(top > 0.);
        assert!((right - top).abs() < 0.1);
        assert!((last.left() - first.right() - top).abs() < 0.1);
    }

    #[test]
    fn step_rows_keep_counts_and_buttons_centered_and_ignore_title_clicks() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        for width in [340., 560.] {
            for (state, status) in [
                (StepState::Active, "Aktiv"),
                (StepState::Complete, "Fertig"),
                (StepState::Error, "Fehler"),
            ] {
                let row = StepStatus {
                    step: Step::Transcription,
                    state,
                    checked: 3,
                    total: 10,
                    info: "Info".into(),
                    current: None,
                };
                let draw = |events| {
                    let mut repeated = false;
                    let output = ctx.run(
                        egui::RawInput {
                            events,
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, 120.),
                            )),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                repeated = step(ui, &row, true, false, None).repeat;
                                ui.label("Folgezeile");
                            });
                        },
                    );
                    (output, repeated)
                };
                let position = |output: &egui::FullOutput, label| {
                    output
                        .shapes
                        .iter()
                        .find_map(|shape| {
                            if let egui::Shape::Text(text) = &shape.shape
                                && text.galley.text() == label
                            {
                                return Some(text.pos + text.galley.size() / 2.);
                            }
                            None
                        })
                        .unwrap()
                };
                let (output, _) = draw(vec![]);
                let title = position(&output, "Transkription");
                let count = position(&output, "3 / 10");
                let status = position(&output, status);
                let repeat = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Rect(rect) if rect.rect.size() == egui::vec2(34., 34.) => {
                            Some(rect.rect.center())
                        }
                        _ => None,
                    })
                    .unwrap();
                assert!(title.x < count.x && count.x < status.x && status.x < repeat.x);
                for point in [title, count, status] {
                    assert!((point.y - repeat.y).abs() <= 1.);
                }
                let click = |pos, button| {
                    let mut repeated = false;
                    for pressed in [true, false] {
                        repeated |= draw(vec![
                            egui::Event::PointerMoved(pos),
                            egui::Event::PointerButton {
                                pos,
                                button,
                                pressed,
                                modifiers: Default::default(),
                            },
                        ])
                        .1;
                    }
                    repeated
                };
                assert!(!click(title, egui::PointerButton::Primary));
                assert!(!click(title, egui::PointerButton::Secondary));
                assert_eq!(
                    position(&output, "Folgezeile"),
                    position(&draw(vec![]).0, "Folgezeile")
                );
                assert!(click(repeat, egui::PointerButton::Primary));
            }
        }
    }
}
