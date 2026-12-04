use super::*;
use std::sync::Arc;
struct UnusedAdapters;
impl photosuite_application::media_dates::MediaDateSource for UnusedAdapters {
    fn captured_at(&self, _: &Media) -> Result<crate::domain::CaptureTime, String> {
        Err("Keine Testmetadaten".into())
    }
}
impl photosuite_application::diary::AudioSource for UnusedAdapters {
    fn probe(
        &self,
        _: &std::path::Path,
    ) -> Result<photosuite_application::diary::AudioProbe, String> {
        Err("Keine echten Audiodaten im Layouttest".into())
    }
    fn capture_time(&self, path: &std::path::Path) -> Result<crate::domain::CaptureTime, String> {
        crate::domain::audio_date::select_audio_date(
            &Default::default(),
            path.file_stem().and_then(|s| s.to_str()),
            None,
        )
    }
}
impl photosuite_application::diary::AudioPlayer for UnusedAdapters {
    fn revise(
        &self,
        _: &crate::domain::diary_timeline::DiaryTimeline,
        _: &photosuite_application::diary::VerificationProgress,
    ) -> Result<(), String> {
        unreachable!()
    }

    fn open(
        &self,
        _: &crate::domain::diary_timeline::DiaryTimeline,
        _: &std::path::Path,
        _: &[Media],
    ) -> Result<(), String> {
        unreachable!()
    }
}
impl crate::ports::MediaRepository for UnusedAdapters {
    fn scan(&self, _: &std::path::Path) -> (Vec<Media>, usize) {
        panic!("layout must not scan")
    }
}
impl crate::ports::ImageDecoder for UnusedAdapters {
    fn decode(&self, _: &std::path::Path, _: u8) -> Result<crate::ports::DecodedImage, String> {
        panic!("layout must not decode")
    }
}
impl crate::ports::MediaOpener for UnusedAdapters {
    fn reveal(&self, _: &std::path::Path) -> Result<(), String> {
        panic!("test must not reveal files")
    }
    fn open(&self, _: &std::path::Path) -> Result<(), String> {
        panic!("layout must not open")
    }
}
impl crate::ports::OrientationWriter for UnusedAdapters {
    fn write_rotation(&self, _: &std::path::Path, _: u8) -> Result<(), String> {
        panic!("layout must not write")
    }
}
impl crate::import::ImportAdapter for UnusedAdapters {
    fn validate(&self, _: &std::path::Path, _: &std::path::Path) -> Result<(), String> {
        unreachable!()
    }
    fn discover(&self, _: &std::path::Path) -> Result<Vec<Media>, String> {
        unreachable!()
    }
    fn capture_time(&self, _: &Media) -> Result<crate::domain::CaptureTime, String> {
        unreachable!()
    }
    fn exists(&self, _: &std::path::Path) -> Result<bool, String> {
        unreachable!()
    }
    fn identical(&self, _: &std::path::Path, _: &std::path::Path) -> Result<bool, String> {
        unreachable!()
    }
    fn copy_verified(
        &self,
        _: &std::path::Path,
        _: &std::path::Path,
        _: &std::sync::atomic::AtomicBool,
        _: &dyn Fn(crate::import::CopyProgress),
    ) -> Result<(), String> {
        unreachable!()
    }
}
impl photosuite_application::preferences::PreferencesStore for UnusedAdapters {
    fn load(&self) -> Result<photosuite_application::preferences::Preferences, String> {
        Ok(Default::default())
    }
    fn save(&self, _: &photosuite_application::preferences::Preferences) -> Result<(), String> {
        panic!("layout must not save")
    }
}
impl crate::ports::VideoPreviewSource for UnusedAdapters {
    fn duration(&self, _: &std::path::Path) -> Result<f64, String> {
        unreachable!()
    }
    fn frame_at(&self, _: &std::path::Path, _: f64) -> Result<crate::ports::VideoFrame, String> {
        unreachable!()
    }
}
impl crate::ports::VideoPlayer for UnusedAdapters {
    fn play(&self, _: &std::path::Path) -> Result<(), String> {
        unreachable!()
    }
}
impl photosuite_application::duplicates::DuplicateImages for UnusedAdapters {
    fn compare(
        &self,
        _: &std::path::Path,
        _: &std::path::Path,
    ) -> Result<photosuite_application::duplicates::Comparison, String> {
        unreachable!()
    }
    fn trash_identical(
        &self,
        _: &std::path::Path,
        _: &std::path::Path,
        _: &std::path::Path,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<(), String> {
        unreachable!()
    }
}
impl photosuite_application::import_cleanup::CleanupPort for UnusedAdapters {
    fn check(
        &self,
        _: &std::path::Path,
        _: &std::path::Path,
        _: &std::path::Path,
        _: &std::path::Path,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<photosuite_application::import_cleanup::Proof, String> {
        panic!("layout must not verify files")
    }
    fn trash_checked(
        &self,
        _: &photosuite_application::import_cleanup::Proof,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<(), String> {
        panic!("layout must not trash files")
    }
}
impl photosuite_application::organization::CatalogRepository for UnusedAdapters {
    fn load(
        &self,
        _: &std::path::Path,
    ) -> Result<photosuite_application::organization::StoredCatalog, String> {
        Ok(photosuite_application::organization::StoredCatalog {
            catalog: Default::default(),
            revision: None,
        })
    }
    fn save(
        &self,
        _: &std::path::Path,
        _: &crate::domain::tags::TagCatalog,
        _: Option<&[u8]>,
    ) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}
pub(super) fn test_suite() -> Suite {
    let adapters = Arc::new(UnusedAdapters);
    Suite {
        processing_repeats: Default::default(),
        maintenance_rotation: Default::default(),
        transcription_queue: photosuite_application::transcription::queue::QueueSession::new(
            adapters.clone(),
            adapters.clone(),
            adapters.clone(),
        ),
        transcription_seen: None,
        transcription_complete: false,
        transcription: photosuite_application::transcription::ModelSession::new(adapters.clone()),
        geodata: photosuite_application::geodata::Session::new(adapters.clone()),
        photo_location: photosuite_application::photo_location::Session::new(
            adapters.clone(),
            adapters.clone(),
            adapters.clone(),
        ),
        location_open: false,
        place_filter: photosuite_application::place_filter::Session::new(
            adapters.clone(),
            Arc::default(),
        ),
        place_scope: None,
        place_refresh: None,
        place_dataset: None,
        place_options: None,
        geo_sweep: photosuite_application::geo_sweep::Session::new(
            adapters.clone(),
            Arc::default(),
        ),
        geo_markers: photosuite_application::media_geo::Catalog::new(
            adapters.clone(),
            Arc::default(),
        ),
        index_maintenance: photosuite_application::library_index::Session::new(adapters.clone()),
        settings_view: Default::default(),
        gallery: Default::default(),
        comments: photosuite_application::comments::CommentSession::new(
            adapters.clone(),
            adapters.clone(),
            adapters.clone(),
        ),
        comment_view: Default::default(),
        record_photo: None,
        known_media: Default::default(),
        date_corrections: photosuite_application::date_correction::Session::new(None),
        date_editor: None,
        date_projection_revision: 0,
        media_dates: photosuite_application::media_dates::MediaDates::new(
            adapters.clone(),
            Default::default(),
        ),
        media_counts: Default::default(),
        native_menu: None,
        focus_search: false,
        search_open: false,
        help_open: false,
        audio_library: photosuite_application::audio_library::Session::new(None),
        audio_library_revision: 0,
        audio_header: Default::default(),
        transcripts: Default::default(),
        audio_preparation: photosuite_application::diary_preparation::AudioPreparation::new(
            adapters.clone(),
            Default::default(),
        ),
        viewer_audio: Default::default(),
        organization: photosuite_application::organization::OrganizationSession::new(
            adapters.clone(),
        ),
        tag_view: Default::default(),
        diary: Default::default(),
        diary_catalog: Default::default(),
        remember_after_scan: false,
        viewer_fullscreen: false,
        storyboard: Default::default(),
        preferences: Default::default(),
        persistence: None,
        library_settings: Default::default(),
        startup: None,
        preferences_error: String::new(),
        options_open: false,
        services: crate::application::Services {
            maintenance_state: None,
            date_corrections: None,
            audio_library: None,
            transcription_engine: adapters.clone(),
            transcription_queue: adapters.clone(),
            transcription_power: adapters.clone(),
            transcription: adapters.clone(),
            geodata: adapters.clone(),
            location_index: adapters.clone(),
            media_geo: adapters.clone(),
            places: adapters.clone(),
            index_rebuilder: adapters.clone(),
            duration_cache: None,
            media_trash: adapters.clone(),
            comments: adapters.clone(),
            comment_media: adapters.clone(),
            recorder: adapters.clone(),
            media_dates: adapters.clone(),
            organization: adapters.clone(),
            work_priority: Default::default(),
            import_cleanup: adapters.clone(),
            audio_source: adapters.clone(),
            audio_player: adapters.clone(),
            duplicates: adapters.clone(),
            video_player: adapters.clone(),
            video_preview: adapters.clone(),
            preferences: adapters.clone(),
            importer: adapters.clone(),
            repository: adapters.clone(),
            decoder: adapters.clone(),
            opener: adapters.clone(),
            orientation_writer: adapters,
        },
        import_panel: Default::default(),
        app_import: Default::default(),
        duplicate_dialog: Default::default(),
        bindings: Default::default(),
        write_exif: true,
        editor: Default::default(),
        root: None,
        items: vec![],
        all_media_indices: Arc::new(Vec::new()),
        media_indexed_item_count: 0,
        query: String::new(),
        group: None,
        size: 2,
        selected: None,
        highlighted_photo: None,
        scroll_to_photo: None,
        collection: Default::default(),
        status: String::new(),
        videos_only: true,
        square_previews: true,
        show_library: true,
        diagnostics_activity_changed_at: std::time::Instant::now(),
        diagnostics_activity_wait_reported: false,
        startup_processing_recovery: Default::default(),
        diagnostics_processing_state: String::new(),
    }
}
#[test]
fn audio_photo_event_reveals_year_without_viewer_or_focus_change() {
    struct PhotoClick(std::sync::Mutex<Option<PathBuf>>);
    impl photosuite_application::diary::AudioPlayer for PhotoClick {
        fn revise(
            &self,
            _: &crate::domain::diary_timeline::DiaryTimeline,
            _: &photosuite_application::diary::VerificationProgress,
        ) -> Result<(), String> {
            panic!("click must not revise audio")
        }

        fn open(
            &self,
            _: &crate::domain::diary_timeline::DiaryTimeline,
            _: &std::path::Path,
            _: &[Media],
        ) -> Result<(), String> {
            panic!("click must not restart audio")
        }
        fn poll(&self) -> photosuite_application::diary::AudioPlayerUpdate {
            photosuite_application::diary::AudioPlayerUpdate {
                is_open: true,
                photo_to_reveal: self.0.lock().unwrap().take(),
                photo_to_record: None,
            }
        }
    }
    let ctx = egui::Context::default();
    let mut suite = test_suite();
    suite.items = [
        (
            "/Photos/2023/audio/diary/aud_20231227_225132.wav",
            "2023/audio/diary",
        ),
        ("/Photos/2023/12/first.jpg", "2023/12"),
        ("/Photos/2023/12/second.jpg", "2023/12"),
    ]
    .into_iter()
    .map(|(path, group)| Media::from_path(path.into(), group.into()).unwrap())
    .collect();
    suite.group = Some("2023/audio/diary".into());
    suite.query = "aud_".into();
    suite.services.audio_player = Arc::new(PhotoClick(std::sync::Mutex::new(Some(
        suite.items[1].path().into(),
    ))));
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        suite.poll_audio_player(ctx)
    });
    assert!(
        !output
            .viewport_output
            .values()
            .flat_map(|v| &v.commands)
            .any(|command| matches!(command, egui::ViewportCommand::Focus))
    );
    assert!(suite.selected.is_none());
    assert_eq!(suite.group.as_deref(), Some("2023"));
    assert!(suite.query.is_empty());
    assert!(!suite.videos_only);
    assert_eq!(suite.visible(), vec![1, 2]);
    assert_eq!(
        suite.highlighted_photo.as_deref(),
        Some(suite.items[1].path())
    );
    assert_eq!(
        suite.scroll_to_photo.as_deref(),
        Some(suite.items[1].path())
    );
    suite.scroll_to_photo = None;
    suite.poll_audio_player(&ctx);
    assert!(
        suite.scroll_to_photo.is_none(),
        "click must be consumed once"
    );
    suite.services.audio_player = Arc::new(PhotoClick(std::sync::Mutex::new(Some(
        "/Other/library.jpg".into(),
    ))));
    suite.poll_audio_player(&ctx);
    assert!(suite.selected.is_none());
    assert!(suite.status.contains("nicht mehr"));
}
#[test]
fn opening_library_persists_before_scan_finishes() {
    use photosuite_application::preferences::{Persistence, PreferencesStore};
    struct WaitingRepository(std::sync::Mutex<mpsc::Receiver<()>>);
    impl crate::ports::MediaRepository for WaitingRepository {
        fn scan(&self, _: &std::path::Path) -> (Vec<Media>, usize) {
            self.0.lock().unwrap().recv().unwrap();
            (vec![], 1)
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(crate::library_preferences_fs::LibraryPreferences::new(
        dir.path().join("prefs.plist"),
    ));
    let (release, wait) = mpsc::channel();
    let mut suite = test_suite();
    suite.services.repository = Arc::new(WaitingRepository(std::sync::Mutex::new(wait)));
    suite.persistence = Some(Persistence::new(store.clone(), suite.snapshot()));
    let library = dir.path().join("Meine Fotos");
    suite.load(library.clone());
    drop(suite.persistence.take());
    let restored = store.load().unwrap();
    assert_eq!(restored.last_library, Some(library.clone()));
    assert_eq!(restored.startup_library([]), Some(library));
    assert!(suite.collection.is_loading());
    assert!(suite.collection.poll().is_none());
    release.send(()).unwrap();
}
#[test]
fn gallery_theme_fits_small_and_large_windows() {
    for width in [360., 600., 1280.] {
        for populated in [false, true] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut suite = test_suite();
            if populated {
                suite.root = Some("/Fotos/Demosammlung".into());
                suite.items = (0..18)
                    .map(|i| {
                        Media::from_path(
                            format!("/Fotos/Demosammlung/2026/09/img_202609{i:02}_153000.jpg")
                                .into(),
                            "2026/09".into(),
                        )
                        .unwrap()
                    })
                    .collect();
            }
            for _ in 0..3 {
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 850.),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        suite.window_title(ctx);
                        suite.status_bar(ctx);
                        suite.library_sidebar(ctx);
                        suite.photo_wall(ctx, &(0..suite.items.len()).collect::<Vec<_>>());
                    },
                );
                for shape in output.shapes {
                    if let egui::Shape::Text(text) = shape.shape {
                        crate::theme::assert_text_glyphs(&ctx, &text);
                        if text.galley.job.text.is_empty() {
                            continue;
                        }
                        let rect = text.visual_bounding_rect();
                        assert!(
                            rect.left() >= -1. && rect.right() <= width + 1.,
                            "Gallery overflow at {width}, populated={populated}: {:?} {rect:?}",
                            text.galley.job.text
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn library_years_start_collapsed_and_expand_on_click() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    ctx.style_mut(|style| style.animation_time = 0.);
    let mut suite = test_suite();
    suite.root = Some("/Fotos/Demo".into());
    suite.items =
        vec![Media::from_path("/Fotos/Demo/2026/09/a.jpg".into(), "2026/09".into()).unwrap()];
    let mut draw = |events| {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800., 600.),
                )),
                events,
                ..Default::default()
            },
            |ctx| suite.library_sidebar(ctx),
        );
        output
            .shapes
            .into_iter()
            .filter_map(|shape| {
                if let egui::Shape::Text(text) = shape.shape {
                    crate::theme::assert_text_glyphs(&ctx, &text);
                    Some((text.galley.job.text.clone(), text.visual_bounding_rect()))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    };
    let initial = draw(vec![]);
    assert!(
        !initial
            .iter()
            .any(|(text, _)| text == "September" || text == "Photos")
    );
    let header = initial
        .iter()
        .find(|(text, _)| text == "2026")
        .unwrap()
        .1
        .center();
    draw(vec![
        egui::Event::PointerMoved(header),
        egui::Event::PointerButton {
            pos: header,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
        egui::Event::PointerButton {
            pos: header,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    let expanded = draw(vec![]);
    assert!(expanded.iter().any(|(text, _)| text == "September"));
    assert!(
        !expanded
            .iter()
            .any(|(text, _)| ["Audio", "Tagebuch", "Kommentare"].contains(&text.as_str()))
    );
    assert!(!expanded.iter().any(|(text, _)| text == "Photos"));
    assert!(!expanded.iter().any(|(text, _)| text == "Ganzes Jahr"));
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
    let month = expanded
        .iter()
        .find(|(text, _)| text == "September")
        .unwrap()
        .1
        .center();
    draw(click(month));
    // Closing the expanded year must select it, even after a month was selected.
    draw(click(header));
    let collapsed = draw(vec![]);
    assert!(!collapsed.iter().any(|(text, _)| text == "September"));
    assert_eq!(suite.group.as_deref(), Some("2026"));
}
#[test]
fn importing_elsewhere_keeps_the_open_photo_library_and_saved_path() {
    let mut suite = test_suite();
    suite.root = Some("/Fotos/Sammlung".into());
    suite.preferences.last_library = suite.root.clone();
    suite.refresh_changed_library("/Andere/Sammlung".into());
    assert_eq!(suite.root, Some("/Fotos/Sammlung".into()));
    assert_eq!(suite.preferences.last_library, suite.root);
    assert!(!suite.collection.is_loading());
}
#[test]
fn diary_file_view_remains_readable_at_supported_widths() {
    for width in [360., 600., 1280.] {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut suite = test_suite();
        suite.root = Some("/Fotos".into());
        suite.group = Some("2026/audio/diary".into());
        suite.items = vec![
            Media::from_path(
                "/Fotos/2026/audio/diary/aud_20260916_035811.wav".into(),
                "2026/audio/diary".into(),
            )
            .unwrap(),
        ];
        suite
            .diary_catalog
            .ensure(&suite.items, "2026", suite.services.audio_source.clone());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while suite.diary_catalog.is_loading() {
            suite.diary_catalog.poll();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 600.),
                )),
                ..Default::default()
            },
            |ctx| {
                suite.window_title(ctx);
                suite.status_bar(ctx);
                suite.library_sidebar(ctx);
                suite.photo_wall(ctx, &[0]);
            },
        );
        let texts: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    Some(t.galley.job.text.as_str())
                } else {
                    None
                }
            })
            .collect();
        assert!(texts.contains(&"16.09.2026"));
        assert!(texts.contains(&"03:58:11"));
        assert!(
            !texts
                .iter()
                .any(|text| text.contains("aud_20260916_035811"))
        );
        for shape in output.shapes {
            if let egui::Shape::Text(text) = shape.shape {
                crate::theme::assert_text_glyphs(&ctx, &text);
                if text.galley.job.text.is_empty() {
                    continue;
                }
                let rect = text.visual_bounding_rect();
                assert!(
                    rect.left() >= -1. && rect.right() <= width + 1.,
                    "Diary overflow at {width}: {:?} {rect:?}",
                    text.galley.job.text
                );
            }
        }
    }
}
#[test]
fn title_and_footer_stay_compact_without_a_header_panel() {
    for width in [360., 600., 1280.] {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut suite = test_suite();
        suite.root =
            Some("/Fotos/Ein sehr langer Bibliothekspfad/Urlaub und Familie/Meine Sammlung".into());
        suite.status = "Sammlung wird gelesen …".repeat(20);
        suite.preferences_error = "Speichern fehlgeschlagen".into();
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 600.),
                )),
                ..Default::default()
            },
            |ctx| {
                let top = ctx.available_rect().top();
                suite.window_title(ctx);
                assert_eq!(
                    ctx.available_rect().top(),
                    top,
                    "window title must not reserve a header"
                );
                suite.status_bar(ctx);
                assert_eq!(
                    ctx.available_rect().top(),
                    top,
                    "footer must not reserve a header"
                );
            },
        );
        let mut text_count = 0;
        for shape in output.shapes {
            if let egui::Shape::Text(text) = shape.shape {
                crate::theme::assert_text_glyphs(&ctx, &text);
                // Empty TextEdit galleys contain no visible glyph bounds.
                if text.galley.job.text.is_empty() {
                    continue;
                }
                text_count += 1;
                let rect = text.visual_bounding_rect();
                assert!(
                    rect.min.x >= -1. && rect.max.x <= width + 1.,
                    "text overflow at width {width}: {rect:?}, {:?}",
                    text.galley.job.text
                );
            }
        }
        assert!(text_count >= 1);
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.iter().any(|command|matches!(command,egui::ViewportCommand::Title(title) if title.contains("Meine Sammlung"))));
    }
}

