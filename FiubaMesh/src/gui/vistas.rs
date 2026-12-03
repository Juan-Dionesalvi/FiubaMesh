use eframe::egui;

use super::app::{AppState, MyApp};
use super::parameters::ParamMode;
use super::threads;
use super::widgets::{self, Action};

impl MyApp {
    pub(super) fn configuration_view(&mut self, ui: &mut egui::Ui) {
        let is_busy = matches!(self.state, AppState::Processing | AppState::Meshing);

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
        self.state_bar(ui);
    }

    fn state_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if matches!(self.state, AppState::Meshing) {
                ui.spinner();
                ui.label(egui::RichText::new(&self.current_msg).color(egui::Color32::LIGHT_BLUE));
                ui.add_space(10.0);

                let boton_detener =
                    egui::Button::new("⏹ STOP").fill(egui::Color32::from_rgb(200, 50, 50));
                if ui.add(boton_detener).clicked() {
                    self.stop_meshing();
                    self.current_msg = "Deteniendo procesos...".to_string();
                }
            } else if matches!(self.state, AppState::Processing) {
                ui.spinner();
                ui.label(egui::RichText::new(&self.current_msg).color(egui::Color32::LIGHT_BLUE));
            } else if !self.current_msg.is_empty() {
                let color = if self.current_msg.to_lowercase().contains("error") {
                    egui::Color32::RED
                } else {
                    egui::Color32::GREEN
                };
                ui.label(egui::RichText::new(&self.current_msg).color(color));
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

            if ui.button("No, salir").clicked() {
                self.state = AppState::Configuration;
                self.current_msg =
                    "Proceso cancelado por el usuario. Archivos guardados.".to_string();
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
                        .color(egui::Color32::GRAY),
                );

                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for linea in &self.historial_debug {
                            ui.label(
                                egui::RichText::new(linea)
                                    .family(egui::FontFamily::Monospace)
                                    .color(egui::Color32::from_rgb(100, 255, 100)),
                            );
                        }
                    });
            });
    }

    pub(super) fn advanced_window(&mut self, ctx: &egui::Context) {
        let is_busy = matches!(self.state, AppState::Processing | AppState::Meshing);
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
}
