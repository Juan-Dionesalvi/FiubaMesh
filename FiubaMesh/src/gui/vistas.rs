use std::path::Path;
use std::os::unix::ffi::OsStrExt;
use std::fs;
use eframe::egui::{self, Color32};

use crate::kernel::kernel::KernelState;

use super::app::{MyApp, StatusMessage, GeometryState};
use super::parameters::ParamMode;
use super::threads;
use super::widgets::{self, Action};

const COLOR_BUSY: Color32 = Color32::LIGHT_BLUE;
const TOAST_INFO: Color32 = Color32::from_rgb(70, 80, 95);
const TOAST_SUCCESS: Color32 = Color32::from_rgb(46, 125, 80);
const TOAST_ERROR: Color32 = Color32::from_rgb(160, 60, 60);
const TOAST_DURATION: f32 = 8.0;
const COLOR_STOP: Color32 = Color32::from_rgb(200, 50, 50);

impl MyApp {
    pub(super) fn configuration_view(&mut self, ui: &mut egui::Ui) {
        let is_busy = self.is_busy();

        widgets::title(ui, &mut self.show_debug, &mut self.show_advanced);
        
        ui.separator();
        
        ui.add_enabled_ui(!is_busy, |ui| {
            if widgets::stl_selector(ui, &mut self.path_stl) {
                self.load_geometry();
            }
            ui.add_space(10.0);
            
            widgets::selector_mode(ui, &mut self.parameters.mode);
            
            if self.parameters.mode == ParamMode::Manual {
                widgets::selector_thickness(ui, &mut self.parameters.thickness);
            }
            
            widgets::panel_parameters(ui, &mut self.parameters);
            ui.add_space(10.0);
            
            widgets::case_directory_selector(ui, self);
            ui.add_space(20.0);

            let can_generate = matches!(self.geometry, GeometryState::Ready(_));
            match widgets::buttons_action(ui, is_busy, can_generate, threads::case_generated(&self.current_case_directory)) {
                Some(Action::Generate) => self.generate_case(),
                Some(Action::Mesh) => self.start_meshing_in_current_case_directory(),
                Some(Action::OpenParaview) => self.open_paraview(),
                None => {}
            }

            ui.horizontal(|ui| {
                if let Some(folder) = widgets::batch_button(ui) {
                    self.start_batch_meshing(folder);
                }
            });
            
        });
        
        self.status_bar(ui);   
    }


    fn status_bar(&mut self, ui: &mut egui::Ui) {
        match self.state {
            KernelState::Meshing => {
                ui.horizontal(|ui| {
                    busy_indicator(ui, self.status.text());
                    ui.add_space(10.0);

                    let stop_button = egui::Button::new("⏹  ABORTAR").fill(COLOR_STOP);
                    if ui.add(stop_button).clicked() {
                        self.stop_meshing();
                    }
                });
            }
            KernelState::Processing => {
                ui.horizontal(|ui| busy_indicator(ui, self.status.text()));
            }
            _ => {}
        }

        if matches!(self.geometry, GeometryState::Loading) {
            ui.horizontal(|ui| busy_indicator(ui, "Analizando STL..."));
        }
    }

    pub(super) fn confirmation_view(&mut self, ui: &mut egui::Ui) {
        ui.heading("Archivos Generados Exitosamente");
        ui.label("Los archivos de configuración se encuentran en la carpeta 'case_openfoam'.");
        ui.add_space(10.0);
        ui.label("¿Deseas ejecutar OpenFOAM ahora?");

        ui.horizontal(|ui| {
            if ui.button("▶ Sí, ejecutar OpenFOAM").clicked() {
                self.start_meshing_in_current_case_directory();
            }

            if ui.button("No, volver").clicked() {
                self.state = KernelState::StandBy;
                self.set_status(StatusMessage::Info(
                    "Proceso cancelado por el usuario. Archivos guardados.".to_string(),
                ));
            }
        });
    }
    
    fn clean_current_case_directory(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        for entry in fs::read_dir(self.current_case_directory.clone())? {
            let entry = entry?;
            let path = entry.path();
            let file_type = entry.file_type()?;
    
            if file_type.is_dir() {
                fs::remove_dir_all(&path)?;
            } else {
                fs::remove_file(&path)?;
            }
        }
        
        Ok(())
    }
    
    pub(super) fn confirmation_popup(&mut self, ui: &mut egui::Ui) {
        egui::Modal::new(egui::Id::unique("confirm_dialog")).show(ui.ctx(), |ui| {
            ui.set_width(500.0);
            ui.heading(egui::RichText::new("Atención").size(24.0));
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Al proceder se eliminarán todos los archivos de la carpeta de caso.").size(16.0));
            ui.label(egui::RichText::new("¿Desea continuar?").size(16.0));
            ui.add_space(16.0);
    
            egui::Sides::new().show(
                ui,
                |_ui| {},
                |ui| {
                    
                    if ui.button(egui::RichText::new("Abortar").size(15.0)).clicked() {
                        self.show_confirmation_popup = false;
                    }
                    if ui.button(egui::RichText::new("Continuar").size(15.0)).clicked() {
                        self.show_confirmation_popup = false;
                        let _ = self.clean_current_case_directory();
                        self.generate_case();
                    }
                    
                },
            );
        });
    }