#[test]
fn audio_photo_jump_renders_far_target_with_highlight_in_virtualized_wall() {
    for width in [360., 900.] {
        for zoom in [0, 2, 4] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut suite = test_suite();
            suite.root = Some("/Photos".into());
            suite.group = Some("2023".into());
            suite.videos_only = false;
            suite.size = zoom;
            suite.items = (0..1000)
                .map(|i| {
                    Media::from_path(
                        format!("/Photos/2023/12/img_{i:04}.jpg").into(),
                        "2023/12".into(),
                    )
                    .unwrap()
                })
                .collect();
            suite.highlighted_photo = Some(suite.items[900].path().into());
            suite.scroll_to_photo = suite.highlighted_photo.clone();
            let visible = suite.visible();
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 600.),
                    )),
                    ..Default::default()
                },
                |ctx| suite.photo_wall(ctx, &visible),
            );
            let highlighted: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect)
                        if rect.stroke.width == 3. && rect.stroke.color == crate::theme::ACCENT =>
                    {
                        Some((rect.rect, shape.clip_rect))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(
                highlighted.len(),
                1,
                "target not rendered at width {width}, zoom {zoom}"
            );
            assert!(
                highlighted[0].1.contains_rect(highlighted[0].0),
                "highlight outside viewport: {highlighted:?}"
            );
            assert!(suite.scroll_to_photo.is_none());
            assert!(suite.selected.is_none());
        }
    }
}

