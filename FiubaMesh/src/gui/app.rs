use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;

use eframe::egui;

use super::threads::{self, LayerInputs, Message};
use super::widgets::{domain_bounds, AdvancedSettings, ParamMode, Parameters, Thickness};
use crate::foam::runner::stop_meshing;
use crate::foam::runner::open_paraview;
use crate::gui::threads::MeshOptions;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub enum StatusMessage {
    None,
    Info(String),
    Success(String),
    Error(String),
}

impl StatusMessage {
    pub fn text(&self) -> &str {
        match self {
            StatusMessage::None => "",
            StatusMessage::Info(t) | StatusMessage::Success(t) | StatusMessage::Error(t) => t,
        }
    }
}

// Stage of the app: Configuration (input form), Processing (generating the case files),
// MeshingApproved (asks to run OpenFOAM) and Meshing (OpenFOAM running)
#[derive(PartialEq)]
pub(super) enum AppState {
    Configuration,
    Processing,
    MeshingApproved,
    Meshing,
}

// Data of the whole window. The views in vistas.rs read it and the methods below change it
pub struct MyApp {
    pub(super) path_stl: String,
    pub(super) parameters: Parameters,

    pub(super) state: AppState,
    pub(super) status: StatusMessage,
    pub(super) status_at: Instant,

    // Channel used by the threads to send messages to the GUI
    receptor_message: mpsc::Receiver<Message>,
    emisor_message: mpsc::Sender<Message>,

    pub(super) show_debug: bool,
    pub(super) history: Vec<String>,
    // Raised when the user presses STOP. The threads check it before each step
    stop_flag: Arc<AtomicBool>,

    pub(super) show_advanced: bool,
    pub(super) advanced: AdvancedSettings,

}
// Creates the app in the Configuration stage with default parameters and an empty channel
impl Default for MyApp {
    fn default() -> Self {
        let (emisor, receptor) = mpsc::channel();
        Self {
            path_stl: String::new(),
            parameters: Parameters::default(),
            state: AppState::Configuration,
            status: StatusMessage::None,
            receptor_message: receptor,
            emisor_message: emisor,
            show_debug: false,
            history: Vec::new(),
            stop_flag: Arc::new(AtomicBool::new(false)),
            show_advanced: false,
            advanced: AdvancedSettings::default(),
            status_at: Instant::now(),
        }
    }
}

// Reads every pending message from the threads and updates the state of the app (once per frame)
impl MyApp {
    fn procces_messages(&mut self) {
        while let Ok(message) = self.receptor_message.try_recv() {
            match message {
                Message::Command(command) => {
                    self.history.push(format!("$ {}", command));
                }
                Message::Progress(text) => {
                    self.set_status(StatusMessage::Info(text));
                }
                Message::CaseReady => {
                    self.state = AppState::MeshingApproved;
                    self.set_status(StatusMessage::None);
                }
                Message::MeshingFinished => {
                    self.state = AppState::Configuration;
                    self.set_status(StatusMessage::Success("✅ Proceso finalizado con éxito.".to_string()));
                }
                Message::Error(text) => {
                    self.state = AppState::Configuration;
                    self.set_status(StatusMessage::Error(text));
                }
                Message::Log(line) => {
                    self.history.push(line);
                }
                Message::Clear => {
                    self.history.clear();
                }
                Message::Stopped => {
                    self.state = AppState::Configuration;
                    self.set_status(StatusMessage::Info(
                        "Proceso cancelado por el usuario. Archivos guardados.".to_string(),
                    ));
                }
            }
        }
    }

