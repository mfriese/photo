//! Presentation for the local companion transfer.
use eframe::egui;
use photosuite_application::app_import::{Session, Status};
use std::{path::PathBuf, sync::Arc};

#[derive(Default)]
pub struct AppImportDialog {
    pub visible: bool,
    session: Session,
    root: Option<PathBuf>,
    service: Option<Arc<crate::app_import_upload::ImportService>>,
    changed: bool,
    last_status: Option<Status>,
    qr: Option<Result<egui::TextureHandle, String>>,
}

impl AppImportDialog {
    pub fn open(
        &mut self,
        root: PathBuf,
        services: &photosuite_application::application::Services,
    ) {
        self.close();
        self.visible = true;
        self.service = Some(Arc::new(crate::app_import_upload::ImportService::new(
            root.clone(),
            services,
        )));
        self.root = Some(root);
        self.start();
    }

    fn start(&mut self) {
        self.qr = None;
        self.last_status = None;
        self.log("app_import.start");
        if let Some(service) = &self.service {
            self.session
                .start(Arc::new(crate::app_import_server::WlanServer(
                    service.clone(),
                )));
        }
    }

    pub fn close(&mut self) {
        self.session.shutdown();
        if let Some(service) = self.service.take()
            && let Ok(counts) = service.counts.lock()
        {
            self.changed |= counts.imported > 0 || counts.failed > 0;
            self.log(&format!(
                "app_import.summary imported={} already_imported={} failed={}",
                counts.imported, counts.already_imported, counts.failed
            ));
        }
        if self.visible {
            self.log("app_import.stop");
        }
        self.visible = false;
        self.qr = None;
        self.root = None;
        self.last_status = None;
    }

    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    fn log(&self, event: &str) {
        if let Some(root) = &self.root {
            crate::diagnostics::event(root, event);
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.visible {
            return;
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.close();
            return;
        }
        let status = self.session.status();
        if self.last_status.as_ref() != Some(&status) {
            match &status {
                Status::Listening { last_peer, .. } => {
                    if !matches!(self.last_status, Some(Status::Listening { .. })) {
                        self.log("app_import.listening");
                    }
                    if last_peer.is_some()
                        && !matches!(
                            self.last_status,
                            Some(Status::Listening {
                                last_peer: Some(_),
                                ..
                            })
                        )
                    {
                        self.log("app_import.first_ping");
                    }
                }
                Status::Failed(error) => self.log(&format!("app_import.failed {error}")),
                _ => {}
            }
            self.last_status = Some(status.clone());
        }
        let mut visible = true;
        let mut retry = false;
        crate::theme::dialog("App Import")
            .open(&mut visible)
            .collapsible(false)
            .resizable(false)
            .default_width(420.)
            .max_width((ctx.content_rect().width() - 32.).max(260.))
            .show(ctx, |ui| {
                crate::options_ui::spacing(ui);
                ui.label("Verbinde dein Smartphone mit demselben WLAN. Scanne den QR-Code in der PhotoSuite-App.");
                ui.add_space(10.);
                match status {
                    Status::Starting => {
                        ui.spinner();
                        ui.label("Verbindung wird vorbereitet …");
                    }
                    Status::Listening { address, last_peer } => {
                        let url = self.service.as_ref().and_then(|service| service.pairing.lock().ok().and_then(|qr| qr.clone()));
                        #[cfg(test)]
                        let url = url.or_else(|| Some(format!("http://{address}/api/v1/ping")));
                        let Some(url) = url else { ui.label("Kopplung wird vorbereitet …"); return; };
                        if self.qr.is_none() {
                            self.qr = Some(make_texture(ctx, &url));
                            if self.qr.as_ref().is_some_and(Result::is_err) {
                                self.log("app_import.qr_failed");
                            }
                        }
                        match self.qr.as_ref().unwrap() {
                            Ok(texture) => {
                                let side = ui.available_width().min(260.);
                                ui.vertical_centered(|ui| {
                                    ui.add(egui::Image::new((texture.id(), egui::vec2(side, side))));
                                });
                            }
                            Err(error) => { ui.colored_label(crate::theme::IMPORT_ERROR, error); }
                        }
                        ui.add_space(8.);
                        ui.label(format!("Lokaler Server: {address}"));
                        if let Some(service) = &self.service && let Ok(counts) = service.counts.lock() {
                            ui.label(format!("Importiert: {} · Bereits vorhanden: {} · Fehler: {}", counts.imported, counts.already_imported, counts.failed));
                        }
                        ui.add_space(8.);
                        if let Some(peer) = last_peer {
                            ui.colored_label(crate::theme::IMPORT_SUCCESS, "Verbindung erfolgreich");
                            ui.label(format!("Letztes Gerät: {peer}"));
                        } else {
                            ui.label("Warte auf die App …");
                        }
                    }
                    Status::Failed(error) => {
                        self.qr = None;
                        ui.colored_label(crate::theme::IMPORT_ERROR, error);
                        retry = ui.button("Erneut versuchen").clicked();
                    }
                    Status::Stopped => {
                        ui.label("Verbindungsdienst beendet.");
                        retry = ui.button("Erneut starten").clicked();
                    }
                }
            });
        if !visible {
            self.close();
        } else if retry {
            self.start();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

fn qr_image(url: &str) -> Result<image::RgbaImage, String> {
    let qr = qrcode::QrCode::new(url.as_bytes())
        .map_err(|error| format!("QR-Code konnte nicht erstellt werden: {error}"))?;
    let side = qr.width();
    // The QR standard requires a quiet zone of four modules on every side.
    let mut image =
        image::RgbaImage::from_pixel((side + 8) as u32, (side + 8) as u32, image::Rgba([255; 4]));
    for (index, module) in qr.to_colors().into_iter().enumerate() {
        if module == qrcode::Color::Dark {
            image.put_pixel(
                (index % side + 4) as u32,
                (index / side + 4) as u32,
                image::Rgba([0, 0, 0, 255]),
            );
        }
    }
    Ok(image)
}

fn make_texture(ctx: &egui::Context, url: &str) -> Result<egui::TextureHandle, String> {
    let image = qr_image(url)?;
    let source = egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    );
    Ok(ctx.load_texture("app_import_qr", source, egui::TextureOptions::NEAREST))
}

#[cfg(test)]
mod tests {
    #[test]
    fn connection_window_shows_ping_url_and_escape_stops_session() {
        use super::*;
        use photosuite_application::app_import::{ConnectionService, Event};
        use std::{
            sync::atomic::{AtomicBool, Ordering},
            time::{Duration, Instant},
        };

        struct FakeService;
        impl ConnectionService for FakeService {
            fn serve(&self, stop: &AtomicBool, notify: &dyn Fn(Event)) -> Result<(), String> {
                notify(Event::Listening("192.168.178.42:8742".parse().unwrap()));
                notify(Event::Ping("192.168.178.43".parse().unwrap()));
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                Ok(())
            }
        }

        let mut dialog = AppImportDialog {
            visible: true,
            ..Default::default()
        };
        dialog.session.start(Arc::new(FakeService));
        let deadline = Instant::now() + Duration::from_secs(2);
        while !matches!(
            dialog.session.status(),
            Status::Listening {
                last_peer: Some(_),
                ..
            }
        ) {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| dialog.show(ctx));
        let output = ctx.run(egui::RawInput::default(), |ctx| dialog.show(ctx));
        assert!(dialog.qr.as_ref().is_some_and(Result::is_ok));
        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Text(text) if text.galley.job.text.contains("Verbindung erfolgreich"))));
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
            |ctx| dialog.show(ctx),
        );
        assert!(!dialog.visible);
        assert_eq!(dialog.session.status(), Status::Stopped);
    }

    #[test]
    fn qr_has_square_modules_and_a_white_quiet_zone() {
        let image = super::qr_image("http://192.168.178.42:8742/api/v1/ping").unwrap();
        assert_eq!(image.width(), image.height());
        assert!(image.width() >= 29);
        assert!(image.pixels().any(|pixel| pixel.0[0] == 0));
        assert_eq!(image.get_pixel(0, 0).0, [255; 4]);
    }
}
