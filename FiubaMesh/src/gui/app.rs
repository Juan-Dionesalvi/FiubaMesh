use crate::kernel::kernel::LoadedStl;
use crate::kernel::kernel::Message;
use crate::kernel::kernel::ManualParams;
use crate::kernel::kernel::SemiAutomaticParams;
use crate::kernel::kernel::Kernel;
use std::path::Path;
use crate::gui::app_configuration::AppConfiguration;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;
use crate::foam::runner::clean_processors_directories;

use eframe::egui;

use super::advanced_settings::AdvancedSettings;
use super::parameters::{ParamMode, Parameters, Thickness};
use crate::foam::runner::open_paraview;
use crate::foam::runner::stop_meshing;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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

pub(super) enum GeometryState {
    None,
    Loading,
    Ready(Arc<LoadedStl>),
    Failed(String),
}

// Stage of the app: Configuration (input form), Processing (generating the case files),
// MeshingApproved (asks to run OpenFOAM) and Meshing (OpenFOAM running)
#[derive(PartialEq)]
pub(super) enum AppState {
    Configuration,
    SetupWorkspace,
    Processing,
    MeshingApproved,
    Meshing,
    FinishedMeshing,
}

// Data of the whole window. The views in vistas.rs read it and the methods below change it
pub struct MyApp {
    pub(super) kernel: Kernel,
    
    pub(super) configuration: AppConfiguration,
    pub(super) current_case_directory: PathBuf,
    pub(super) openfoam_environment: PathBuf,
    pub(super) is_case_ready: bool,
    pub(super) recommended_path: PathBuf,
    
    pub(super) path_stl: String,
    pub(super) parameters: Parameters,

    pub(super) state: AppState,
    pub(super) status: StatusMessage,
    pub(super) status_at: Instant,

    // Channel used by the threads to send messages to the GUI
    receiver: mpsc::Receiver<Message>,
    sender: mpsc::Sender<Message>,

    pub(super) show_debug: bool,
    pub(super) history: Vec<String>,
    // Raised when the user presses STOP. The threads check it before each step
    stop_flag: Arc<AtomicBool>,

    pub(super) show_advanced: bool,
    pub(super) advanced: AdvancedSettings,

    pub(super) show_confirmation_popup: bool,

    pub(super) geometry: GeometryState,
    geometry_request: u64,
}

// Reads every pending message from the threads and updates the state of the app (once per frame)
impl MyApp {
    pub fn new() -> Self {
        let configuration = AppConfiguration::load_configuration();
        
        let current_case_directory = configuration.get_current_case_directory();
        
        let is_case_ready = Self::case_generated(&current_case_directory);
        
        let initial_state = if configuration.workspace_directory.is_some() {
            AppState::Configuration
        } else {
            AppState::SetupWorkspace
        };
        
        let (sender, receiver) = mpsc::channel();
        
        Self {
            kernel: Kernel::new(&current_case_directory.display().to_string()),
            configuration: configuration.clone(), 
            current_case_directory: current_case_directory.to_path_buf(), 
            openfoam_environment: configuration.get_openfoam_environment(),
            is_case_ready,
            recommended_path: Self::get_recommended_path(),
            state: initial_state,
            status: StatusMessage::None,
            status_at: Instant::now(),
            receiver,
            sender,
            path_stl: configuration.get_path_stl(),
            parameters: configuration.get_parameters(),
            show_debug: false,
            history: Vec::new(),
            stop_flag: Arc::new(AtomicBool::new(false)),
            show_advanced: false,
            advanced: configuration.get_advanced_settings(),
            show_confirmation_popup: false,
            geometry: GeometryState::None,
            geometry_request: 0,
        }
    }
    
    // Returns true if a case was already generated in case_directory
    fn case_generated(case_directory: &Path) -> bool {
        Path::new(case_directory).join("system").exists()
    }
    
    
    fn get_recommended_path() -> PathBuf {
        let recommended_path = match dirs::document_dir().or_else(dirs::home_dir) {
            Some(path) => path,
            None => ".".into(),
        };
        
        recommended_path.join("FiubaMesh")
    }
    
