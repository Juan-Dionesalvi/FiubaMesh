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

            match widgets::buttons_action(ui, is_busy, threads::case_generated(&self.current_case_directory)) {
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
        let mut is_open = self.show_advanced;
        
        egui::Window::new("⚙ Configuración avanzada")
            .open(&mut is_open)
            .resizable(true)
            .default_pos(egui::pos2(40.0, 60.0))
            .show(ctx, |ui| {
                ui.add_enabled_ui(!is_busy, |ui| {

                    let new_directory = widgets::advanced_panel(ui, &mut self.advanced, &self.configuration.get_workspace_directory());
                    
                    if new_directory.is_some_and(|new_directory| self.set_workspace_directory(new_directory)) {
                        self.current_msg = "Carpeta de trabajo actualizada".to_string();
                    }
                    
                });
            });
            
        self.show_advanced = is_open;
    }
    
    fn add_initial_description(ui: &mut egui::Ui) {
        ui.add_space(60.0);
        ui.heading("Bienvenido a FiubaMesh");
        ui.add_space(10.0);
        ui.label("Antes de comenzar, elija una carpeta donde se guardarán los casos de OpenFOAM.");
        ui.label("Podrás cambiar esta ubicación más adelante desde Configuración avanzada.");
    }
    
    fn add_padding(ui: &mut egui::Ui, text_width: f32, spacing: f32, path_button_width: f32) {
        let total_width = text_width + spacing + path_button_width;
        let left_padding = ((ui.available_width() - total_width) / 2.0).max(0.0);
        ui.add_space(left_padding);
    }
    
    fn get_path_dimensions(ui: &mut egui::Ui, path_string: String) -> (f32, f32, f32) {
        let font_id = egui::TextStyle::Body.resolve(ui.style());
            
        let path_width = ui.fonts_mut(|font| {
            font.layout_no_wrap(path_string.clone(), font_id, egui::Color32::WHITE).size().x
        });
            
        let path_button_width = 80.0;
        let spacing = ui.spacing().item_spacing.x;
        
        let max_text_width = (ui.available_width() - path_button_width - spacing - 40.0).max(200.0);
        let text_width = (path_width + 30.0).clamp(200.0, max_text_width);
        
        (path_button_width, text_width, spacing)
    }
    
    fn add_path_selection(&mut self, ui: &mut egui::Ui) {
        let mut path_string = self.recommended_path.display().to_string();
            
        let (path_button_width, text_width, spacing) = Self::get_path_dimensions(ui, path_string.clone());
        
        ui.horizontal(|ui| {
            Self::add_padding(ui, text_width, spacing, path_button_width);
            
            ui.add_sized([text_width, 28.0], egui::TextEdit::singleline(&mut path_string).interactive(false));
            
            if ui.add_sized([path_button_width, 28.0], egui::Button::new("Cambiar")).clicked() {
                if let Some(folder) = rfd::FileDialog::new().set_directory(&self.recommended_path).pick_folder() {
                    self.recommended_path = folder;
                }
            }
        });
    }
    
    fn add_continue_button(&mut self, ui: &mut egui::Ui) {
        let continue_button = egui::Button::new("Continuar con esta carpeta")
            .min_size(egui::vec2(230.0, 36.0))
            .fill(egui::Color32::from_rgb(43, 111, 185));
    
        if ui.add(continue_button).clicked() {
            if std::fs::create_dir_all(&self.recommended_path).is_ok() 
                && self.set_workspace_directory(self.recommended_path.clone())
            {
                self.state = AppState::Configuration;   
            }
        }
    }
    
    pub(super) fn setup_workspace_view(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            Self::add_initial_description(ui);
            
            ui.add_space(20.0);
    
            self.add_path_selection(ui);
    
            ui.add_space(20.0);
            
            self.add_continue_button(ui);
        });
        
        self.state_bar(ui);
    }
}