#[test]
fn indexed_years_are_clickable_before_any_media_arrives_even_while_animating() {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct SlowYears;
    impl crate::ports::MediaRepository for SlowYears {
        fn scan(&self, _: &std::path::Path) -> (Vec<Media>, usize) {
            unreachable!()
        }
        fn partitions(&self, _: &std::path::Path) -> Result<Option<Vec<String>>, String> {
            Ok(Some(vec!["2023".into(), "2025".into()]))
        }
        fn scan_partition(
            &self,
            _: &std::path::Path,
            _: &str,
            cancel: &AtomicBool,
        ) -> (Vec<Media>, usize) {
            while !cancel.load(Ordering::Relaxed) {
                std::thread::yield_now();
            }
            (Vec::new(), 0)
        }
    }
    let mut suite = test_suite();
    suite.services.repository = Arc::new(SlowYears);
    suite.load("/Fotos/Slow".into());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while suite.collection.years().is_empty() {
        assert!(suite.collection.poll().is_none());
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert!(suite.items.is_empty());
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let input = |events| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800., 600.),
        )),
        events,
        ..Default::default()
    };
    let output = ctx.run(input(vec![]), |ctx| suite.library_sidebar(ctx));
    let target = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(text) if text.galley.job.text == "2023" => {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("year must be visible without media");
    assert!(suite.group.is_none());
    let _ = ctx.run(
        input(vec![
            egui::Event::PointerMoved(target),
            egui::Event::PointerButton {
                pos: target,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: target,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]),
        |ctx| suite.library_sidebar(ctx),
    );
    assert_eq!(suite.group.as_deref(), Some("2023"));
    assert!(suite.collection.is_loading());
    assert!(suite.items.is_empty());
}

#[test]
fn sidebar_months_are_compact_and_clickable_across_full_column_width() {
    for width in [360., 600., 1280.] {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.style_mut(|style| {
            style.animation_time = 0.;
            style.spacing.scroll = egui::style::ScrollStyle::solid();
        });
        let mut suite = test_suite();
        suite.root = Some("/Fotos/Demo".into());
        suite.items = (1..=12)
            .map(|month| {
                Media::from_path(
                    format!("/Fotos/Demo/2026/{month:02}/a.jpg").into(),
                    format!("2026/{month:02}"),
                )
                .unwrap()
            })
            .collect();
        for year in 1990..2026 {
            suite.items.push(
                Media::from_path(
                    format!("/Fotos/Demo/{year}/01/a.jpg").into(),
                    format!("{year}/01"),
                )
                .unwrap(),
            );
        }
        let mut draw = |events| {
            let mut right = 0.;
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 480.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    suite.library_sidebar(ctx);
                    right = ctx.available_rect().left();
                },
            );
            (output, right)
        };
        let text_rect = |output: &egui::FullOutput, label: &str| {
            output
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == label => {
                        Some(text.visual_bounding_rect())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing {label} at {width}"))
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
        let (initial, _) = draw(vec![]);
        let header = text_rect(&initial, "2026").center();
        draw(click(header));
        let (expanded, right) = draw(vec![]);
        let january = text_rect(&expanded, "Januar");
        let february = text_rect(&expanded, "Februar");
        assert!(
            february.center().y - january.center().y <= 22.,
            "month rows too tall at {width}"
        );
        assert!(expanded.shapes.iter().any(|shape| matches!(&shape.shape,egui::Shape::Rect(rect) if rect.rect.width()<=16. && rect.rect.height()>30. && rect.rect.right()>right-24. && rect.rect.right()<=right)),"scrollbar must sit at the right column edge at {width}");
        let december = text_rect(&expanded, "Dezember");
        draw(click(egui::pos2(right - 28., december.center().y)));
        assert_eq!(
            suite.group.as_deref(),
            Some("2026/12"),
            "full-width month hit target at {width}"
        );
    }
}

#[test]
fn library_switch_restores_yaml_and_keeps_previous_edits_in_previous_library() {
    use photosuite_application::preferences::{Persistence, Preferences, PreferencesStore};
    struct Empty;
    impl crate::ports::MediaRepository for Empty {
        fn scan(&self, _: &std::path::Path) -> (Vec<Media>, usize) {
            (Vec::new(), 0)
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let a = directory.path().join("a");
    let b = directory.path().join("b");
    std::fs::create_dir(&a).unwrap();
    std::fs::create_dir(&b).unwrap();
    let legacy_path = directory.path().join("prefs.plist");
    let store = Arc::new(crate::library_preferences_fs::LibraryPreferences::new(
        legacy_path,
    ));
    store
        .save(&Preferences {
            preview_size: 0,
            show_library: false,
            library_scope: Some(a.clone()),
            ..Default::default()
        })
        .unwrap();
    store
        .save(&Preferences {
            preview_size: 4,
            square_previews: false,
            library_scope: Some(b.clone()),
            ..Default::default()
        })
        .unwrap();
    let mut suite = test_suite();
    suite.services.repository = Arc::new(Empty);
    suite.services.preferences = store.clone();
    suite.persistence = Some(Persistence::new(store.clone(), suite.snapshot()));
    let ctx = egui::Context::default();
    let wait = |suite: &mut Suite| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while suite.library_settings.is_loading() {
            suite.poll_library_settings(&ctx);
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
    };
    suite.load(a.clone());
    wait(&mut suite);
    assert_eq!(suite.size, 0);
    assert!(!suite.show_library);
    suite.size = 1;
    suite.persist_preferences();
    suite.load(b.clone());
    wait(&mut suite);
    assert_eq!(suite.size, 4);
    assert!(!suite.square_previews);
    assert!(suite.show_library);
    drop(suite.persistence.take());
    assert_eq!(store.load_library(&a).unwrap().unwrap().preview_size, 1);
    assert_eq!(store.load_library(&b).unwrap().unwrap().preview_size, 4);
    assert_eq!(store.load().unwrap().last_library, Some(b));
}

#[test]
fn sidebar_lists_all_tags_alphabetically_on_separate_rows() {
    use photosuite_application::organization::Action;
    let mut suite = test_suite();
    suite.root = Some("/Fotos".into());
    suite.organization.open("/Fotos".into()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while suite.organization.loading() {
        suite.organization.poll();
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    suite.items = vec![
        Media::from_path("/Fotos/2023/01/a.jpg".into(), "2023/01".into()).unwrap(),
        Media::from_path("/Fotos/2024/01/a.jpg".into(), "2024/01".into()).unwrap(),
        Media::from_path(
            "/Fotos/2023/audio/diary/a.wav".into(),
            "2023/audio/diary".into(),
        )
        .unwrap(),
    ];
    let file = suite.organization.file(suite.items[0].path()).unwrap();
    suite
        .organization
        .apply(Action::Create {
            name: "Urlaub".into(),
            file: Some(file),
        })
        .unwrap();
    for name in ["A", "B", "C"] {
        suite
            .organization
            .apply(Action::Create {
                name: name.into(),
                file: Some(suite.organization.file(suite.items[0].path()).unwrap()),
            })
            .unwrap();
    }
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    ctx.style_mut(|style| style.animation_time = 0.);
    let input = |events| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800., 600.),
        )),
        events,
        ..Default::default()
    };
    let output = ctx.run(input(vec![]), |ctx| suite.library_sidebar(ctx));
    let texts: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) => {
                Some((text.galley.job.text.as_str(), text.visual_bounding_rect()))
            }
            _ => None,
        })
        .collect();
    for removed in ["Mediathek", "Alle Erinnerungen", "Tags & Alben …", "Alben"] {
        assert!(!texts.iter().any(|(text, _)| *text == removed));
    }
    let bounds = |label| texts.iter().find(|(text, _)| *text == label).unwrap().1;
    assert!(bounds("Alles").bottom() < bounds("2023").top());
    assert!(bounds("Jahre").top() - bounds("Alles").bottom() >= 8.);
    assert!(bounds("2024").top() - bounds("Jahre").bottom() >= 8.);
    assert!(bounds("Tags").top() - bounds("2023").bottom() >= 12.);
    for heading in ["Tags", "Jahre", "Orte"] {
        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text==heading && text.galley.job.sections.iter().all(|section|section.format.font_id.size>=18.))));
        assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.job.text==heading && text.galley.job.sections.iter().all(|section|section.format.color==crate::theme::ACCENT))));
        assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Rect(rect) if rect.fill==crate::theme::RAISED && rect.rect.contains_rect(bounds(heading)) && rect.rect.width()>100. && rect.rect.height()<34.)),"heading needs a compact full-width section strip");
    }
    assert!(
        bounds("a").bottom() < bounds("b").top() && bounds("b").bottom() < bounds("c").top(),
        "alphabetical tags must occupy separate rows"
    );
    let target = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == "urlaub" => {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("tag in sidebar");
    let _ = ctx.run(
        input(vec![
            egui::Event::PointerMoved(target),
            egui::Event::PointerButton {
                pos: target,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos: target,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]),
        |ctx| suite.library_sidebar(ctx),
    );
    assert!(suite.tag_view.filters.contains("urlaub"));
    suite.videos_only = false;
    assert_eq!(suite.visible(), vec![0]);
    suite.tag_view.filters.clear();
    suite.group = Some("2024".into());
    assert_eq!(suite.visible(), vec![1]);
    let point = bounds("Alles").center();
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
        |ctx| suite.library_sidebar(ctx),
    );
    assert!(suite.group.is_none() && suite.tag_view.filters.is_empty());
    assert_eq!(suite.visible(), vec![0, 1]);
}
#[test]
fn tag_dialog_fits_narrow_windows_and_mixed_tags_do_not_send_audio_to_image_viewer() {
    use photosuite_application::organization::Action;
    for width in [360., 600., 1280.] {
        let mut suite = test_suite();
        suite.organization.open("/Fotos".into()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while suite.organization.loading() {
            suite.organization.poll();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        suite
            .organization
            .apply(Action::Create {
                name: "Familienurlaub Sommer".into(),
                file: Some(crate::domain::tags::LibraryFile::new("2023/01/b.jpg".into()).unwrap()),
            })
            .unwrap();
        suite.tag_view.open = true;
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        for _ in 0..3 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 600.),
                    )),
                    ..Default::default()
                },
                |ctx| suite.tag_view.show(ctx, &mut suite.organization),
            );
            for shape in output.shapes {
                if let egui::Shape::Text(text) = shape.shape {
                    crate::theme::assert_text_glyphs(&ctx, &text);
                    if text.galley.job.text.is_empty() {
                        continue;
                    }
                    let rect = text.visual_bounding_rect();
                    assert!(
                        rect.left() >= -1. && rect.right() <= width + 1.,
                        "tag dialog overflows {width}: {} {rect:?}",
                        text.galley.job.text
                    );
                }
            }
        }
        suite.items = vec![
            Media::from_path("/Fotos/2023/01/a.jpg".into(), "2023/01".into()).unwrap(),
            Media::from_path(
                "/Fotos/2023/audio/diary/a.wav".into(),
                "2023/audio/diary".into(),
            )
            .unwrap(),
        ];
        suite.selected = Some(0);
        assert_eq!(suite.viewer_items(&[0, 1]), vec![0]);
    }
}

#[test]
fn tag_checkbox_assigns_and_removes_the_current_file() {
    use photosuite_application::organization::Action;
    let mut suite = test_suite();
    suite.organization.open("/Fotos".into()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while suite.organization.loading() {
        suite.organization.poll();
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    suite
        .organization
        .apply(Action::Create {
            name: "Urlaub".into(),
            file: Some(crate::domain::tags::LibraryFile::new("2023/01/b.jpg".into()).unwrap()),
        })
        .unwrap();
    let file = suite
        .organization
        .file(std::path::Path::new("/Fotos/2023/01/a.jpg"))
        .unwrap();
    suite.tag_view.edit(file);
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    ctx.style_mut(|style| style.animation_time = 0.);
    let input = |events| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800., 600.),
        )),
        events,
        ..Default::default()
    };
    let mut output = ctx.run(input(vec![]), |ctx| {
        suite.tag_view.show(ctx, &mut suite.organization)
    });
    // First frame can be used by egui for automatic window sizing.
    if !output.shapes.iter().any(
        |shape| matches!(&shape.shape,egui::Shape::Text(text) if text.galley.job.text=="urlaub"),
    ) {
        output = ctx.run(input(vec![]), |ctx| {
            suite.tag_view.show(ctx, &mut suite.organization)
        });
    }
    let target = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == "urlaub" => {
                Some(text.visual_bounding_rect().center())
            }
            _ => None,
        })
        .unwrap();
    for assigned in [true, false] {
        let _ = ctx.run(
            input(vec![
                egui::Event::PointerMoved(target),
                egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ]),
            |ctx| suite.tag_view.show(ctx, &mut suite.organization),
        );
        assert_eq!(
            suite
                .organization
                .catalog()
                .unwrap()
                .contains("Urlaub", "2023/01/a.jpg"),
            assigned
        );
    }
}