    fn process_messages(&mut self, message: Message) {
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
                self.state = AppState::FinishedMeshing;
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
                let _ = clean_processors_directories(&self.current_case_directory);
                
                self.state = AppState::Configuration;
                self.set_status(StatusMessage::Info(
                    "Proceso cancelado por el usuario. Archivos guardados.".to_string(),
                ));
            }
            Message::StlLoaded { request, result } => {
                if request == self.geometry_request {
                    match result {
                        Ok(loaded) => {
                            self.history.push("--- Reporte de carga del STL ---".to_string());
                            self.history.extend(loaded.load_lines.iter().cloned());
                            self.geometry = GeometryState::Ready(Arc::new(loaded));
                        }
                        Err(e) => {
                            self.geometry = GeometryState::Failed(e.clone());
                            self.set_status(StatusMessage::Error(e));
                        }
                    }
                }
            }
        }
    }
    
    fn get_manual_inputs(&mut self) -> Option<ManualParams> {
        if self.parameters.thickness_value_str.trim().is_empty()
            || self.parameters.expansion_ratio_str.trim().is_empty()
            || self.parameters.n_layers_str.trim().is_empty()
        {
            self.set_status(StatusMessage::Error(
                "Error: Debes especificar espesor, expansion ratio y número de capas."
                    .to_string(),
            ));
            
            return None;
        }
        
        let (initial_layer_thickness, final_layer_thickness) = match self.parameters.thickness {
            Thickness::Inicial => (Some(self.parameters.thickness_value), None),
            Thickness::Final => (None, Some(self.parameters.thickness_value)),
        };
        
        Some(ManualParams {
            initial_layer_thickness,
            final_layer_thickness,
            n_layers: self.parameters.n_layers,
            expansion_ratio: self.parameters.expansion_ratio,
        })
    }
    
    fn get_semi_automatic_inputs(&mut self) -> Option<SemiAutomaticParams> {
        if self.parameters.first_layer_str.trim().is_empty()
            || self.parameters.reynolds_str.trim().is_empty()
            || self.parameters.characteristic_length_str.trim().is_empty()
        {
            self.set_status(StatusMessage::Error(
                "Error: Debes especificar espesor de primera capa, número de Reynolds y longitud característica."
                    .to_string(),
            ));
            
            return None;
        }
        
        Some(SemiAutomaticParams {
            reynolds_number: self.parameters.reynolds,
            initial_layer_thickness: self.parameters.first_layer,
            characteristic_length: self.parameters.characteristic_length,
        })
    }

    // Starts generating the case files from the STL, the layer parameters and the advanced options
    // Shows an error instead if there is no STL or the domain is invalid
    pub(super) fn generate_case(&mut self) {
        let loaded = match &self.geometry {
            GeometryState::Ready(l) => l.clone(),
            GeometryState::Loading => {
                self.set_status(StatusMessage::Info("Analizando el STL, esperá un momento...".to_string()));
                return;
            }
            GeometryState::Failed(e) => {
                let msg = format!("Error: el STL no se pudo leer ({e}).");
                self.set_status(StatusMessage::Error(msg));
                return;
            }
            GeometryState::None => {
                self.set_status(StatusMessage::Error("Error: Debes seleccionar un archivo STL.".to_string()));
                return;
            }
        };
        
        if self.current_case_directory.join("system").is_dir() ||
            self.current_case_directory.join("constant").is_dir() 
        {
            self.show_confirmation_popup = true;
            return;
        }
        
        match self.parameters.mode {
            ParamMode::Manual => {
                if let Some(inputs) = self.get_manual_inputs() {
                    self.kernel.generate_case_manually(inputs, self.advanced.get_settings());
                }
            },
            ParamMode::SemiAutomatic => {
                if let Some(inputs) = self.get_semi_automatic_inputs() {
                    self.kernel.generate_case_semi_automatically(inputs, self.advanced.get_settings());
                }
            },
        }
    }    
    
    
    
    pub fn processing_parameters(&mut self) {
        self.configuration.parameters = Some(self.parameters.clone());
        self.configuration.path_stl = Some(self.path_stl.clone());
        self.configuration.current_case_directory = Some(self.current_case_directory.clone());
        
        let _ = self.configuration.save_configuration();
        
        self.state = AppState::Processing;
        self.set_status(StatusMessage::Info("Iniciando...".to_string()));        
    }

    pub fn parameters_processing_failure(&mut self, error: String) {
        self.set_status(StatusMessage::Error(error));
    }


    pub(super) fn start_meshing_in_current_case_directory(&mut self) {
        self.stop_flag.store(false, Ordering::SeqCst);

        self.kernel.mesh_case_openfoam();
    }
    
    pub fn mesh_in_progress(&mut self) {
        self.state = AppState::Meshing;
        self.set_status(StatusMessage::Info(
            "Ejecutando OpenFOAM (esto tardará unos minutos)...".to_string(),
        ));
    }
    
    pub fn mesh_failure(&mut self, error: String) {
        self.state = AppState::Configuration;
        self.set_status(StatusMessage::Error(error));
    }



    pub(super) fn start_batch_meshing(&mut self, root: PathBuf) {
        self.stop_flag.store(false, Ordering::SeqCst);
        
        self.kernel.mesh_queue(&root);
    }

    pub fn queue_meshing(&mut self) {
        self.state = AppState::Meshing; 
        self.set_status(StatusMessage::Info("Iniciando mallado por lotes...".to_string()));
    }
    
    pub fn queue_meshing_failure(&mut self, error: String) {
        self.set_status(StatusMessage::Error(error))
    }



    pub(super) fn open_paraview(&mut self) {
        let out_dir = PathBuf::from(self.current_case_directory.clone());
        match open_paraview(&out_dir) {
            Ok(_) => {
                self.set_status(StatusMessage::Success("ParaView ejecutándose.".to_string()));
            }
            Err(e) => {
                self.set_status(StatusMessage::Error(format!("Error: {}", e)));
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
    
    pub fn check_stl_parsing(&mut self) {
        if self.path_stl.len() != 0 {
            self.load_geometry();
        }
    }

    pub(super) fn load_geometry(&mut self) {
        self.geometry_request += 1;
        self.geometry = GeometryState::Loading;
        
        self.kernel.load_stl_file(&self.path_stl);
    }
    
    pub fn load_stl_failure(&mut self, error: String) {
        self.geometry = GeometryState::Failed(error.clone());
        self.set_status(StatusMessage::Error(error));
    }
    
}

// Runs every frame: reads messages, paints the background, shows the screen of the current stage and the floating windows
impl eframe::App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let rect = ui.max_rect();
        egui::Image::new(egui::include_image!("../../assets/BackgroundGui.jpeg"))
            .fit_to_exact_size(rect.size())
            .maintain_aspect_ratio(false)
            .tint(egui::Color32::from_gray(140))
            .paint_at(ui, rect);

        let main_frame = egui::Frame::NONE
            .inner_margin(25.0)
            .fill(egui::Color32::TRANSPARENT);
        main_frame.show(ui, |ui| {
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
                    AppState::SetupWorkspace => self.setup_workspace_view(ui),
                    AppState::FinishedMeshing => self.save_view(ui),
                });
        });

        if self.show_debug {
            self.debug_window(ui.ctx());
        }

        if self.show_advanced {
            self.advanced_window(ui.ctx());
        }
        
        if self.show_confirmation_popup {
            self.confirmation_popup(ui);
        }

        self.toast(ui.ctx());
        if matches!(self.state, AppState::Processing | AppState::Meshing)
            || matches!(self.geometry, GeometryState::Loading)
        {
            ui.ctx().request_repaint();
        }
    }
}