    // Starts generating the case files from the STL, the layer parameters and the advanced options
    // Shows an error instead if there is no STL or the domain is invalid
    pub(super) fn generate_case(&mut self) {
        if self.path_stl.is_empty() {
            self.set_status(StatusMessage::Error("Error: Debes seleccionar un archivo STL.".to_string()));
            return;
        }

        if let Err(e) = domain_bounds(&mut self.advanced) {
            self.set_status(StatusMessage::Error(format!("Error: {}", e)));
            return;
        }

        let p = &self.parameters;
        let layer_inputs = match p.mode {
            ParamMode::Manual => {
                if p.thickness_value_str.trim().is_empty()
                    || p.expansion_ratio_str.trim().is_empty()
                    || p.n_layers_str.trim().is_empty()
                {
                    self.set_status(StatusMessage::Error(
                        "Error: Debes especificar espesor, expansion ratio y número de capas."
                            .to_string(),
                    ));
                    return;
                }

                let (initial_thick, final_thick) = match p.thickness {
                    Thickness::Inicial => (Some(p.thickness_value), None),
                    Thickness::Final => (None, Some(p.thickness_value)),
                };
                LayerInputs::Manual {
                    initial_thickness: initial_thick,
                    final_thickness: final_thick,
                    n_layers: p.n_layers,
                    exp_ratio: p.expansion_ratio,
                }
            }

            ParamMode::SemiAutomatic => {
                if p.first_layer_str.trim().is_empty()
                    || p.reynolds_str.trim().is_empty()
                    || p.arc_length_str.trim().is_empty()
                {
                    self.set_status(StatusMessage::Error(
                        "Error: Debes especificar espesor de primera capa, número de Reynolds y longitud característica."
                            .to_string(),
                    ));
                    return;
                }

                LayerInputs::SemiAutomatic {
                    reynolds_number: p.reynolds,
                    initial_layer_thickness: p.first_layer,
                    boundary_layer_length: p.arc_length,
                }
            }
        };

        let resultado = threads::start_config(
            self.emisor_message.clone(),
            PathBuf::from(&self.path_stl),
            layer_inputs,
            self.mesh_options(),
        );

        match resultado {
            Ok(()) => {
                self.state = AppState::Processing;
                self.set_status(StatusMessage::Info("Iniciando...".to_string()));
            }
            Err(error) => self.set_status(StatusMessage::Error(error)),
        }
    }

    // Collects the advanced window settings into the options for the mesher
    // The manual domain is only used when both corners were given
    fn mesh_options(&self) -> MeshOptions {
        let a = &self.advanced;
        MeshOptions {
            max_cells: a.max_cells,
            cores: a.cores,
            domain: a.domain_min.zip(a.domain_max).map(|(min, max)| [min, max]),
            min_cells_at_bbox_axis: a.min_cells_axis,
            base_cell_size: a.base_cell_size,
            refined_cell_size: a.refined_cell_size,
            high_quality_mesh: a.high_quality_mesh,
        }
    }

    // Starts meshing the generated case. Goes to Meshing, or back to Configuration if the thread could not start
    pub(super) fn start_meshing(&mut self) {
        self.stop_flag.store(false, Ordering::SeqCst);
        match threads::start_meshing(self.emisor_message.clone(), self.stop_flag.clone()) {
            Ok(()) => {
                self.state = AppState::Meshing;
                self.set_status(StatusMessage::Info(
                    "Ejecutando OpenFOAM (esto tardará unos minutos)...".to_string(),
                ));
            }
            Err(error) => {
                self.state = AppState::Configuration;
                self.set_status(StatusMessage::Error(error));
            }
        }
    }

    pub(super) fn start_batch_meshing(&mut self, root: PathBuf) {
        self.stop_flag.store(false, Ordering::SeqCst);
        match threads::start_batch_meshing(
            self.emisor_message.clone(),
            root,
            self.stop_flag.clone(),
        ) {
            Ok(()) => {
                self.state = AppState::Meshing; 
                self.set_status(StatusMessage::Info("Iniciando mallado por lotes...".to_string()));
            }
            Err(error) => self.set_status(StatusMessage::Error(error)),
        }
    }

    pub(super) fn open_paraview(&mut self) {
        let out_dir = PathBuf::from(threads::CASE_FOLDER);
        match open_paraview(&out_dir) {
            Ok(_) => {
                self.set_status(StatusMessage::Success("ParaView ejecutándose.".to_string()));
            }
            Err(mensaje_error) => {
                self.set_status(StatusMessage::Error(format!("Error: {}", mensaje_error)));
            }
        }
    }
    // Handles STOP: raises the stop flag first so no new step begins, then kills the running OpenFOAM processes
    pub(super) fn stop_meshing(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        stop_meshing();
        self.set_status(StatusMessage::Info("Deteniendo procesos...".to_string()));
    }

    pub(super) fn set_status(&mut self, status: StatusMessage) {
        self.status = status;
        self.status_at = Instant::now();
    }
}

// Runs every frame: reads messages, paints the background, shows the screen of the current stage and the floating windows
impl eframe::App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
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
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match self.state {
                    AppState::Configuration | AppState::Processing | AppState::Meshing => {
                        self.configuration_view(ui)
                    }
                    AppState::MeshingApproved => self.confirmation_view(ui),
                });
        });

        if self.show_debug {
            self.debug_window(ui.ctx());
        }

        if self.show_advanced {
            self.advanced_window(ui.ctx());
        }

        self.toast(ui.ctx());
        if matches!(self.state, AppState::Processing | AppState::Meshing) {
            ui.ctx().request_repaint();
        }
    }
}