#[test]
fn delayed_startup_never_overwrites_a_manually_opened_library_or_its_settings() {
    use photosuite_application::preferences::{
        Persistence, Preferences, PreferencesStore, StartupPreferences,
    };
    use std::sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    };
    struct Slow {
        entered: AtomicBool,
        release: AtomicBool,
        saved: Mutex<Vec<Preferences>>,
    }
    impl PreferencesStore for Slow {
        fn load(&self) -> Result<Preferences, String> {
            unreachable!()
        }
        fn load_for_startup(
            &self,
            _: Option<&std::path::Path>,
        ) -> Result<(Preferences, Option<String>), String> {
            self.entered.store(true, Ordering::SeqCst);
            while !self.release.load(Ordering::SeqCst) {
                std::thread::yield_now();
            }
            Ok((
                Preferences {
                    preview_size: 4,
                    last_library: Some("/Old".into()),
                    ..Default::default()
                },
                None,
            ))
        }
        fn load_library(&self, _: &std::path::Path) -> Result<Option<Preferences>, String> {
            Ok(Some(Preferences {
                preview_size: 1,
                ..Default::default()
            }))
        }
        fn save(&self, p: &Preferences) -> Result<(), String> {
            self.saved.lock().unwrap().push(p.clone());
            Ok(())
        }
    }
    struct Empty;
    impl crate::ports::MediaRepository for Empty {
        fn scan(&self, _: &std::path::Path) -> (Vec<Media>, usize) {
            (Vec::new(), 0)
        }
    }
    let store = Arc::new(Slow {
        entered: AtomicBool::new(false),
        release: AtomicBool::new(false),
        saved: Mutex::new(Vec::new()),
    });
    let mut suite = test_suite();
    suite.services.preferences = store.clone();
    suite.services.repository = Arc::new(Empty);
    suite.persistence = Some(Persistence::new(store.clone(), Preferences::default()));
    suite.startup = Some(StartupPreferences::new(store.clone(), Vec::new()));
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    suite.poll_startup(&ctx);
    assert!(!suite.settings_ready());
    suite.load("/Chosen".into());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while suite.library_settings.is_loading() {
        suite.poll_library_settings(&ctx);
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert_eq!(suite.size, 1);
    store.release.store(true, Ordering::SeqCst);
    while suite.startup.is_some() {
        suite.poll_startup(&ctx);
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert_eq!(suite.root.as_deref(), Some(std::path::Path::new("/Chosen")));
    assert_eq!(suite.size, 1);
    drop(suite.persistence.take());
    let saved = store.saved.lock().unwrap();
    assert_eq!(
        saved
            .iter()
            .rfind(|p| p.library_scope.is_none())
            .unwrap()
            .last_library
            .as_deref(),
        Some(std::path::Path::new("/Chosen"))
    );
}

#[derive(Default)]
struct MenuHarness {
    queued: std::sync::Mutex<Vec<crate::desktop_menu::Action>>,
    entries: std::sync::Mutex<Vec<crate::desktop_menu::Entry>>,
}
struct TestMenu(Arc<MenuHarness>);
impl crate::desktop_menu::DesktopMenu for TestMenu {
    fn sync(&mut self, entries: &[crate::desktop_menu::Entry]) -> Result<(), String> {
        *self.0.entries.lock().unwrap() = entries.to_vec();
        Ok(())
    }
    fn drain(&mut self) -> Vec<crate::desktop_menu::Action> {
        std::mem::take(&mut *self.0.queued.lock().unwrap())
    }
}
#[test]
fn native_menu_actions_share_editing_dispatch_and_revalidate_modal_state() {
    use crate::commands::Command;
    use crate::desktop_menu::Action;
    let ctx = egui::Context::default();
    let mut suite = test_suite();
    suite.write_exif = false;
    suite.items = vec![
        Media::from_path(
            "/library/2023/01/img_20230101_120000.jpg".into(),
            "2023/01".into(),
        )
        .unwrap(),
    ];
    suite.selected = Some(0);
    let state = Arc::new(MenuHarness::default());
    suite.native_menu = Some(Box::new(TestMenu(state.clone())));
    *state.queued.lock().unwrap() = vec![Action::Edit(Command::RotateRight)];
    let _ = ctx.run(egui::RawInput::default(), |ctx| suite.poll_menu(ctx));
    assert_eq!(
        suite.editor.rotations().get(suite.items[0].path()),
        Some(&1)
    );
    // A queued Settings activation blocks subsequent edit events from the same batch.
    *state.queued.lock().unwrap() = vec![Action::Settings, Action::Edit(Command::RotateRight)];
    let _ = ctx.run(egui::RawInput::default(), |ctx| suite.poll_menu(ctx));
    assert!(suite.options_open);
    assert_eq!(
        suite.editor.rotations().get(suite.items[0].path()),
        Some(&1)
    );
}
#[test]
fn native_menu_updates_view_checks_and_focuses_search() {
    use crate::desktop_menu::Action;
    let ctx = egui::Context::default();
    let mut suite = test_suite();
    let state = Arc::new(MenuHarness::default());
    suite.native_menu = Some(Box::new(TestMenu(state.clone())));
    let original = suite.square_previews;
    *state.queued.lock().unwrap() =
        vec![Action::ToggleSquare, Action::PreviewSize(4), Action::Find];
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        suite.poll_menu(ctx);
        suite.window_title(ctx);
        suite.search_dialog(ctx);
        suite.poll_menu(ctx);
    });
    assert_eq!(suite.square_previews, !original);
    assert_eq!(suite.size, 4);
    let entries = state.entries.lock().unwrap();
    assert_eq!(
        entries
            .iter()
            .find(|e| e.action == Action::ToggleSquare)
            .unwrap()
            .checked,
        Some(!original)
    );
    assert!(
        !entries
            .iter()
            .find(|e| matches!(e.action, Action::Edit(_)))
            .unwrap()
            .enabled
    );
    assert!(ctx.memory(|m| m.has_focus(egui::Id::new("library_search"))));
}

#[test]
fn native_text_menu_selects_search_text_and_requests_clipboard_without_rotating_photos() {
    use crate::desktop_menu::Action;
    let ctx = egui::Context::default();
    let mut suite = test_suite();
    suite.query = "Sommerurlaub".into();
    suite.focus_search = true;
    suite.search_open = true;
    let state = Arc::new(MenuHarness::default());
    suite.native_menu = Some(Box::new(TestMenu(state.clone())));
    for _ in 0..2 {
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            suite.window_title(ctx);
            suite.search_dialog(ctx);
            suite.poll_menu(ctx);
        });
    }
    *state.queued.lock().unwrap() = vec![Action::SelectAll, Action::Copy];
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        suite.poll_menu(ctx);
        suite.search_dialog(ctx);
    });
    let text = egui::TextEdit::load_state(&ctx, egui::Id::new("library_search")).unwrap();
    let [start, end] = text.cursor.char_range().unwrap().sorted_cursors();
    assert_eq!((start.index, end.index), (0, suite.query.chars().count()));
    assert!(
        output.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .contains(&egui::ViewportCommand::RequestCopy)
    );
    assert!(suite.editor.rotations().is_empty());
}

#[test]
fn closing_search_preserves_filter_and_releases_text_focus() {
    let ctx = egui::Context::default();
    let mut suite = test_suite();
    suite.query = "Urlaub".into();
    suite.search_open = true;
    suite.focus_search = true;
    for _ in 0..2 {
        let _ = ctx.run(egui::RawInput::default(), |ctx| suite.search_dialog(ctx));
    }
    assert!(ctx.memory(|m| m.has_focus(egui::Id::new("library_search"))));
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
        |ctx| suite.search_dialog(ctx),
    );
    assert!(!suite.search_open);
    assert_eq!(suite.query, "Urlaub");
    assert!(!ctx.memory(|m| m.has_focus(egui::Id::new("library_search"))));
}

#[test]
fn photo_captions_show_calendar_date_and_time_instead_of_filenames() {
    for width in [360., 800.] {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut suite = test_suite();
        suite.root = Some("/Fotos".into());
        suite.group = Some("2023/12".into());
        suite.items = vec![
            Media::from_path(
                "/Fotos/2023/12/img_20231227_225132.jpg".into(),
                "2023/12".into(),
            )
            .unwrap(),
        ];
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 500.),
                )),
                ..Default::default()
            },
            |ctx| suite.photo_wall(ctx, &[0]),
        );
        let texts: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"27.12.2023"));
        assert!(texts.contains(&"22:51:32"));
        assert!(
            !texts
                .iter()
                .any(|text| text.contains("img_20231227_225132.jpg"))
        );
        for absent in ["Mehr", "Audio", "Diary 2023"] {
            assert!(!texts.contains(&absent));
        }
    }
}
#[test]
fn photo_page_player_is_beside_the_month_and_footer_keeps_counts_first() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut suite = test_suite();
    suite.status = "Bereit".into();
    suite.videos_only = false;
    suite.root = Some("/Fotos".into());
    suite.group = Some("2023/12".into());
    suite.items = vec![
        Media::from_path(
            "/Fotos/2023/12/img_20231227_225132.jpg".into(),
            "2023/12".into(),
        )
        .unwrap(),
        Media::from_path(
            "/Fotos/2023/audio/aud_20231227_225132.wav".into(),
            "2023/audio".into(),
        )
        .unwrap(),
        Media::from_path(
            "/Fotos/2023/12/img_20231227_230000.mp4".into(),
            "2023/12".into(),
        )
        .unwrap(),
    ];
    for width in [360., 800.] {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 500.),
                )),
                ..Default::default()
            },
            |ctx| {
                suite.status_bar(ctx);
                suite.photo_wall(ctx, &[0, 2]);
            },
        );
        let texts: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => {
                    Some((text.galley.job.text.as_str(), text.visual_bounding_rect()))
                }
                _ => None,
            })
            .collect();
        let rect = |name| {
            texts
                .iter()
                .find(|(text, _)| *text == name)
                .unwrap_or_else(|| panic!("missing {name} at {width}"))
                .1
        };
        let title = rect("Dezember 2023");
        let play = rect("▶");
        assert!((title.center().y - play.center().y).abs() < 5.);
        assert!(play.left() > title.left());
        let counts = rect("Medien 3 · Photos 1 · Audios 1 · Videos 1");
        let status = texts
            .iter()
            .find(|(text, _)| text.ends_with("Schreibmodus: JPEG-EXIF · Bereit"))
            .expect("footer still presents the mode and status")
            .1;

        assert!(counts.left() < status.left());
        assert!((counts.center().y - status.center().y).abs() < 2.);
        assert!(!texts.iter().any(|(text, _)| *text == "Mehr"));
    }
}

