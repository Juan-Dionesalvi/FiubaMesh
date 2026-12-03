use eframe::egui::{self, Color32};

use super::app::{AppState, MyApp, StatusMessage};
use super::threads;
use super::widgets::{self, Action, ParamMode};

const COLOR_BUSY: Color32 = Color32::LIGHT_BLUE;
const COLOR_INFO: Color32 = Color32::LIGHT_GRAY;
const COLOR_SUCCESS: Color32 = Color32::GREEN;
const COLOR_ERROR: Color32 = Color32::RED;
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
        ui.horizontal(|ui| match self.state {
            AppState::Meshing => {
                busy_indicator(ui, self.status.text());
                ui.add_space(10.0);

                let stop_button = egui::Button::new("⏹ STOP").fill(COLOR_STOP);
                if ui.add(stop_button).clicked() {
                    self.stop_meshing();
                }
            }
            AppState::Processing => busy_indicator(ui, self.status.text()),
            _ => {
                let (text, color) = match &self.status {
                    StatusMessage::None => return,
                    StatusMessage::Info(text) => (text, COLOR_INFO),
                    StatusMessage::Success(text) => (text, COLOR_SUCCESS),
                    StatusMessage::Error(text) => (text, COLOR_ERROR),
                };
                ui.label(egui::RichText::new(text).color(color));
            }
        });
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
                self.status = StatusMessage::Info(
                    "Proceso cancelado por el usuario. Archivos guardados.".to_string(),
                );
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
        egui::Window::new("⚙ Configuración avanzada")
            .open(&mut self.show_advanced)
            .resizable(true)
            .default_pos(egui::pos2(40.0, 60.0))
            .show(ctx, |ui| {
                ui.add_enabled_ui(!is_busy, |ui| {
                    widgets::advanced_panel(ui, &mut self.advanced);
                });
            });
    }

    fn is_busy(&self) -> bool {
        matches!(self.state, AppState::Processing | AppState::Meshing)
    }
}

fn busy_indicator(ui: &mut egui::Ui, msg: &str) {
    ui.spinner();
    ui.label(egui::RichText::new(msg).color(COLOR_BUSY));
}