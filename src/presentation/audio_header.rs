//! Compact rendering of the existing shared transport; no decoding or filesystem access.
use crate::domain::{Media, diary_timeline::DiaryTimeline};
use crate::theme;
use eframe::egui;
use photosuite_application::diary::{AudioControl, AudioTransportSnapshot, VerificationProgress};
#[derive(Default)]
pub(super) struct AudioHeader {
    pub draft: photosuite_application::diary::GalleryAudio,
    drag: Option<f64>,
    photo: Option<std::path::PathBuf>,
    followed_scope: Option<String>,
    year_draft: photosuite_application::diary::GalleryAudio,
    gallery_photo_paths: Option<Vec<std::path::PathBuf>>,
    gallery_root: Option<std::path::PathBuf>,
    gallery_visible_indices: Option<Vec<usize>>,
    gallery_visible_len: Option<usize>,
    gallery_items_len: usize,
    gallery_simple_projection: bool,
    gallery_comment_audio: std::collections::BTreeSet<crate::domain::tags::LibraryFile>,
}
#[derive(Default)]
struct Actions {
    start: bool,
    window: bool,
    transcripts: bool,
    control: Option<AudioControl>,
}
#[cfg(test)]
fn controls(
    ui: &mut egui::Ui,
    timeline: Option<&DiaryTimeline>,
    state: &AudioTransportSnapshot,
    progress: &VerificationProgress,
    preparing: bool,
    can_start: bool,
    drag: &mut Option<f64>,
) -> Actions {
    controls_sized(
        ui,
        timeline,
        state,
        progress,
        drag,
        ControlStyle {
            preparing,
            can_start,
            can_window: state.active || can_start,
            transcript_fallback: cfg!(target_os = "macos"),
            size: egui::vec2(theme::TRANSPORT_EDGE, theme::TRANSPORT_EDGE),
        },
    )
}
struct ControlStyle {
    preparing: bool,
    can_start: bool,
    can_window: bool,
    transcript_fallback: bool,
    size: egui::Vec2,
}
fn controls_sized(
    ui: &mut egui::Ui,
    timeline: Option<&DiaryTimeline>,
    state: &AudioTransportSnapshot,
    progress: &VerificationProgress,
    drag: &mut Option<f64>,
    style: ControlStyle,
) -> Actions {
    let ControlStyle {
        preparing,
        can_start,
        can_window,
        transcript_fallback,
        size: button_size,
    } = style;
    let mut actions = Actions::default();
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(width, button_size.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            let caption = if state.active && state.playing {
                "⏸"
            } else {
                "▶"
            };
            if theme::transport_button(
                ui,
                !preparing && !state.failed && (state.active || can_start),
                button_size,
                caption,
            )
            .on_hover_text(if state.playing {
                "Wiedergabe pausieren"
            } else {
                "Wiedergabe starten"
            })
            .clicked()
            {
                if state.active && !preparing && timeline.is_some() {
                    actions.control = Some(AudioControl::Toggle);
                } else {
                    actions.start = true;
                }
            }
            let show_transcripts = transcript_fallback && (preparing || !can_window);
            let extra = if show_transcripts {
                button_size.x + 6.
            } else {
                0.
            };
            let bar_width = (width - button_size.x * 2. - 12. - extra).max(1.);
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(bar_width, button_size.y),
                egui::Sense::click_and_drag(),
            );
            let track = theme::audio_track(
                ui,
                rect,
                if state.active || can_start {
                    theme::RAISED
                } else {
                    theme::DISABLED_BG
                },
                state.active || can_start,
            );
            let mut hover = None;
            if let Some(timeline) = timeline.filter(|_| state.active || can_start) {
                if timeline.is_library() && !timeline.year_blocks().is_empty() {
                    let total: f64 = timeline
                        .year_blocks()
                        .iter()
                        .map(|(_, seconds)| seconds)
                        .sum();
                    let mut offset = 0.;
                    for (index, (year, seconds)) in timeline.year_blocks().iter().enumerate() {
                        let left = track.left() + track.width() * (offset / total) as f32;
                        offset += seconds;
                        let right = track.left() + track.width() * (offset / total) as f32;
                        ui.painter().rect_filled(
                            egui::Rect::from_min_max(
                                egui::pos2(left, track.top()),
                                egui::pos2(right, track.bottom()),
                            ),
                            0.,
                            if index % 2 == 0 {
                                theme::AUDIO_EVEN
                            } else {
                                theme::AUDIO_ODD
                            },
                        );
                        if right - left > 24. {
                            ui.painter().text(
                                egui::pos2((left + right) / 2., track.center().y),
                                egui::Align2::CENTER_CENTER,
                                year,
                                egui::FontId::proportional(11.),
                                theme::TEXT,
                            );
                        }
                        if response
                            .hover_pos()
                            .is_some_and(|p| p.x >= left && p.x <= right)
                        {
                            hover = Some(format!("{year} · {:.0} Minuten", seconds / 60.));
                        }
                    }
                } else {
                    let total: f64 = timeline.clips().iter().map(|c| c.weight()).sum();
                    let mut offset = 0.;
                    for (index, clip) in timeline.clips().iter().enumerate() {
                        let left = track.left() + track.width() * (offset / total) as f32;
                        offset += clip.weight();
                        let right = track.left() + track.width() * (offset / total) as f32;
                        let color = if progress.errors.contains_key(clip.path()) {
                            theme::AUDIO_ERROR
                        } else if !clip.is_verified() {
                            theme::AUDIO_PENDING
                        } else if index % 2 == 1 {
                            theme::AUDIO_ODD
                        } else {
                            theme::AUDIO_EVEN
                        };
                        ui.painter().rect_filled(
                            egui::Rect::from_min_max(
                                egui::pos2(left, track.top()),
                                egui::pos2(right, track.bottom()),
                            ),
                            0.,
                            color,
                        );
                        if right - left > 3. {
                            ui.painter().line_segment(
                                [
                                    egui::pos2(left, track.top()),
                                    egui::pos2(left, track.bottom()),
                                ],
                                egui::Stroke::new(1_f32, theme::TEXT),
                            );
                        }
                        if response
                            .hover_pos()
                            .is_some_and(|p| p.x >= left && p.x <= right)
                        {
                            hover = Some(format!(
                                "{} · {}\n{}",
                                clip.captured()
                                    .map(|d| format!("{} {}", d.date_label(), d.time_label()))
                                    .unwrap_or_else(|| "Datum wird geprüft".into()),
                                if clip.is_verified() {
                                    "geprüft"
                                } else if progress.errors.contains_key(clip.path()) {
                                    "Prüfung fehlgeschlagen"
                                } else {
                                    "vorläufig"
                                },
                                clip.path().display()
                            ));
                        }
                    }
                }
            }
            if state.active && !preparing && timeline.is_some() {
                if response.dragged()
                    && let Some(pos) = response.interact_pointer_pos()
                {
                    *drag = Some(((pos.x - track.left()) / track.width()).clamp(0., 1.) as f64);
                }
                if response.clicked() || response.drag_stopped() {
                    let fraction = response
                        .interact_pointer_pos()
                        .map(|p| ((p.x - track.left()) / track.width()).clamp(0., 1.) as f64)
                        .or(*drag);
                    if let Some(fraction) = fraction {
                        actions.control = Some(AudioControl::Seek(fraction));
                    }
                    *drag = None;
                }
                let fraction = drag.unwrap_or(state.fraction).clamp(0., 1.);
                let x = track.left() + track.width() * fraction as f32;
                ui.painter().line_segment(
                    [
                        egui::pos2(x, rect.top() + 2.),
                        egui::pos2(x, rect.bottom() - 2.),
                    ],
                    egui::Stroke::new(2_f32, theme::TEXT),
                );
                ui.painter()
                    .circle_filled(egui::pos2(x, rect.top() + 3.), 3., theme::TEXT);
            } else {
                *drag = None;
            }
            let date = if state.failed {
                "Audiofehler · Playerfenster öffnen".into()
            } else {
                state
                    .current_date
                    .as_ref()
                    .map(|d| format!("{} {}", d.date_label(), d.time_label()))
                    .unwrap_or_else(|| {
                        timeline
                            .map(|t| {
                                format!(
                                    "{} {}",
                                    crate::audio_labels::kind_label(t.kind()),
                                    t.year()
                                )
                            })
                            .unwrap_or_else(|| "Keine Aufnahmen".into())
                    })
            };
            let help = format!(
                "{date}\n{}\nGeprüft: {} / {} · {} Fehler",
                hover.unwrap_or_else(|| {
                    "Audioleiste · Abschnittsbreiten proportional zur Dauer, grau noch vorläufig"
                        .into()
                }),
                progress.checked,
                progress.total,
                progress.errors.len()
            );
            response.on_hover_text(help);
            let enabled = !preparing && can_window;
            let open = theme::transport_button(ui, enabled, button_size, "");
            let icon = egui::Rect::from_center_size(open.rect.center(), egui::vec2(13., 11.));
            ui.painter().rect_stroke(
                icon,
                1.,
                egui::Stroke::new(1_f32, theme::transport_symbol(enabled, false)),
                egui::StrokeKind::Inside,
            );
            ui.painter().line_segment(
                [
                    egui::pos2(icon.left(), icon.top() + 3.),
                    egui::pos2(icon.right(), icon.top() + 3.),
                ],
                egui::Stroke::new(1_f32, theme::transport_symbol(enabled, false)),
            );
            open.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    open.enabled(),
                    "Player für diese Auswahl öffnen",
                )
            });
            actions.window = open
                .on_hover_text("Player für diese Auswahl öffnen")
                .clicked();
            if show_transcripts {
                let button = theme::transport_button(ui, true, button_size, "");
                let document =
                    egui::Rect::from_center_size(button.rect.center(), egui::vec2(12., 16.));
                let stroke = egui::Stroke::new(1.5_f32, theme::transport_symbol(true, false));
                ui.painter()
                    .rect_stroke(document, 1., stroke, egui::StrokeKind::Inside);
                for y in [-3., 0., 3.] {
                    ui.painter().line_segment(
                        [
                            document.center() + egui::vec2(-3., y),
                            document.center() + egui::vec2(3., y),
                        ],
                        stroke,
                    );
                }
                button.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        true,
                        "Transkripte für diese Auswahl öffnen",
                    )
                });
                actions.transcripts = button
                    .on_hover_text("Transkripte für diese Auswahl öffnen")
                    .clicked();
            }
        },
    );
    actions
}
impl super::Suite {
    pub(super) fn compact_audio(&mut self, ui: &mut egui::Ui, visible: Option<&[usize]>) {
        let Some(root) = &self.root else {
            return;
        };
        let simple_projection = self.group.is_none()
            && self.query.is_empty()
            && !self.videos_only
            && self.tag_view.filters.is_empty()
            && self.place_filter.selected.is_empty();
        let projection_changed = visible.is_some_and(|indices| {
            self.audio_header.gallery_root.as_deref() != Some(root.as_path())
                || self.audio_header.gallery_simple_projection != simple_projection
                || if simple_projection {
                    self.audio_header.gallery_visible_len != Some(indices.len())
                        || self.audio_header.gallery_items_len != self.items.len()
                } else {
                    self.audio_header.gallery_visible_indices.as_deref() != Some(indices)
                }
        });
        let append_from = (projection_changed
            && simple_projection
            && self.audio_header.gallery_simple_projection
            && self.audio_header.gallery_root.as_deref() == Some(root.as_path())
            && self.audio_header.gallery_visible_len.is_some()
            && self.audio_header.gallery_items_len < self.items.len()
            && self.audio_header.gallery_visible_indices.is_some()
            && self.audio_header.gallery_photo_paths.is_some())
        .then_some(self.audio_header.gallery_items_len);
        if let Some(start) = append_from {
            let _operation =
                crate::diagnostics::operation(root, "audio_header.gallery_projection_append");
            let added: Vec<_> = self
                .items
                .iter()
                .enumerate()
                .skip(start)
                .filter(|(_, media)| !media.is_audio())
                .map(|(index, media)| (index, media.clone()))
                .collect();
            let added_photos: Vec<_> = added
                .iter()
                .filter_map(|(_, media)| media.is_photo().then_some(media.clone()))
                .collect();
            if let Some(indices) = &mut self.audio_header.gallery_visible_indices {
                indices.extend(added.iter().map(|(index, _)| *index));
            }
            if let Some(paths) = &mut self.audio_header.gallery_photo_paths {
                paths.extend(added_photos.iter().map(|photo| photo.path().to_owned()));
            }
            self.audio_header.gallery_comment_audio.extend(
                photosuite_application::diary::comment_audio_for_photos(
                    root,
                    &added_photos,
                    self.comments.catalog(),
                ),
            );
            self.audio_header.gallery_visible_len = visible.map(<[usize]>::len);
            self.audio_header.gallery_items_len = self.items.len();
            self.audio_header.gallery_simple_projection = simple_projection;
        } else if projection_changed {
            let _operation =
                crate::diagnostics::operation(root, "audio_header.gallery_projection_rebuild");
            crate::diagnostics::ui_checkpoint(root, "ui.audio_header.gallery_projection");
            let visible_photos: Vec<_> = visible
                .into_iter()
                .flatten()
                .filter_map(|index| self.items.get(*index))
                .filter(|media| media.is_photo())
                .cloned()
                .collect();
            self.audio_header.gallery_photo_paths = Some(
                visible_photos
                    .iter()
                    .map(|photo| photo.path().to_owned())
                    .collect(),
            );
            self.audio_header.gallery_comment_audio =
                photosuite_application::diary::comment_audio_for_photos(
                    root,
                    &visible_photos,
                    self.comments.catalog(),
                );
            self.audio_header.gallery_visible_indices = visible.map(<[usize]>::to_vec);
            self.audio_header.gallery_visible_len = visible.map(<[usize]>::len);
            self.audio_header.gallery_items_len = self.items.len();
            self.audio_header.gallery_simple_projection = simple_projection;
            self.audio_header.gallery_root = Some(root.clone());
            crate::diagnostics::ui_checkpoint(root, "ui.audio_header.gallery_projection_ready");
        } else if visible.is_none() {
            self.audio_header.gallery_root = None;
            self.audio_header.gallery_visible_indices = None;
            self.audio_header.gallery_visible_len = None;
            self.audio_header.gallery_items_len = 0;
            self.audio_header.gallery_photo_paths = None;
            self.audio_header.gallery_comment_audio.clear();
        }
        let year_group =
            photosuite_application::diary::header_audio_group(&self.items, self.group.as_deref());
        let group = year_group.as_str();
        let audio_items = if self.services.audio_library.is_some() {
            &self.audio_library.snapshot().media
        } else {
            &self.items
        };
        let changed = self.audio_header.draft.ensure_filtered(
            audio_items,
            root,
            group,
            visible.map(|_| &self.audio_header.gallery_comment_audio),
        );
        if changed || self.audio_header.followed_scope.as_deref() != Some(group) {
            let _operation =
                crate::diagnostics::operation(root, "audio_header.playback_projection");
            crate::diagnostics::ui_checkpoint(root, "ui.audio_header.playback_projection");
            self.audio_header.followed_scope = Some(group.to_owned());
            let playback_items = if visible.is_some() {
                photosuite_application::diary::gallery_items_for_photos(
                    audio_items,
                    root,
                    &self.gallery_visible_photos(),
                    self.comments.catalog(),
                )
            } else if self.services.audio_library.is_some() {
                self.audio_library.snapshot().with_photos(&self.items)
            } else {
                self.items.clone()
            };
            if let Err(error) = self.diary.follow_view(
                &playback_items,
                root,
                self.audio_preparation.source(),
                group,
                self.services.audio_player.as_ref(),
            ) {
                self.status = error;
            }
        }

        if let Err(error) = self
            .audio_header
            .draft
            .apply_prepared(&self.audio_preparation)
        {
            self.status = error;
        }
        self.audio_header
            .draft
            .set_year_blocks(&self.audio_library.snapshot().years);
        let live = self.services.audio_player.transport();
        let active_timeline = self
            .diary
            .timeline_for_view(group)
            .filter(|timeline| self.audio_header.draft.accepts_active(timeline));
        let matches = live.active && live.category_filter.is_none() && active_timeline.is_some();
        let state = if matches {
            live
        } else {
            AudioTransportSnapshot::default()
        };
        let preparing = self.diary.preparing_for_view(group);
        let timeline = if matches && group != "all" {
            active_timeline
        } else {
            self.audio_header.draft.timeline()
        };
        let empty_progress = self
            .audio_preparation
            .progress(self.audio_header.draft.timeline());
        let progress = if matches {
            self.diary.progress()
        } else {
            &empty_progress
        };
        if !matches {
            self.audio_header.drag = None;
        }
        let can_start = self.audio_header.draft.selected().is_some() && !preparing;
        let actions = controls_sized(
            ui,
            timeline,
            &state,
            progress,
            &mut self.audio_header.drag,
            ControlStyle {
                preparing,
                can_start,
                can_window: state.active || can_start,
                transcript_fallback: visible.is_some() && cfg!(target_os = "macos"),
                size: egui::vec2(theme::TRANSPORT_EDGE, theme::TRANSPORT_EDGE),
            },
        );
        if let Some(command) = actions.control {
            if let Err(error) = self.services.audio_player.control(command) {
                self.status = error;
            }
            if command == AudioControl::Stop {
                self.diary.cancel();
            }
        }
        if actions.start {
            self.start_audio_for_view();
        }
        if actions.window {
            if matches {
                if let Err(error) = self.services.audio_player.control(AudioControl::ShowWindow) {
                    self.status = error;
                }
            } else {
                self.open_audio_for_view();
            }
        }
        if actions.transcripts
            && let Err(error) = self
                .transcripts
                .open_gallery(self.audio_header.draft.timeline(), group)
        {
            self.status = error;
        }
        if state.active || self.diary.is_loading() || self.audio_preparation.is_loading() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
    pub(super) fn invalidate_gallery_audio_filter(&mut self) {
        self.audio_header.gallery_visible_indices = None;
        self.audio_header.gallery_visible_len = None;
    }
    fn gallery_visible_photos(&self) -> Vec<Media> {
        let Some(paths) = &self.audio_header.gallery_photo_paths else {
            return Vec::new();
        };
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.audio_header.resolve_photo_paths");
        }
        let _operation = self
            .root
            .as_deref()
            .map(|root| crate::diagnostics::operation(root, "audio_header.resolve_photo_paths"));
        let by_path: std::collections::HashMap<_, _> = self
            .items
            .iter()
            .filter(|media| media.is_photo())
            .map(|media| (media.path(), media))
            .collect();
        let photos = paths
            .iter()
            .filter_map(|path| by_path.get(path.as_path()).copied())
            .cloned()
            .collect();
        if let Some(root) = self.root.as_deref() {
            crate::diagnostics::ui_checkpoint(root, "ui.audio_header.photo_paths_resolved");
        }
        photos
    }
    pub(super) fn compact_photo_audio(
        &mut self,
        ui: &mut egui::Ui,
        photo: &std::path::Path,
        can_record: bool,
    ) -> bool {
        let audio = self.comments.audio_for_photo(photo);
        if self.viewer_audio.photo.as_deref() != Some(photo) {
            self.viewer_audio.photo = Some(photo.to_owned());
            self.viewer_audio.draft = Default::default();
            self.viewer_audio.drag = None;
            // Preserve the year cache when browsing photos in the same year.
        }
        if let Some(root) = &self.root {
            let _changed = self
                .viewer_audio
                .draft
                .ensure(&audio.items, root, &audio.group);
            if let Err(error) = self
                .viewer_audio
                .draft
                .apply_prepared(&self.audio_preparation)
            {
                self.status = error;
            }
        }
        let live = self.services.audio_player.transport();
        let active = self
            .diary
            .timeline_for_view(&audio.group)
            .filter(|t| self.viewer_audio.draft.accepts_active(t));
        let matches = live.active && live.category_filter.is_none() && active.is_some();
        let state = if matches {
            live
        } else {
            AudioTransportSnapshot::default()
        };
        let selected_period =
            photosuite_application::diary::header_audio_group(&self.items, self.group.as_deref());
        let year = if selected_period.is_empty() {
            audio.year.clone()
        } else {
            selected_period
        };
        if let Some(root) = &self.root {
            self.viewer_audio
                .year_draft
                .ensure(&self.items, root, &year);
        }
        let preparing = self.diary.preparing_for_view(&audio.group);
        let timeline = if matches {
            active
        } else {
            self.viewer_audio.draft.timeline()
        };
        let empty = self
            .audio_preparation
            .progress(self.viewer_audio.draft.timeline());
        if !matches {
            self.viewer_audio.drag = None;
        }
        let recording = self.comments.has_unsaved();
        let actions = ui
            .vertical(|ui| {
                controls_sized(
                    ui,
                    timeline,
                    &state,
                    if matches {
                        self.diary.progress()
                    } else {
                        &empty
                    },
                    &mut self.viewer_audio.drag,
                    ControlStyle {
                        preparing: preparing || recording,
                        can_start: self.viewer_audio.draft.selected().is_some() && !preparing,
                        can_window: self.viewer_audio.year_draft.selected().is_some(),
                        transcript_fallback: false,
                        size: egui::vec2(theme::TRANSPORT_EDGE, theme::TRANSPORT_EDGE),
                    },
                )
            })
            .inner;
        let open_recorder = self.inline_recording_row(ui, photo, can_record);
        if let Some(command) = actions.control
            && let Err(error) = self.services.audio_player.control(command)
        {
            self.status = error;
        }
        if actions.start
            && let Some(path) = self.viewer_audio.draft.selected()
            && let Some(selected) = audio.items.iter().find(|m| m.path() == path)
            && let Err(error) = self.diary.request_embedded(
                &audio.items,
                selected,
                self.audio_preparation.source(),
                &audio.group,
            )
        {
            self.status = error;
        }
        if actions.window {
            let year_state = self.services.audio_player.transport();
            let year_is_live = year_state.active
                && self
                    .diary
                    .timeline_for_view(&year)
                    .is_some_and(|timeline| self.viewer_audio.year_draft.accepts_active(timeline));
            if year_is_live {
                if let Err(error) = self.services.audio_player.control(AudioControl::ShowWindow) {
                    self.status = error;
                }
            } else {
                let selected = self
                    .viewer_audio
                    .draft
                    .selected()
                    .and_then(|path| audio.items.iter().find(|m| m.path() == path))
                    .or_else(|| {
                        self.viewer_audio
                            .year_draft
                            .selected()
                            .and_then(|path| self.items.iter().find(|m| m.path() == path))
                    });
                if let Some(selected) = selected
                    && let Err(error) = self.diary.request_window(
                        &self.items,
                        selected,
                        self.audio_preparation.source(),
                        &year,
                    )
                {
                    self.status = error;
                }
            }
        }
        if state.active || self.diary.is_loading() || self.audio_preparation.is_loading() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        open_recorder
    }
    pub(super) fn start_audio_for_view(&mut self) {
        let Some(root) = &self.root else {
            return;
        };
        let all_audio_items = if self.services.audio_library.is_some() {
            &self.audio_library.snapshot().media
        } else {
            &self.items
        };
        let filtered_items = self.gallery_playback_items(all_audio_items, root);
        let audio_items = &filtered_items;
        let year_group =
            photosuite_application::diary::header_audio_group(&self.items, self.group.as_deref());
        let group = year_group.as_str();
        self.audio_header.draft.ensure(audio_items, root, group);
        let state = self.services.audio_player.transport();
        let same_year = state.active
            && self
                .diary
                .timeline_for_view(group)
                .is_some_and(|timeline| self.audio_header.draft.accepts_active(timeline));
        if same_year && state.category_filter.is_some() {
            if let Err(error) = self.services.audio_player.control(AudioControl::PlayAll) {
                self.status = error;
            }
            return;
        }
        if let Some(path) = self.audio_header.draft.selected()
            && let Some(selected) = audio_items.iter().find(|media| media.path() == path)
            && let Err(error) = self.diary.request_embedded(
                audio_items,
                selected,
                self.audio_preparation.source(),
                group,
            )
        {
            self.status = error;
        }
    }
    fn open_audio_for_view(&mut self) {
        let Some(root) = &self.root else {
            return;
        };
        let all_audio_items = if self.services.audio_library.is_some() {
            &self.audio_library.snapshot().media
        } else {
            &self.items
        };
        let filtered_items = self.gallery_playback_items(all_audio_items, root);
        let result = photosuite_application::diary::overview::open(
            photosuite_application::diary::overview::Overview {
                root,
                items: &filtered_items,
                group: self.group.as_deref(),
                cached_audio: None,
            },
            &mut self.audio_header.draft,
            &mut self.diary,
            self.audio_preparation.source(),
            self.services.audio_player.as_ref(),
        );
        if let Err(error) = result {
            self.status = error;
        }
    }
    fn gallery_playback_items(&self, audio_items: &[Media], root: &std::path::Path) -> Vec<Media> {
        let Some(_) = &self.audio_header.gallery_photo_paths else {
            return if self.services.audio_library.is_some() {
                self.audio_library.snapshot().with_photos(&self.items)
            } else {
                self.items.clone()
            };
        };
        let _operation = crate::diagnostics::operation(root, "audio_header.build_playback_items");
        let visible_photos = self.gallery_visible_photos();
        photosuite_application::diary::gallery_items_for_photos(
            audio_items,
            root,
            &visible_photos,
            self.comments.catalog(),
        )
    }
    pub(super) fn page_heading(&mut self, ui: &mut egui::Ui, title: &str) {
        self.page_heading_for_gallery(ui, title, None);
    }
    pub(super) fn page_heading_for_gallery(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        visible: Option<&[usize]>,
    ) {
        let width = ui.available_width();
        ui.horizontal(|ui| {
            ui.set_height(theme::TRANSPORT_EDGE);
            let label_width = (width * 0.32).clamp(44., 180.);
            ui.add_sized(
                [label_width, theme::TRANSPORT_EDGE],
                egui::Label::new(egui::RichText::new(title).size(18.).strong()).truncate(),
            )
            .on_hover_text(title);
            ui.allocate_ui_with_layout(
                egui::vec2(
                    (ui.available_width() - theme::TRANSPORT_EDGE - ui.spacing().item_spacing.x)
                        .max(1.),
                    theme::TRANSPORT_EDGE,
                ),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| self.compact_audio(ui, visible),
            );
            self.transcription_button(ui);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_gallery_audio_projection_extends_incrementally_as_media_arrive() {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut suite = super::super::layout_tests::test_suite();
        suite.root = Some("/Fotos".into());
        suite.videos_only = false;
        suite.items =
            vec![Media::from_path("/Fotos/2025/01/one.jpg".into(), "2025/01".into()).unwrap()];
        let draw = |suite: &mut crate::presentation::Suite| {
            let visible = suite.unfiltered_visible();
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400., 100.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        suite.compact_audio(ui, Some(&visible));
                    });
                },
            );
        };