impl photosuite_application::comments::CommentRecorder for UnusedAdapters {
    fn devices(&self) -> Result<Vec<photosuite_application::comments::InputDevice>, String> {
        Ok(Vec::new())
    }
    fn start(&self, _: &str) -> Result<(), String> {
        Err("No microphone in tests".into())
    }
    fn command(&self, _: photosuite_application::comments::CaptureCommand) -> Result<(), String> {
        Ok(())
    }
    fn snapshot(&self) -> photosuite_application::comments::CaptureSnapshot {
        Default::default()
    }
}
impl photosuite_application::comments::CommentRepository for UnusedAdapters {
    fn write_photo_record(
        &self,
        _: &std::path::Path,
        comment: &crate::domain::comments::Comment,
    ) -> Result<crate::domain::comments::CommentCatalog, String> {
        let mut record = crate::domain::comments::CommentCatalog::default();
        record.insert(comment.clone())?;
        Ok(record)
    }
    fn read_cache(
        &self,
        _: &std::path::Path,
    ) -> Result<photosuite_application::comments::CommentCache, String> {
        Ok(photosuite_application::comments::CommentCache::Current(
            photosuite_application::comments::StoredComments {
                catalog: Default::default(),
                revision: None,
            },
        ))
    }
    fn save(
        &self,
        _: &std::path::Path,
        _: &crate::domain::comments::CommentCatalog,
        _: Option<&[u8]>,
    ) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}

#[test]
fn photo_recording_dialog_fits_narrow_and_wide_windows_without_microphone_access() {
    for (width, height) in [(360., 400.), (800., 600.)] {
        let mut suite = test_suite();
        suite.root = Some("/library".into());
        suite.items = vec![
            Media::from_path(
                "/library/2008/09/img_20080916_035811.jpg".into(),
                "2008/09".into(),
            )
            .unwrap(),
        ];
        suite.comments.load("/library".into());
        for _ in 0..1000 {
            suite.comments.poll();
            if !suite.comments.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        suite
            .comments
            .open_photo(photosuite_application::comments::PhotoTarget {
                root: "/library".into(),
                file: crate::domain::tags::LibraryFile::new(
                    "2008/09/img_20080916_035811.jpg".into(),
                )
                .unwrap(),
            })
            .unwrap();
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut found = false;
        for _ in 0..3 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, height),
                    )),
                    ..Default::default()
                },
                |ctx| suite.comment_dialog(ctx),
            );
            let mut status_rect = None;
            let mut device_rect = None;
            for shape in output.shapes {
                if let egui::Shape::Circle(circle) = &shape.shape
                    && circle.radius == 6.
                    && circle.fill == crate::theme::RECORD_RED
                {
                    assert!(
                        circle.center.y + 6. <= height && circle.center.y - 6. >= 0.,
                        "record button must stay visible at {width}x{height}"
                    );
                }
                if let egui::Shape::Text(text) = shape.shape {
                    if text.galley.job.text.is_empty() {
                        continue;
                    }
                    if text.galley.job.text.starts_with("Bereit zur Aufnahme") {
                        status_rect = Some(text.visual_bounding_rect());
                    }
                    if text.galley.job.text == "Systemstandard" {
                        device_rect = Some(text.visual_bounding_rect());
                    }
                    assert_ne!(text.galley.job.text, "Schließen");
                    assert!(!text.galley.job.text.starts_with("Gelb bis Rot:"));
                    crate::theme::assert_text_glyphs(&ctx, &text);
                    if text.galley.job.text.starts_with("Bereit zur Aufnahme") {
                        found = true;
                    }
                    let rect = text.visual_bounding_rect();
                    assert!(
                        rect.left() >= -1. && rect.right() <= width + 1.,
                        "recording text outside window: {} {rect:?}",
                        text.galley.job.text
                    );
                }
            }
            if let (Some(status), Some(device)) = (status_rect, device_rect) {
                assert!(status.right() < device.left());
                assert!((status.center().y - device.center().y).abs() < 3.);
            }
        }
        assert!(found);
        assert!(!suite.comments.has_unsaved());
        assert!(!suite.comments.snapshot().playing);
    }
}

impl photosuite_application::comments::CommentMediaStore for UnusedAdapters {
    fn validate(
        &self,
        _: &photosuite_application::comments::PhotoTarget,
        _: &photosuite_application::comments::CapturedTake,
    ) -> Result<(), String> {
        Err("unused".into())
    }

    fn exists(&self, _: &std::path::Path) -> Result<bool, String> {
        Err("unused".into())
    }
    fn copy_verified(&self, _: &std::path::Path, _: &std::path::Path) -> Result<(), String> {
        Err("unused".into())
    }
}

#[test]
fn player_record_intent_opens_the_recording_target_without_starting_capture_or_changing_gallery() {
    struct RecordIntent(std::sync::Mutex<Option<PathBuf>>);
    impl photosuite_application::diary::AudioPlayer for RecordIntent {
        fn open(
            &self,
            _: &crate::domain::diary_timeline::DiaryTimeline,
            _: &std::path::Path,
            _: &[Media],
        ) -> Result<(), String> {
            panic!("record intent must not reopen playback")
        }
        fn revise(
            &self,
            _: &crate::domain::diary_timeline::DiaryTimeline,
            _: &photosuite_application::diary::VerificationProgress,
        ) -> Result<(), String> {
            panic!("record intent must not revise playback")
        }
        fn poll(&self) -> photosuite_application::diary::AudioPlayerUpdate {
            photosuite_application::diary::AudioPlayerUpdate {
                is_open: true,
                photo_to_reveal: None,
                photo_to_record: self.0.lock().unwrap().take(),
            }
        }
    }
    let ctx = egui::Context::default();
    let mut suite = test_suite();
    suite.root = Some("/Photos".into());
    suite.group = Some("2008".into());
    suite.items = vec![
        Media::from_path(
            "/Photos/2008/09/img_20080916_035811.jpg".into(),
            "2008/09".into(),
        )
        .unwrap(),
    ];
    suite.services.audio_player = Arc::new(RecordIntent(std::sync::Mutex::new(Some(
        suite.items[0].path().into(),
    ))));
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        suite.poll_audio_player(ctx)
    });
    assert_eq!(suite.record_photo, Some(0));
    assert_eq!(suite.group.as_deref(), Some("2008"));
    assert!(suite.selected.is_none());
    assert!(!suite.comments.has_unsaved());
    suite.record_photo = None;
    suite.services.audio_player = Arc::new(RecordIntent(std::sync::Mutex::new(Some(
        "/Other/a.jpg".into(),
    ))));
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        suite.poll_audio_player(ctx)
    });
    assert!(suite.record_photo.is_none());
    assert!(!suite.status.is_empty());
}

#[test]
fn changing_page_uses_cached_audio_ratios_without_any_audio_or_date_io() {
    use photosuite_application::diary::{AudioProbe, AudioSource};
    struct Source(std::sync::atomic::AtomicUsize);
    impl AudioSource for Source {
        fn probe(&self, path: &std::path::Path) -> Result<AudioProbe, String> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(AudioProbe {
                duration: if path.to_string_lossy().contains("130000") {
                    3.
                } else {
                    1.
                },
                audio_only: true,
                file_created: None,
            })
        }
        fn capture_time(&self, _: &std::path::Path) -> Result<crate::domain::CaptureTime, String> {
            panic!("page preparation must not load date metadata")
        }
    }
    let source = Arc::new(Source(std::sync::atomic::AtomicUsize::new(0)));
    let mut suite = test_suite();
    suite.root = Some("/library".into());
    suite.group = Some("2026".into());
    suite.audio_preparation = photosuite_application::diary_preparation::AudioPreparation::new(
        source.clone(),
        Default::default(),
    );
    suite.items = [("2026", "120000"), ("2026", "130000"), ("2027", "120000")]
        .into_iter()
        .map(|(year, time)| {
            Media::from_audio_asset(
                format!("/library/{year}/audio/diary/aud_{year}1113_{time}.wav").into(),
                format!("{year}/audio/diary"),
            )
            .unwrap()
        })
        .collect();
    suite.audio_preparation.display_hints(
        &suite
            .items
            .iter()
            .map(|m| {
                (
                    m.path().into(),
                    if m.path().to_string_lossy().contains("130000") {
                        3.
                    } else {
                        1.
                    },
                )
            })
            .collect::<Vec<_>>(),
    );
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    for year in ["2026", "2027"] {
        suite.group = Some(year.into());
        let render = |suite: &mut Suite| {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| suite.page_heading(ui, year));
            });
        };
        render(&mut suite);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while suite.audio_preparation.is_loading() {
            suite.audio_preparation.poll();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        render(&mut suite);
        assert_eq!(source.0.load(std::sync::atomic::Ordering::SeqCst), 0);
        let timeline = suite.audio_header.draft.timeline().unwrap();
        assert_eq!(timeline.year(), year);
        assert!(timeline.clips().iter().all(|c| c.is_verified()));
        if year == "2026" {
            assert_eq!(
                timeline.clips()[1].weight() / timeline.clips()[0].weight(),
                3.
            );
        }
        assert!(suite.diary.timeline().is_none());
    }
}

#[test]
fn unselected_all_has_the_same_framed_background_and_type_size_as_years() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut suite = test_suite();
    suite.root = Some("/Fotos".into());
    suite.group = Some("2026/09".into());
    suite.items = vec![Media::from_path("/Fotos/2026/09/a.jpg".into(), "2026/09".into()).unwrap()];
    let output = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800., 600.),
            )),
            ..Default::default()
        },
        |ctx| suite.library_sidebar(ctx),
    );
    let text = |label: &str| {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.job.text == label => Some(t),
                _ => None,
            })
            .unwrap()
    };
    let all = text("Alles");
    let year = text("2026");
    assert_eq!(
        all.galley.job.sections[0].format.font_id.size,
        year.galley.job.sections[0].format.font_id.size
    );
    for text in [all, year] {
        assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Rect(r) if r.rect.contains_rect(text.visual_bounding_rect()) && r.fill==crate::theme::RAISED)));
    }
}

