use eframe::egui::{self, Color32};

use super::app::{AppState, MyApp, StatusMessage};
use super::parameters::ParamMode;
use super::threads;
use super::widgets::{self, Action};

const COLOR_BUSY: Color32 = Color32::LIGHT_BLUE;
const TOAST_INFO: Color32 = Color32::from_rgb(70, 80, 95);
const TOAST_SUCCESS: Color32 = Color32::from_rgb(46, 125, 80);
const TOAST_ERROR: Color32 = Color32::from_rgb(160, 60, 60);
const TOAST_DURATION: f32 = 5.0;
const COLOR_STOP: Color32 = Color32::from_rgb(200, 50, 50);

impl MyApp {
    pub(super) fn configuration_view(&mut self, ui: &mut egui::Ui) {
        let is_busy = self.is_busy();

        widgets::title(ui, &mut self.show_debug, &mut self.show_advanced);
        ui.separator();

        ui.add_enabled_ui(!is_busy, |ui| {
            widgets::stl_selector(ui, &mut self.path_stl);
            ui.add_space(10.0);
            widgets::selector_mode(ui, &mut self.parameters.mode);
            if self.parameters.mode == ParamMode::Manual {
                widgets::selector_thickness(ui, &mut self.parameters.thickness);
            }
            widgets::panel_parameters(ui, &mut self.parameters);
            ui.add_space(20.0);

            match widgets::buttons_action(ui, is_busy, threads::case_generated()) {
                Some(Action::Generate) => self.generate_case(),
                Some(Action::Mesh) => self.start_meshing(),
                Some(Action::OpenParaview) => self.open_paraview(),
                None => {}
            }
            if let Some(folder) = widgets::batch_button(ui) {
                self.start_batch_meshing(folder);
            }
        });
        self.status_bar(ui);
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        match self.state {
            AppState::Meshing => {
                ui.horizontal(|ui| {
                    busy_indicator(ui, self.status.text());
                    ui.add_space(10.0);

                    let stop_button = egui::Button::new("⏹ STOP").fill(COLOR_STOP);
                    if ui.add(stop_button).clicked() {
                        self.stop_meshing();
                    }
                });
            }
            AppState::Processing => {
                ui.horizontal(|ui| busy_indicator(ui, self.status.text()));
            }
            _ => {}
        }
    }

    pub(super) fn confirmation_view(&mut self, ui: &mut egui::Ui) {
        ui.heading("Archivos Generados Exitosamente");
        ui.label("Los archivos de configuración se encuentran en la carpeta 'case_openfoam'.");
        ui.add_space(10.0);
        ui.label("¿Deseas ejecutar OpenFOAM ahora?");

        ui.horizontal(|ui| {
            if ui.button("▶ Sí, ejecutar OpenFOAM").clicked() {
                self.start_meshing();
            }

            if ui.button("No, volver").clicked() {
                self.state = AppState::Configuration;
                self.set_status(StatusMessage::Info(
                    "Proceso cancelado por el usuario. Archivos guardados.".to_string(),
                ));
            }
        });
    }

    pub(super) fn debug_window(&mut self, ctx: &egui::Context) {
        egui::Window::new("Consola de Comandos")
            .open(&mut self.show_debug)
            .resizable(true)
            .default_width(500.0)
            .default_height(300.0)
            .default_pos(egui::pos2(15.0, 15.0))
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("Comandos OpenFOAM")
                        .italics()
                        .color(Color32::GRAY),
                );

                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for instruction in &self.history {
                            ui.label(
                                egui::RichText::new(instruction)
                                    .family(egui::FontFamily::Monospace)
                                    .color(Color32::from_rgb(100, 255, 100)),
                            );
                        }
                    });
            });
    }

    pub(super) fn advanced_window(&mut self, ctx: &egui::Context) {
        let is_busy = self.is_busy();
        let mut save_result: Option<Result<(), String>> = None;

        egui::Window::new("⚙ Configuración avanzada")
            .open(&mut self.show_advanced)
            .resizable(true)
            .default_pos(egui::pos2(40.0, 60.0))
            .show(ctx, |ui| {
                ui.add_enabled_ui(!is_busy, |ui| {
                    save_result = widgets::advanced_panel(ui, &mut self.advanced);
                });
            });

        match save_result {
            Some(Ok(())) => {
                self.set_status(StatusMessage::Success("Cambios guardados.".to_string()))
            }
            Some(Err(e)) => self.set_status(StatusMessage::Error(format!(
                "No se guardaron los cambios: {e}"
            ))),
            None => {}
        }
    }

    fn is_busy(&self) -> bool {
        matches!(self.state, AppState::Processing | AppState::Meshing)
    }

    pub(super) fn toast(&mut self, ctx: &egui::Context) {
        if self.is_busy() {
            return;
        }

        let (text, color) = match &self.status {
            StatusMessage::None => return,
            StatusMessage::Info(t) => (t.clone(), TOAST_INFO),
            StatusMessage::Success(t) => (t.clone(), TOAST_SUCCESS),
            StatusMessage::Error(t) => (t.clone(), TOAST_ERROR),
        };

        let elapsed = self.status_at.elapsed().as_secs_f32();
        if elapsed >= TOAST_DURATION {
            return;
        }

        ctx.request_repaint_after(std::time::Duration::from_secs_f32(TOAST_DURATION - elapsed));

        let mut dismissed = false;

        egui::Area::new(egui::Id::unique("toast"))
            .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(15.0, -15.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(color)
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_max_width(350.0);
                        ui.horizontal_top(|ui| {
                            ui.label(egui::RichText::new(&text).color(Color32::WHITE));
                            ui.add_space(6.0);

                            let close = egui::Button::new(
                                egui::RichText::new("✕").color(Color32::WHITE),
                            )
                            .frame(false);
                            if ui.add(close).on_hover_text("Cerrar").clicked() {
                                dismissed = true;
                            }
                        });
                    });
            });

        if dismissed {
            self.set_status(StatusMessage::None);
        }
    }
}

fn busy_indicator(ui: &mut egui::Ui, msg: &str) {
    ui.spinner();
    ui.label(egui::RichText::new(msg).color(COLOR_BUSY));
}