use std::path::PathBuf;
use std::sync::mpsc;

use eframe::egui;

use crate::{foam::runner::{detener_mallado, open_paraview}, gui::threads::Message};
use super::widgets::{self, Action, Parameters, Thickness};
use super::threads;


#[derive(PartialEq)]
enum AppState {
    Configuration,
    Processing,
    MeshingApproved,
    Meshing,
}



pub struct MiApp {
    path_stl: String,
    parameters: Parameters,

    state: AppState,
    current_msg: String,

    receptor_message: mpsc::Receiver<Message>,
    emisor_message: mpsc::Sender<Message>,

    show_debug: bool,
    historial_debug: Vec<String>,
}

impl Default for MiApp {
    fn default() -> Self {
        let (emisor, receptor) = mpsc::channel();
        Self {
            path_stl: String::new(),
            parameters: Parameters::default(),
            state: AppState::Configuration,
            current_msg: String::new(),
            receptor_message: receptor,
            emisor_message: emisor,
            show_debug: false,
            historial_debug: Vec::new(),
        }
    }
}
impl MiApp {
    fn procces_messages(&mut self) {
        while let Ok(message) = self.receptor_message.try_recv() {
            match message {
                Message::Command(command) => {
                    self.historial_debug.push(format!("$ {}", command));
                }
                Message::Progress(text) => {
                    self.current_msg = text;
                }
                Message::CaseReady => {
                    self.state = AppState::MeshingApproved;
                }
                Message::MeshingFinished => {
                    self.state = AppState::Configuration;
                    self.current_msg = "✅ Proceso finalizado con éxito.".to_string();
                }
                Message::Error(text) => {
                    self.state = AppState::Configuration;
                    self.current_msg = text;
                }
            }
        }
    }

    fn configuration_view(&mut self, ui: &mut egui::Ui) {
        let is_busy = matches!(self.state, AppState::Processing | AppState::Meshing);

        widgets::title(ui, &mut self.show_debug);
        ui.separator();

        ui.add_enabled_ui(!is_busy, |ui| {
            widgets::stl_selector(ui, &mut self.path_stl);
            ui.add_space(10.0);
            widgets::selector_thickness(ui, &mut self.parameters.thickness);
            widgets::panel_parameters(ui, &mut self.parameters);
            ui.add_space(20.0);

            match widgets::buttons_action(ui, is_busy, threads::case_generated()) {
                Some(Action::Generate) => self.generate_case(),
                Some(Action::Mesh) => self.start_meshing(),
                Some(Action::OpenParaview) => self.open_paraview(),
                None => {}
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

                let boton_detener = egui::Button::new("⏹ STOP").fill(egui::Color32::from_rgb(200, 50, 50));
                if ui.add(boton_detener).clicked() {
                    detener_mallado();
                    self.current_msg = "Deteniendo procesos...".to_string();
                }
            } else if matches!(self.state, AppState::Processing) {
                ui.spinner();
                ui.label(egui::RichText::new(&self.current_msg).color(egui::Color32::LIGHT_BLUE));
            } else if !self.current_msg.is_empty() {
                // Rojo si el texto contiene "error", verde en caso contrario
                let color = if self.current_msg.to_lowercase().contains("error") {
                    egui::Color32::RED
                } else {
                    egui::Color32::GREEN
                };
                ui.label(egui::RichText::new(&self.current_msg).color(color));
            }
        });
    }

    fn confirmation_view(&mut self, ui: &mut egui::Ui) {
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
                self.current_msg = "Proceso cancelado por el usuario. Archivos guardados.".to_string();
            }
        });
    }

    fn debug_window(&mut self, ctx: &egui::Context) {
        egui::Window::new("Consola de Comandos")
            .open(&mut self.show_debug)
            .resizable(true)
            .default_width(500.0)
            .default_height(300.0)
            .default_pos(egui::pos2(15.0, 15.0))
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Comandos OpenFOAM")
                    .italics()
                    .color(egui::Color32::GRAY));

                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for linea in &self.historial_debug {
                            ui.label(egui::RichText::new(linea)
                                .family(egui::FontFamily::Monospace)
                                .color(egui::Color32::from_rgb(100, 255, 100)));
                        }
                    });
            });
    }

    
    fn generate_case(&mut self) {
        if self.path_stl.is_empty() {
            self.current_msg = "Error: Debes seleccionar un archivo STL.".to_string();
            return;
        }

        let p = &self.parameters;
        let (initial_thick, final_thick) = match p.thickness {
            Thickness::Inicial => (Some(p.thickness_value), None),
            Thickness::Final => (None, Some(p.thickness_value)),
        };

        let resultado = threads::start_config(
            self.emisor_message.clone(),
            PathBuf::from(&self.path_stl),
            initial_thick,
            final_thick,
            p.n_layers,
            p.expansion_ratio,
        );

        match resultado {
            Ok(()) => {
                self.state = AppState::Processing;
                self.current_msg = "Iniciando...".to_string();
            }
            Err(error) => self.current_msg = error,
        }
    }

    fn start_meshing(&mut self) {
        match threads::start_meshing(self.emisor_message.clone()) {
            Ok(()) => {
                self.state = AppState::Meshing;
                self.current_msg = "Ejecutando OpenFOAM (esto tardará unos minutos)...".to_string();
            }
            Err(error) => {
                self.state = AppState::Configuration;
                self.current_msg = error;
            }
        }
    }

    fn open_paraview(&mut self) {
        let out_dir = PathBuf::from(threads::CASE_FOLDER);
        match open_paraview(&out_dir) {
            Ok(_) => {
                self.current_msg = " ParaView ejecutándose.".to_string();
            }
            Err(mensaje_error) => {
                self.current_msg = format!("Error: {}", mensaje_error);
            }
        }
    }
}

impl eframe::App for MiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.state_bar(ui);
        self.procces_messages();

        let rect = ui.max_rect();
        egui::Image::new(egui::include_image!("../../assets/BackgroundGui.jpeg"))
            .fit_to_exact_size(rect.size())
            .maintain_aspect_ratio(false)
            .tint(egui::Color32::from_gray(140))
            .paint_at(ui, rect);

        let mi_frame = egui::Frame::NONE
            .inner_margin(25.0)
            .fill(egui::Color32::TRANSPARENT);
        mi_frame.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.style_mut().spacing.item_spacing = egui::vec2(10.0, 15.0);
            ui.style_mut().spacing.button_padding = egui::vec2(15.0, 8.0);

            match self.state {
                AppState::Configuration | AppState::Processing | AppState::Meshing => {
                    self.configuration_view(ui)
                }
                AppState::MeshingApproved => self.confirmation_view(ui),
            }
        });

        if self.show_debug {
            self.debug_window(ui.ctx());
        }

        if matches!(self.state, AppState::Processing | AppState::Meshing) {
            ui.ctx().request_repaint();
        }
    }
}