#[test]
fn sidebar_tags_filter_period_with_and_and_keep_options_visible() {
    use photosuite_application::organization::Action;
    fn input(events: Vec<egui::Event>, width: f32) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 400.),
            )),
            events,
            ..Default::default()
        }
    }
    fn click(pos: egui::Pos2) -> Vec<egui::Event> {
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
    }
    fn draw(
        suite: &mut Suite,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
        width: f32,
    ) -> Vec<(String, egui::Rect)> {
        let output = ctx.run(input(events, width), |ctx| {
            suite.library_sidebar(ctx);
        });
        fn flatten(shape: egui::epaint::Shape) -> Vec<egui::epaint::Shape> {
            match shape {
                egui::epaint::Shape::Vec(shapes) => shapes.into_iter().flat_map(flatten).collect(),
                shape => vec![shape],
            }
        }
        output
            .shapes
            .into_iter()
            .flat_map(|shape| flatten(shape.shape))
            .filter_map(|shape| match shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.job.text.trim().into(), t.visual_bounding_rect()))
                }
                _ => None,
            })
            .collect()
    }
    for width in [360., 600., 800.] {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.style_mut(|s| s.animation_time = 0.);
        let mut suite = test_suite();
        suite.root = Some("/Fotos".into());
        suite.group = Some("2023/12".into());
        suite.videos_only = false;
        suite.organization.open("/Fotos".into()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while suite.organization.loading() {
            suite.organization.poll();
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        suite.items = ["a.jpg", "b.jpg", "c.jpg"]
            .iter()
            .map(|n| {
                Media::from_path(
                    std::path::Path::new("/Fotos/2023/12").join(n),
                    "2023/12".into(),
                )
                .unwrap()
            })
            .collect();
        for (tag, index) in [("scan", 0), ("dia", 1)] {
            suite
                .organization
                .apply(Action::Create {
                    name: tag.into(),
                    file: Some(suite.organization.file(suite.items[index].path()).unwrap()),
                })
                .unwrap();
        }
        let labels = draw(&mut suite, &ctx, vec![], width);
        let rect = |label: &str| labels.iter().find(|(s, _)| s == label).unwrap().1;
        assert!((rect("Tags").center().y - rect("Reset").center().y).abs() < 3.);
        assert!(rect("Reset").left() > rect("Tags").right());
        let resets: Vec<_> = labels
            .iter()
            .filter(|(label, _)| label == "Reset")
            .map(|(_, rect)| rect)
            .collect();
        assert_eq!(resets.len(), 2);
        assert!(
            (resets[0].right() - resets[1].right()).abs() < 1.,
            "Reset buttons must share the sidebar's right edge"
        );
        assert!(
            resets[0].right() > 120.,
            "Reset must use the trailing space"
        );
        assert!(rect("dia").bottom() < rect("scan").top());
        assert!(suite.tag_view.filters.is_empty());
        assert_eq!(suite.visible(), vec![0, 1, 2]);
        draw(&mut suite, &ctx, click(rect("Reset").center()), width);
        assert!(suite.tag_view.filters.is_empty());
        draw(&mut suite, &ctx, click(rect("scan").center()), width);
        assert_eq!(suite.visible(), vec![0]);
        let labels = draw(&mut suite, &ctx, vec![], width);
        assert!(labels.iter().any(|(s, _)| s == "dia"));
        let dia = labels.iter().find(|(s, _)| s == "dia").unwrap().1.center();
        draw(&mut suite, &ctx, click(dia), width);
        assert!(suite.visible().is_empty());
        assert_eq!(suite.group.as_deref(), Some("2023/12"));
        let labels = draw(&mut suite, &ctx, vec![], width);
        let reset = labels
            .iter()
            .find(|(s, _)| s == "Reset")
            .unwrap()
            .1
            .center();
        draw(&mut suite, &ctx, click(reset), width);
        assert_eq!(suite.visible(), vec![0, 1, 2]);
        assert!(suite.tag_view.filters.is_empty());
        suite
            .organization
            .apply(Action::Create {
                name: "z".repeat(100),
                file: Some(suite.organization.file(suite.items[0].path()).unwrap()),
            })
            .unwrap();
        let labels = draw(&mut suite, &ctx, vec![], width);
        assert!(
            labels
                .iter()
                .any(|(name, rect)| name.starts_with("zzz") && rect.height() <= 22.)
        );
        suite
            .organization
            .apply(Action::Create {
                name: "unused".into(),
                file: None,
            })
            .unwrap();
        let labels = draw(&mut suite, &ctx, vec![], width);
        // Empty tag definitions are pruned by the application.
        assert!(!labels.iter().any(|(name, _)| name == "unused"));
        suite.tag_view.filters.insert("scan".into());
        // Text search does not hide the remaining period's tag choices.
        suite.query = "no match".into();
        let labels = draw(&mut suite, &ctx, vec![], width);
        assert!(labels.iter().any(|(name, _)| name == "dia"));
        suite.query.clear();
        suite.group = Some("2024".into());
        let labels = draw(&mut suite, &ctx, vec![], width);
        assert!(suite.tag_view.filters.is_empty());
        assert!(labels.iter().any(|(name, _)| name == "scan"));
        assert!(labels.iter().any(|(name, _)| name == "dia"));
        let scan = labels
            .iter()
            .find(|(name, _)| name == "scan")
            .unwrap()
            .1
            .center();
        draw(&mut suite, &ctx, click(scan), width);
        assert!(suite.tag_view.filters.is_empty());
        suite.group = None;
        let labels = draw(&mut suite, &ctx, vec![], width);
        assert!(labels.iter().any(|(name, _)| name == "scan"));
    }
}
#[test]
fn import_requires_an_open_library_and_has_no_target_picker() {
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    let mut suite = test_suite();
    assert!(
        !suite
            .menu_entries(&ctx)
            .iter()
            .find(|e| e.action == crate::desktop_menu::Action::Import)
            .unwrap()
            .enabled
    );
    suite.import_panel.open(None);
    let mut labels = Vec::new();
    for _ in 0..2 {
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800., 700.),
                )),
                ..Default::default()
            },
            |ctx| {
                suite.import_panel.show(ctx, &suite.services, None, vec![]);
            },
        );
        labels = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
    }
    assert!(
        labels
            .iter()
            .any(|s| s.contains("zuerst eine Bibliothek öffnen"))
    );
    assert!(!labels.iter().any(|s| s.contains("Zielbibliothek")));
}

#[test]
fn import_completion_reloads_existing_tag_catalog_and_memberships() {
    use crate::domain::tags::{LibraryFile, TagCatalog};
    use photosuite_application::organization::{CatalogRepository, StoredCatalog};
    struct Catalog(std::sync::Mutex<TagCatalog>);
    impl CatalogRepository for Catalog {
        fn load(&self, _: &std::path::Path) -> Result<StoredCatalog, String> {
            Ok(StoredCatalog {
                catalog: self.0.lock().unwrap().clone(),
                revision: None,
            })
        }
        fn save(
            &self,
            _: &std::path::Path,
            _: &TagCatalog,
            _: Option<&[u8]>,
        ) -> Result<Vec<u8>, String> {
            Ok(vec![])
        }
    }
    struct EmptyMedia;
    impl crate::ports::MediaRepository for EmptyMedia {
        fn scan(&self, _: &std::path::Path) -> (Vec<Media>, usize) {
            (vec![], 0)
        }
    }
    let repository = Arc::new(Catalog(Default::default()));
    let mut suite = test_suite();
    // Use an actual temporary library so refreshing exercises the normal background scan.
    let root = tempfile::tempdir().unwrap();
    let path = root.path().to_path_buf();
    suite.services.repository = Arc::new(EmptyMedia);
    suite.organization =
        photosuite_application::organization::OrganizationSession::new(repository.clone());
    suite.root = Some(path.clone());
    suite.organization.open(path.clone()).unwrap();
    let wait = |suite: &mut Suite| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while suite.organization.loading() {
            assert!(std::time::Instant::now() < deadline);
            suite.organization.poll();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    wait(&mut suite);
    assert!(suite.organization.catalog().unwrap().tags().is_empty());
    let file = LibraryFile::new("2026/11/img_20261114_120000.jpg".into()).unwrap();
    let mut imported = TagCatalog::default();
    imported.create("scan").unwrap();
    imported.assign("scan", file.clone(), true).unwrap();
    *repository.0.lock().unwrap() = imported;
    suite.refresh_changed_library(path.clone());
    wait(&mut suite);
    let catalog = suite.organization.catalog().unwrap();
    assert!(catalog.tags().contains_key("scan"));
    assert_eq!(catalog.tags_for(&file), vec!["scan"]);
    assert_eq!(suite.root, Some(path));
}

impl photosuite_application::media_trash::MediaTrash for UnusedAdapters {
    fn trash(
        &self,
        _: &std::path::Path,
        _: &crate::domain::tags::LibraryFile,
    ) -> Result<(), String> {
        panic!("UI test must not trash files")
    }
}

#[test]
fn incremental_trash_discards_old_viewer_indices_without_panicking_or_dispatching_actions() {
    struct Empty;
    impl crate::ports::MediaRepository for Empty {
        fn scan(&self, _: &std::path::Path) -> (Vec<Media>, usize) {
            (vec![], 0)
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let mut suite = test_suite();
    suite.services.repository = Arc::new(Empty);
    suite.root = Some(directory.path().into());
    suite.group = Some("2026".into());
    suite.items =
        vec![Media::from_path(directory.path().join("2026/11/a.jpg"), "2026/11".into()).unwrap()];
    suite.selected = Some(0);
    let old_visible = vec![0, 3928];
    let outcome = photosuite_application::media_trash::Outcome {
        root: directory.path().into(),
        requested: 1,
        files: vec![(
            crate::domain::tags::LibraryFile::new("2026/11/a.jpg".into()).unwrap(),
            Ok(()),
        )],
    };
    let ctx = egui::Context::default();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        suite.apply_trash_outcome(&outcome);
        suite.gallery_actions(ctx);
        assert!(suite.items.is_empty());
        assert!(suite.visible().is_empty());
        assert!(suite.viewer_items(&old_visible).is_empty());
        assert_eq!(suite.group.as_deref(), Some("2026"));
        // Also guard a stale selection arriving independently of the visible-list snapshot.
        suite.selected = Some(3928);
        assert!(suite.viewer_items(&old_visible).is_empty());
        suite.media_viewer(ctx, &old_visible, &mut vec![]);
        assert!(suite.selected.is_none());
        suite.selected = Some(3928);
        suite.execute(crate::commands::Command::RotateRight, ctx);
        assert!(suite.selected.is_none());
    });
}

#[test]
fn viewer_projection_ignores_invalid_entries_and_audio_in_an_old_snapshot() {
    let mut suite = test_suite();
    suite.items = vec![
        Media::from_path("2026/11/a.jpg".into(), "2026/11".into()).unwrap(),
        Media::from_path("2026/audio/diary/a.wav".into(), "2026/audio/diary".into()).unwrap(),
    ];
    suite.selected = Some(3928);
    assert_eq!(suite.viewer_items(&[3928, 0, 1]), vec![0]);
}

#[test]
fn duplicates_are_a_separate_library_scoped_file_menu_dialog() {
    use crate::desktop_menu::Action;
    let ctx = egui::Context::default();
    let mut suite = test_suite();
    assert!(
        !suite
            .menu_entries(&ctx)
            .iter()
            .find(|entry| entry.action == Action::FindDuplicates)
            .unwrap()
            .enabled
    );
    suite.root = Some("/Fotos".into());
    assert!(
        suite
            .menu_entries(&ctx)
            .iter()
            .find(|entry| entry.action == Action::FindDuplicates)
            .unwrap()
            .enabled
    );
    let menu = Arc::new(MenuHarness::default());
    suite.native_menu = Some(Box::new(TestMenu(menu.clone())));
    *menu.queued.lock().unwrap() = vec![Action::FindDuplicates];
    let _ = ctx.run(egui::RawInput::default(), |ctx| suite.poll_menu(ctx));
    assert!(suite.duplicate_dialog.visible);
    assert!(!suite.import_panel.visible);
    ctx.style_mut(|style| style.animation_time = 0.);
    for _ in 0..2 {
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            suite.duplicate_dialog.show(ctx, &suite.services);
        });
    }
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        suite.duplicate_dialog.show(ctx, &suite.services);
    });
    assert!(output.shapes.iter().any(|shape|matches!(&shape.shape,egui::Shape::Text(text) if text.galley.job.text=="Duplikatsuche starten")));
    assert!(
        !suite
            .menu_entries(&ctx)
            .iter()
            .find(|entry| entry.action == Action::Import)
            .unwrap()
            .enabled
    );
}