    pub(super) fn save_view(&mut self, ui: &mut egui::Ui) {
        ui.heading("El Mallado Finalizó Exitosamente");
        ui.add_space(10.0);
        ui.label("¿Deseas renombrar y/o mover la carpeta de caso?");

        ui.horizontal(|ui| {
            if ui.button("📂 Reonombrar y/o Mover").clicked() {
                if let Some(new_path) = rfd::FileDialog::new()
                    .set_title("Renombrar y/o Mover Carpeta de Caso")
                    .set_file_name("case_openfoam")
                    .save_file()
                {
                    match fs::rename(&self.current_case_directory, &new_path) {
                        Ok(_) => {
                            self.state = KernelState::StandBy;
                            self.set_status(StatusMessage::Success("Caso guardado con éxito.".to_string()));
                        }
                        Err(error) => {
                            self.set_status(StatusMessage::Error(format!("Error: No fue posible guardar el caso: {error}")));
                        }
                    }
                }
            }

            if ui.button("No, volver").clicked() {
                self.state = KernelState::StandBy;
            }
        });
    }

    pub(super) fn debug_window(&mut self, context: &egui::Context) {
        egui::Window::new("Consola de Comandos")
            .open(&mut self.show_debug)
            .resizable(true)
            .default_width(500.0)
            .default_height(300.0)
            .default_pos(egui::pos2(15.0, 15.0))
            .show(context, |ui| {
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

    pub(super) fn advanced_window(&mut self, context: &egui::Context) {
        let is_busy = matches!(self.state, KernelState::Processing | KernelState::Meshing);
        let mut is_open = self.show_advanced;
        let mut save_result: Option<Result<(), String>> = None;
        
        egui::Window::new("⚙ Configuración avanzada")
            .open(&mut is_open)
            .resizable(true)
            .default_pos(egui::pos2(40.0, 60.0))
            .show(context, |ui| {
                ui.add_enabled_ui(!is_busy, |ui| {
                    save_result = widgets::advanced_panel(ui, self);
                });
            });

        match save_result {
            Some(Ok(())) => {
                self.configuration.advanced_settings = Some(self.advanced.clone());
                
                let _ = self.configuration.save_configuration();
                
                self.set_status(StatusMessage::Success("Cambios guardados.".to_string()))
            }
            Some(Err(e)) => self.set_status(StatusMessage::Error(format!(
                "No se guardaron los cambios: {e}"
            ))),
            None => {}
        }
        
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
    
    pub fn path_does_not_contain_spaces(case_dir: &Path) -> bool {
        let full_path = std::fs::canonicalize(case_dir)
            .unwrap_or_else(|_| case_dir.to_path_buf());
    
        if full_path.as_os_str().as_bytes().contains(&b' ') {
            return false
        }
    
        true
    }
    
    fn add_path_selection(&mut self, ui: &mut egui::Ui) {
        let workspace = match dirs::document_dir().or_else(dirs::home_dir) {
            Some(path) => path,
            None => ".".into(),
        };
        
        let mut path_string = self.recommended_path.display().to_string();
            
        let (path_button_width, text_width, spacing) = Self::get_path_dimensions(ui, path_string.clone());
        
        ui.horizontal(|ui| {
            Self::add_padding(ui, text_width, spacing, path_button_width);
            
            ui.add_sized([text_width, 28.0], egui::TextEdit::singleline(&mut path_string).interactive(false));
            
            if ui.add_sized([path_button_width, 28.0], egui::Button::new("Cambiar")).clicked() {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title("Especificar Carpeta de Caso")
                    .set_directory(&workspace)
                    .pick_folder() 
                {
                    if Self::path_does_not_contain_spaces(&folder) {
                        self.recommended_path = folder;
                    } else {
                        self.set_status(StatusMessage::Error("La ruta de la carpeta de caso no puede contener espacios en blanco".to_string()));
                    }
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
            {
                if let Err(error) = self.configuration.try_to_update_workspace_directory(self.recommended_path.clone()) {
                    self.set_status(StatusMessage::Error(error));
                }
                if let Err(error) = self.configuration.try_to_update_current_case_directory(self.recommended_path.join("case_openfoam")) {
                    self.set_status(StatusMessage::Error(error));
                }
                
                self.current_case_directory = self.configuration.get_current_case_directory();
                self.is_case_ready = threads::case_generated(&self.current_case_directory);

                self.state = KernelState::StandBy;   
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
        
        self.status_bar(ui);
    }

    fn is_busy(&self) -> bool {
        matches!(self.state, KernelState::Processing | KernelState::Meshing)
    }

    pub(super) fn toast(&mut self, context: &egui::Context) {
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

        context.request_repaint_after(std::time::Duration::from_secs_f32(TOAST_DURATION - elapsed));

        let mut dismissed = false;

        egui::Area::new(egui::Id::unique("toast"))
            .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(15.0, -15.0))
            .order(egui::Order::Foreground)
            .show(context, |ui| {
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