        draw(&mut suite);
        suite
            .items
            .push(Media::from_path("/Fotos/2025/01/two.jpg".into(), "2025/01".into()).unwrap());
        assert_eq!(suite.unfiltered_visible().as_ref(), &[0, 1]);
        draw(&mut suite);
        draw(&mut suite);

        assert_eq!(
            suite.audio_header.gallery_visible_indices.as_deref(),
            Some(&[0, 1][..])
        );
        assert_eq!(
            suite.audio_header.gallery_photo_paths.as_deref(),
            Some(
                &[
                    std::path::PathBuf::from("/Fotos/2025/01/one.jpg"),
                    std::path::PathBuf::from("/Fotos/2025/01/two.jpg"),
                ][..]
            )
        );
    }

    #[test]
    fn gallery_photo_projection_resolves_cached_paths_in_their_existing_order() {
        let mut suite = super::super::layout_tests::test_suite();
        let first = Media::from_path("/Fotos/2024/first.jpg".into(), "2024".into()).unwrap();
        let video = Media::from_path("/Fotos/2024/clip.mov".into(), "2024".into()).unwrap();
        let second = Media::from_path("/Fotos/2024/second.jpg".into(), "2024".into()).unwrap();
        suite.audio_header.gallery_photo_paths = Some(vec![
            second.path().to_owned(),
            "/Fotos/removed.jpg".into(),
            first.path().to_owned(),
        ]);
        suite.items = vec![first.clone(), video, second.clone()];

        let paths: Vec<_> = suite
            .gallery_visible_photos()
            .iter()
            .map(|media| media.path().to_owned())
            .collect();
        assert_eq!(
            paths,
            vec![second.path().to_owned(), first.path().to_owned()]
        );
    }

    #[test]
    fn header_stays_one_compact_row_in_narrow_and_wide_layouts() {
        use crate::domain::diary_timeline::DiaryClip;
        let timeline = DiaryTimeline::new(
            "2023".into(),
            vec![DiaryClip::from_filename("aud_20230101_120000.wav".into())],
        )
        .unwrap();
        for width in [190., 360., 800.] {
            for active in [false, true] {
                let ctx = egui::Context::default();
                theme::install(&ctx);
                let _ = ctx.run(egui::RawInput::default(), |ctx| {
                    ctx.fonts_mut(|fonts| {
                        let font = egui::FontId::proportional(14.);
                        for symbol in ['▶', '⏸'] {
                            assert!(
                                fonts.has_glyph(&font, symbol),
                                "missing transport glyph {symbol}"
                            );
                        }
                    });
                });
                let state = AudioTransportSnapshot {
                    active,
                    playing: active,
                    fraction: 0.5,
                    ..Default::default()
                };
                for _ in 0..2 {
                    let output = ctx.run(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, 100.),
                            )),
                            ..Default::default()
                        },
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                let before = ui.cursor().top();
                                controls(
                                    ui,
                                    Some(&timeline),
                                    &state,
                                    &VerificationProgress::default(),
                                    false,
                                    true,
                                    &mut None,
                                );
                                assert!(
                                    ui.cursor().top() - before <= 38.,
                                    "header grew vertically at {width}"
                                );
                            });
                        },
                    );
                    let buttons = output
                        .shapes
                        .iter()
                        .filter_map(|s| match &s.shape {
                            egui::Shape::Rect(r)
                                if r.rect.size()
                                    == egui::vec2(theme::TRANSPORT_EDGE, theme::TRANSPORT_EDGE) =>
                            {
                                Some(r.rect)
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    assert!(
                        buttons.len() >= 2,
                        "both transport buttons must use the shared size"
                    );
                    assert!((buttons[0].center().y - buttons[1].center().y).abs() < 0.5);
                    assert!(output.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Rect(r) if r.rect.width()>theme::TRANSPORT_EDGE && (r.rect.height()-buttons[0].height()).abs()<0.1 && (r.rect.center().y-buttons[0].center().y).abs()<0.5)),"track and buttons must align in height and center");
                    for shape in output.shapes {
                        if let egui::Shape::Text(text) = shape.shape {
                            if text.galley.job.text.is_empty() {
                                continue;
                            }
                            theme::assert_text_glyphs(&ctx, &text);
                            assert!(
                                text.visual_bounding_rect().right() <= width + 1.,
                                "text overflow at {width}"
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn right_hand_window_symbol_opens_only_when_the_current_scope_has_audio() {
        use crate::domain::diary_timeline::DiaryClip;
        let timeline = DiaryTimeline::new(
            "2008".into(),
            vec![DiaryClip::from_filename("aud_20080901_120000.wav".into())],
        )
        .unwrap();
        for available in [true, false] {
            let ctx = egui::Context::default();
            theme::install(&ctx);
            let input = |events| egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400., 100.),
                )),
                events,
                ..Default::default()
            };
            let output = ctx.run(input(vec![]), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    controls(
                        ui,
                        Some(&timeline),
                        &AudioTransportSnapshot::default(),
                        &VerificationProgress::default(),
                        false,
                        available,
                        &mut None,
                    );
                });
            });
            let expected = theme::transport_symbol(available, false);
            assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.rect.size() == egui::vec2(13., 11.) && rect.stroke.color == expected)));
            let icon = output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.rect.size() == egui::vec2(13., 11.) => {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .unwrap();
            assert!(
                icon.center().x
                    > if available || !cfg!(target_os = "macos") {
                        350.
                    } else {
                        310.
                    }
            );
            let point = icon.center();
            let mut opened = false;
            let _ = ctx.run(
                input(vec![
                    egui::Event::PointerMoved(point),
                    egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos: point,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]),
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        opened = controls(
                            ui,
                            Some(&timeline),
                            &AudioTransportSnapshot::default(),
                            &VerificationProgress::default(),
                            false,
                            available,
                            &mut None,
                        )
                        .window;
                    });
                },
            );
            assert_eq!(opened, available);
            if cfg!(target_os = "macos") {
                let document = output.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.rect.size() == egui::vec2(12., 16.) => {
                        Some(rect.rect)
                    }
                    _ => None,
                });
                assert_eq!(document.is_some(), !available);
                if let Some(document) = document {
                    let point = document.center();
                    let mut opened_transcripts = false;
                    let _ = ctx.run(
                        input(vec![
                            egui::Event::PointerMoved(point),
                            egui::Event::PointerButton {
                                pos: point,
                                button: egui::PointerButton::Primary,
                                pressed: true,
                                modifiers: egui::Modifiers::NONE,
                            },
                            egui::Event::PointerButton {
                                pos: point,
                                button: egui::PointerButton::Primary,
                                pressed: false,
                                modifiers: egui::Modifiers::NONE,
                            },
                        ]),
                        |ctx| {
                            egui::CentralPanel::default().show(ctx, |ui| {
                                opened_transcripts = controls(
                                    ui,
                                    Some(&timeline),
                                    &AudioTransportSnapshot::default(),
                                    &VerificationProgress::default(),
                                    false,
                                    available,
                                    &mut None,
                                )
                                .transcripts;
                            });
                        },
                    );
                    assert!(opened_transcripts);
                }
            }
        }
    }
}