#[test]
fn startup_wait_dialog_is_readable_and_cancellation_preserves_the_saved_library() {
    use photosuite_application::preferences::{
        Preferences, PreferencesStore, StartupLocation, StartupPreferences, StartupRead,
        StartupState,
    };
    use std::sync::atomic::{AtomicBool, Ordering};
    struct Slow(AtomicBool);
    impl PreferencesStore for Slow {
        fn load(&self) -> Result<Preferences, String> {
            unreachable!()
        }
        fn save(&self, _: &Preferences) -> Result<(), String> {
            panic!("cancelled readiness must not save")
        }
        fn startup_attempt(
            &self,
            _: Option<&std::path::Path>,
            progress: &dyn Fn(StartupLocation),
        ) -> Result<StartupRead, String> {
            let preferences = Preferences {
                last_library: Some("/Volumes/External/Photos".into()),
                ..Default::default()
            };
            progress(StartupLocation {
                preferences: preferences.clone(),
                library: preferences.last_library.clone(),
            });
            while !self.0.load(Ordering::SeqCst) {
                std::thread::yield_now();
            }
            Ok(StartupRead {
                library: preferences.last_library.clone(),
                preferences,
                ready: true,
                warning: None,
            })
        }
    }
    let source = Arc::new(Slow(AtomicBool::new(false)));
    let mut suite = test_suite();
    suite.startup = Some(StartupPreferences::new(source.clone(), vec![]));
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    ctx.style_mut(|style| style.animation_time = 0.);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while suite.startup.as_ref().unwrap().target().is_none() {
        suite.poll_startup(&ctx);
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    for width in [360., 800.] {
        let mut labels = Vec::new();
        for _ in 0..3 {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 600.),
                    )),
                    ..Default::default()
                },
                |ctx| suite.startup_dialog(ctx),
            );
            labels = output
                .shapes
                .into_iter()
                .filter_map(|shape| match shape.shape {
                    egui::Shape::Text(text) => Some(text.galley.job.text.clone()),
                    _ => None,
                })
                .collect();
        }
        assert!(labels.iter().any(|label| label == "Abbrechen"));
        assert!(
            labels
                .iter()
                .any(|label| label == "Andere Bibliothek öffnen …")
        );
        assert!(labels.iter().any(|label| label.contains("von 60 Sekunden")));
    }
    suite.startup.as_mut().unwrap().cancel();
    suite.poll_startup(&ctx);
    assert!(suite.root.is_none());
    assert!(suite.settings_ready());
    assert_eq!(
        suite.preferences.last_library,
        Some("/Volumes/External/Photos".into())
    );
    source.0.store(true, Ordering::SeqCst);
    while suite.startup.as_ref().unwrap().busy() {
        suite.poll_startup(&ctx);
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert_eq!(
        suite.startup.as_ref().unwrap().state(),
        StartupState::Cancelled
    );
    assert!(suite.root.is_none());
}

impl photosuite_application::transcription::ModelStore for UnusedAdapters {
    fn locations(&self) -> photosuite_application::transcription::Locations {
        photosuite_application::transcription::Locations {
            models: "/Global/Models".into(),
            preferences: "/Global/Preferences.plist".into(),
        }
    }
    fn inspect(
        &self,
        _: &std::sync::atomic::AtomicBool,
        _: &(dyn Fn(photosuite_application::transcription::Progress) + Sync),
    ) -> Result<photosuite_application::transcription::Prepared, String> {
        Ok(Default::default())
    }
    fn prepare(
        &self,
        _: &photosuite_application::transcription::Settings,
        _: &std::sync::atomic::AtomicBool,
        _: &(dyn Fn(photosuite_application::transcription::Progress) + Sync),
    ) -> Result<photosuite_application::transcription::Prepared, String> {
        Err("No model download in layout tests".into())
    }
}

impl photosuite_application::transcription::queue::Engine for UnusedAdapters {
    fn transcribe(
        &self,
        _: &photosuite_application::transcription::queue::ModelChoice,
        _: &std::path::Path,
        _: &std::sync::atomic::AtomicBool,
        _: &(dyn Fn(photosuite_application::transcription::queue::WorkProgress) + Sync),
    ) -> Result<photosuite_application::transcription::queue::EngineOutput, String> {
        Err("No inference in layout tests".into())
    }
}
impl photosuite_application::transcription::queue::PowerManager for UnusedAdapters {
    fn acquire(
        &self,
    ) -> Result<Arc<dyn photosuite_application::transcription::queue::AwakeLease>, String> {
        Err("No sleep assertion in layout tests".into())
    }
}
impl photosuite_application::transcription::queue::QueueStore for UnusedAdapters {
    fn load(
        &self,
        _: &std::path::Path,
    ) -> Result<photosuite_application::transcription::queue::Journal, String> {
        Ok(Default::default())
    }
    fn save(
        &self,
        _: &std::path::Path,
        _: &photosuite_application::transcription::queue::Journal,
    ) -> Result<Vec<u8>, String> {
        Ok(vec![])
    }
    fn version(
        &self,
        _: &std::path::Path,
        _: &crate::domain::tags::LibraryFile,
    ) -> Result<crate::domain::transcript::SourceVersion, String> {
        crate::domain::transcript::SourceVersion::new(1, "0".into())
    }
    fn existing(
        &self,
        _: &std::path::Path,
        _: &photosuite_application::transcription::queue::Candidate,
    ) -> Result<Option<crate::domain::transcript::Transcript>, String> {
        Ok(None)
    }
    fn write_transcript(
        &self,
        _: &std::path::Path,
        _: &photosuite_application::transcription::queue::Candidate,
        _: &crate::domain::transcript::Transcript,
    ) -> Result<(), String> {
        Err("No transcript writes in layout tests".into())
    }
}

impl photosuite_application::geodata::Store for UnusedAdapters {
    fn locations(&self) -> photosuite_application::geodata::Locations {
        photosuite_application::geodata::Locations {
            archive: "/Global/GeoNames/cities500.zip".into(),
            database: "/Global/GeoNames/places.sqlite".into(),
            preferences: "/Global/Preferences/geodata.plist".into(),
        }
    }
    fn inspect(
        &self,
        _: &std::sync::atomic::AtomicBool,
        _: &(dyn Fn(photosuite_application::geodata::Progress) + Sync),
    ) -> Result<photosuite_application::geodata::Prepared, String> {
        Ok(Default::default())
    }
    fn prepare(
        &self,
        enabled: bool,
        _: &std::sync::atomic::AtomicBool,
        _: &(dyn Fn(photosuite_application::geodata::Progress) + Sync),
    ) -> Result<photosuite_application::geodata::Prepared, String> {
        Ok(photosuite_application::geodata::Prepared {
            enabled,
            ..Default::default()
        })
    }
}

impl photosuite_application::library_index::Rebuilder for UnusedAdapters {
    fn rebuild(
        &self,
        _: &std::path::Path,
        _: &std::sync::atomic::AtomicBool,
        _: &(dyn Fn(usize) + Sync),
    ) -> Result<(), String> {
        Err("unused".into())
    }
}

impl photosuite_application::photo_location::CoordinateSource for UnusedAdapters {
    fn coordinates(
        &self,
        _: &std::path::Path,
        _: &crate::domain::tags::LibraryFile,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<Option<crate::domain::geo::Coordinates>, String> {
        Ok(None)
    }
}
impl photosuite_application::geodata::PlaceIndex for UnusedAdapters {
    fn inspect(
        &self,
        _: &std::path::Path,
        _: Option<&str>,
        _: &std::sync::atomic::AtomicBool,
        _: &(dyn Fn(photosuite_application::geodata::Progress) + Sync),
    ) -> Result<photosuite_application::geodata::DatabaseInfo, String> {
        Err("unused".into())
    }
    fn prepare(
        &self,
        _: &std::path::Path,
        _: &std::path::Path,
        _: &str,
        _: &std::sync::atomic::AtomicBool,
        _: &(dyn Fn(photosuite_application::geodata::Progress) + Sync),
        _: &(dyn Fn() -> Result<(), String> + Sync),
    ) -> Result<photosuite_application::geodata::DatabaseInfo, String> {
        Err("unused".into())
    }
    fn candidates(
        &self,
        _: &std::path::Path,
        _: photosuite_application::geodata::Bounds,
        _: usize,
    ) -> Result<Vec<photosuite_application::geodata::Place>, String> {
        Err("unused".into())
    }
    fn visit_candidates(
        &self,
        _: &std::path::Path,
        _: photosuite_application::geodata::Bounds,
        _: &std::sync::atomic::AtomicBool,
        _: &mut dyn FnMut(photosuite_application::geodata::Place),
    ) -> Result<(), String> {
        Err("unused".into())
    }
}

impl photosuite_application::media_geo::LocationIndex for UnusedAdapters {
    fn locations(
        &self,
        _: &std::path::Path,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<Vec<photosuite_application::media_geo::LocatedPhoto>, String> {
        Ok(Vec::new())
    }
}
impl photosuite_application::media_geo::Repository for UnusedAdapters {
    fn inspect(
        &self,
        _: &std::path::Path,
        _: &crate::domain::tags::LibraryFile,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<photosuite_application::media_geo::Snapshot, String> {
        Ok(photosuite_application::media_geo::Snapshot {
            fingerprint: photosuite_application::media_geo::Fingerprint {
                bytes: 0,
                modified: "0".into(),
            },
            position: photosuite_application::media_geo::Position::Missing,
            resolved: None,
            place_dataset: None,
        })
    }
    fn save_place(
        &self,
        _: &std::path::Path,
        _: &crate::domain::tags::LibraryFile,
        _: &photosuite_application::media_geo::Fingerprint,
        _: &photosuite_application::media_geo::ResolvedPlace,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<(), String> {
        Err("unused".into())
    }
}

#[test]
fn location_sidebar_choices_toggle_filter_and_reset_without_changing_period() {
    use photosuite_application::{
        media_geo::{LocatedPhoto, LocationIndex},
        place_filter::{Selection, Session},
    };
    use std::{path::Path, sync::atomic::AtomicBool};
    struct Places;
    impl LocationIndex for Places {
        fn locations(&self, _: &Path, _: &AtomicBool) -> Result<Vec<LocatedPhoto>, String> {
            Ok(vec![
                LocatedPhoto {
                    photo: crate::domain::tags::LibraryFile::new("2020/01/a.jpg".into()).unwrap(),
                    country: "DE".into(),
                    country_name: "Deutschland".into(),
                    region: Some(photosuite_application::media_geo::AdministrativeRegion {
                        code: "16".into(),
                        name: "Berlin".into(),
                    }),
                    place_id: 1,
                    place_name: "Berlin".into(),
                },
                LocatedPhoto {
                    photo: crate::domain::tags::LibraryFile::new("2020/01/b.jpg".into()).unwrap(),
                    country: "FR".into(),
                    country_name: "Frankreich".into(),
                    region: None,
                    place_id: 2,
                    place_name: "Paris".into(),
                },
            ])
        }
    }
    let mut suite = test_suite();
    let root = std::path::PathBuf::from("/photos");
    suite.root = Some(root.clone());
    suite.videos_only = false;
    suite.items = ["2020/01/a.jpg", "2020/01/b.jpg", "2020/01/c.jpg"]
        .into_iter()
        .map(|p| Media::from_path(root.join(p), "2020/01".into()).unwrap())
        .collect();
    suite.place_filter = Session::new(Arc::new(Places), Arc::default());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        suite.place_filter.poll(Some(&root));
        if !suite.place_filter.pending() {
            break;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    let ctx = egui::Context::default();
    crate::theme::install(&ctx);
    ctx.style_mut(|s| s.animation_time = 0.);
    let frame = |suite: &mut Suite, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800., 700.),
                )),
                events,
                ..Default::default()
            },
            |ctx| suite.library_sidebar(ctx),
        )
    };
    fn rect(output: &egui::FullOutput, label: &str) -> Option<egui::Rect> {
        output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.job.text == label => {
                    Some(t.visual_bounding_rect())
                }
                _ => None,
            })
            .next_back()
    }
    let click = |suite: &mut Suite, pos| {
        let _ = frame(
            suite,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        let _ = frame(
            suite,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
        frame(suite, vec![])
    };
    let output = frame(&mut suite, vec![]);
    assert!(rect(&output, "Orte").unwrap().top() > rect(&output, "Tags").unwrap().bottom());
    assert!(
        rect(&output, "Deutschland").unwrap().top() < rect(&output, "Frankreich").unwrap().top()
    );
    assert!(
        rect(&output, "Berlin").is_none(),
        "countries start collapsed"
    );
    let output = click(&mut suite, rect(&output, "Deutschland").unwrap().center());
    assert!(
        suite
            .place_filter
            .selected
            .contains(&Selection::Country("DE".into())),
        "whole country header selects and expands"
    );
    let output = click(&mut suite, rect(&output, "Deutschland").unwrap().center());
    assert!(suite.place_filter.selected.is_empty());
    assert!(
        rect(&output, "Berlin").is_none(),
        "second header click collapses"
    );
    let output = click(&mut suite, rect(&output, "Deutschland").unwrap().center());
    let resets: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == "Reset" => Some(t.visual_bounding_rect()),
            _ => None,
        })
        .collect();
    let output = click(&mut suite, resets.last().unwrap().center());
    let region = rect(&output, "Berlin").expect("country expands to regions");
    assert_eq!(
        output
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.job.text=="Berlin"))
            .count(),
        1,
        "region starts collapsed"
    );
    let output = click(
        &mut suite,
        egui::pos2(
            region.left() - 8. - ctx.style().spacing.indent / 2.,
            region.center().y,
        ),
    );
    let city = rect(&output, "Berlin").expect("region expands to places");
    assert!(city.top() > region.top());
    let counts: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == "1" => Some(t.visual_bounding_rect()),
            _ => None,
        })
        .collect();
    assert!(counts.len() >= 4);
    assert!(
        counts
            .iter()
            .all(|r| (r.right() - counts[0].right()).abs() < 1.),
        "counts align across depths: {counts:?}"
    );
    let output = click(&mut suite, city.center());
    assert!(suite.place_filter.selected.contains(&Selection::Place(1)));
    assert_eq!(suite.visible(), vec![0]);
    assert!(suite.group.is_none());
    let france = rect(&output, "Frankreich").unwrap();
    let output = click(&mut suite, france.center());
    assert_eq!(suite.visible(), vec![0, 1], "country OR city");
    let output = click(&mut suite, rect(&output, "Berlin").unwrap().center());
    assert_eq!(suite.visible(), vec![1], "city toggles off independently");
    let output = click(&mut suite, rect(&output, "Frankreich").unwrap().center());
    assert!(suite.place_filter.selected.is_empty());
    assert_eq!(suite.visible(), vec![0, 1, 2]);
    let output = click(&mut suite, rect(&output, "Deutschland").unwrap().center());
    assert_eq!(suite.visible(), vec![0]);
    let output = click(&mut suite, rect(&output, "Alles").unwrap().center());
    assert!(suite.place_filter.selected.is_empty());
    let output = click(&mut suite, rect(&output, "Deutschland").unwrap().center());
    assert_eq!(suite.visible(), vec![0]);
    let resets: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.job.text == "Reset" => Some(t.visual_bounding_rect()),
            _ => None,
        })
        .collect();
    let _ = click(&mut suite, resets.last().unwrap().center());
    assert!(suite.place_filter.selected.is_empty());
    assert_eq!(suite.visible(), vec![0, 1, 2]);
    for (label, expanded) in [
        ("Alle Orte einklappen", false),
        ("Alle Orte aufklappen", true),
    ] {
        let output = frame(&mut suite, vec![]);
        let pos = rect(&output, "Deutschland").unwrap().center();
        let _ = frame(
            &mut suite,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        let _ = frame(
            &mut suite,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
        let menu = frame(&mut suite, vec![]);
        let pos = rect(&menu, label)
            .expect("bulk disclosure actions are available")
            .center();
        let output = click(&mut suite, pos);
        assert_eq!(rect(&output, "Berlin").is_some(), expanded);
        assert_eq!(rect(&output, "Paris").is_some(), expanded);
        assert!(
            suite.place_filter.selected.is_empty(),
            "disclosure leaves filters unchanged"
        );
    }
}

#[test]
fn viewer_navigation_preserves_library_sessions_and_inventory() {
    let mut suite = test_suite();
    suite.root = Some("/Fotos".into());
    suite.items = ["a.jpg", "b.jpg"]
        .into_iter()
        .map(|name| {
            Media::from_path(std::path::Path::new("/Fotos").join(name), "2020/01".into()).unwrap()
        })
        .collect();
    suite.selected = Some(0);
    suite.audio_library_revision = 42;
    for destination in [1, 0, 1, 0] {
        suite.navigate_viewer(destination);
        assert_eq!(suite.selected, Some(destination));
        assert_eq!(suite.items.len(), 2);
        assert!(!suite.collection.is_loading());
        assert!(!suite.comments.is_loading());
        assert!(!suite.organization.loading());
        assert_eq!(suite.audio_library_revision, 42);
    }
}

#[test]
fn fullscreen_viewer_toggles_and_navigates_without_reloading() {
    let mut suite = test_suite();
    suite.items = ["a.jpg", "b.jpg"]
        .into_iter()
        .map(|name| {
            Media::from_path(std::path::Path::new("/Fotos").join(name), "2020/01".into()).unwrap()
        })
        .collect();
    suite.selected = Some(0);
    let ctx = egui::Context::default();
    for (key, fullscreen, selected) in [
        (egui::Key::F, true, 0),
        (egui::Key::ArrowRight, true, 1),
        (egui::Key::ArrowLeft, true, 0),
        (egui::Key::Escape, false, 0),
    ] {
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            suite.media_viewer(ctx, &[0, 1], &mut Vec::new())
        });
        assert_eq!(suite.viewer_fullscreen, fullscreen);
        assert_eq!(suite.selected, Some(selected));
        assert!(!suite.collection.is_loading());
    }
}

#[test]
fn fullscreen_video_waits_for_space_before_starting_playback() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    struct Video(AtomicUsize);
    impl crate::ports::VideoPlayer for Video {
        fn play(&self, _: &std::path::Path) -> Result<(), String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }
    impl crate::ports::VideoPreviewSource for Video {
        fn duration(&self, _: &std::path::Path) -> Result<f64, String> {
            Err("test preview".into())
        }
        fn frame_at(
            &self,
            _: &std::path::Path,
            _: f64,
        ) -> Result<crate::ports::VideoFrame, String> {
            Err("test preview".into())
        }
    }
    let mut suite = test_suite();
    suite.native_menu = Some(Box::new(TestMenu(Arc::new(MenuHarness::default()))));
    let video = Arc::new(Video(AtomicUsize::new(0)));
    suite.services.video_player = video.clone();
    suite.services.video_preview = video.clone();
    suite.items =
        vec![Media::from_path("/Fotos/20211115_102505.mp4".into(), "2021/11".into()).unwrap()];
    suite.selected = Some(0);
    suite.viewer_fullscreen = true;
    let ctx = egui::Context::default();
    ctx.style_mut(|style| style.animation_time = 0.);
    let mut painted_grid = false;
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 720.),
            )),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| suite.media_viewer(ctx, &[0], &mut Vec::new()));
        let tiles: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Rect(rect)
                    if rect.fill == egui::Color32::from_rgb(20, 24, 30) =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect();
        // Areas perform an invisible measuring pass before painting.
        if !tiles.is_empty() {
            painted_grid = true;
            assert_eq!(tiles.len(), 6);
            let top = tiles
                .iter()
                .map(|rect| rect.top())
                .fold(f32::INFINITY, f32::min);
            let bottom = tiles
                .iter()
                .map(|rect| rect.bottom())
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(
                ((top + bottom) / 2. - 360.).abs() < 24.,
                "grid must be vertically centered: {top}..{bottom}"
            );

            for rect in tiles {
                assert!(rect.is_finite());
                assert!(rect.left() >= 0. && rect.top() >= 0.);
                assert!(rect.right() <= 1280.5 && rect.bottom() <= 720.5, "{rect:?}");
            }
        }
    }
    assert!(painted_grid, "fullscreen must paint the six-frame overview");
    assert_eq!(video.0.load(Ordering::SeqCst), 0);
    let input = egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::Space,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        let commands = suite.local_media_commands(ctx);
        suite.media_viewer(ctx, &[0], &mut Vec::new());
        for command in commands {
            suite.execute(command, ctx);
        }
    });
    assert_eq!(video.0.load(Ordering::SeqCst), 1);
    let mut saved = suite.bindings.export();
    saved.get_mut("play_video").unwrap().as_mut().unwrap().key = "P".into();
    suite.bindings.restore(&saved).unwrap();
    for (key, expected) in [(egui::Key::Space, 1), (egui::Key::P, 2)] {
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            let commands = suite.local_media_commands(ctx);
            suite.media_viewer(ctx, &[0], &mut Vec::new());
            for command in commands {
                suite.execute(command, ctx);
            }
        });
        assert_eq!(video.0.load(Ordering::SeqCst), expected);
    }
}

#[test]
fn saved_date_refreshes_comments_even_when_stopping_playback_fails() {
    use photosuite_application::diary::{AudioControl, AudioPlayer, VerificationProgress};
    struct Player;
    impl AudioPlayer for Player {
        fn open(
            &self,
            _: &crate::domain::diary_timeline::DiaryTimeline,
            _: &std::path::Path,
            _: &[Media],
        ) -> Result<(), String> {
            panic!("must not start playback")
        }
        fn revise(
            &self,
            _: &crate::domain::diary_timeline::DiaryTimeline,
            _: &VerificationProgress,
        ) -> Result<(), String> {
            panic!("must not revise playback")
        }
        fn control(&self, command: AudioControl) -> Result<(), String> {
            assert_eq!(command, AudioControl::Stop);
            Err("player unavailable".into())
        }
    }
    let mut suite = test_suite();
    let root = std::path::Path::new("/fixture");
    let result = photosuite_application::date_correction::follow_up::FollowUp {
        diary: &mut suite.diary,
        diary_catalog: &mut suite.diary_catalog,
        audio_preparation: &mut suite.audio_preparation,
        comments: &mut suite.comments,
        audio_library: &mut suite.audio_library,
    }
    .after_save(root, &Player);
    assert_eq!(result.playback_error.as_deref(), Some("player unavailable"));
    assert!(suite.comments.is_loading());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !suite.comments.is_loaded() {
        suite.comments.poll();
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert_eq!(suite.comments.authoritative_catalog().unwrap().0, root);
}

#[test]
fn application_comment_reconciliation_ignores_stale_library_changes() {
    use photosuite_application::comments::{CommentChanges, reconciliation::Reconciliation};
    let mut suite = test_suite();
    let root = std::path::Path::new("/current");
    let photo = Media::from_path(root.join("2020/01/photo.jpg"), "2020/01".into()).unwrap();
    suite.items.push(photo.clone());
    suite.known_media.insert(photo.path().into());
    let changes = CommentChanges {
        root: "/previous".into(),
        media: [crate::domain::tags::LibraryFile::new("2020/01/photo.jpg".into()).unwrap()].into(),
    };
    let updated = Reconciliation {
        comments: &suite.comments,
        audio: &mut suite.audio_library,
        organization: &mut suite.organization,
        diary_catalog: &mut suite.diary_catalog,
        dates: &mut suite.media_dates,
    }
    .apply(
        Some(root),
        &changes,
        &mut suite.items,
        &mut suite.known_media,
    );
    assert!(!updated);
    assert_eq!(suite.items.len(), 1);
    assert_eq!(suite.items[0].path(), photo.path());
    assert!(!suite.comments.is_loading());
}
