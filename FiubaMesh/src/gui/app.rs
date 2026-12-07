use std::fs;
use crate::gui::app_configuration::AppConfiguration;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Instant;
use crate::foam::runner::clean_processors_directories;

use eframe::egui;

use super::advanced_settings::AdvancedSettings;
use super::parameters::{ParamMode, Parameters, Thickness};
use super::threads::{self, LayerInputs, Message, LoadedStl};
use crate::foam::runner::open_paraview;
use crate::foam::runner::stop_meshing;
use crate::gui::threads::MeshOptions;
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
    pub(super) configuration: AppConfiguration,
    pub(super) current_case_directory: PathBuf,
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

    pub(super) geometry: GeometryState,
    geometry_request: u64,
}

// Reads every pending message from the threads and updates the state of the app (once per frame)
impl MyApp {
    pub fn new() -> Self {
        let configuration = AppConfiguration::load_configuration();
        
        let current_case_directory = configuration.get_last_case_directory();
        
        let is_case_ready = threads::case_generated(&current_case_directory);
        
        let initial_state = if configuration.workspace_directory.is_some() {
            AppState::Configuration
        } else {
            AppState::SetupWorkspace
        };
        
        let (sender, receiver) = mpsc::channel();
        
        Self {
            configuration: configuration.clone(), 
            current_case_directory: current_case_directory.to_path_buf(), 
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
            geometry: GeometryState::None,
            geometry_request: 0,
        }
    }
    
    fn get_recommended_path() -> PathBuf {
        let recommended_path = match dirs::document_dir().or_else(dirs::home_dir) {
            Some(path) => path,
            None => ".".into(),
        };
        
        recommended_path.join("FiubaMesh")
    }
    
    pub(super) fn set_workspace_directory(&mut self, directory: PathBuf) -> bool {
        let previous = self.configuration.workspace_directory.replace(directory);
        
        if let Err(error) = self.configuration.save_configuration() {
            self.configuration.workspace_directory = previous;
            self.set_status(StatusMessage::Error(format!("Error: {error}")));
            
            return false;
        }
        
        self.current_case_directory = self.configuration.get_workspace_directory().join("case_openfoam");
        self.is_case_ready = threads::case_generated(&self.current_case_directory);
        
        true
    }
    
    fn process_messages(&mut self) {
        while let Ok(message) = self.receiver.try_recv() {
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
    }
    
    fn get_manual_inputs(&mut self) -> Option<LayerInputs> {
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
        
        let (initial_thick, final_thick) = match self.parameters.thickness {
            Thickness::Inicial => (Some(self.parameters.thickness_value), None),
            Thickness::Final => (None, Some(self.parameters.thickness_value)),
        };
        
        Some(LayerInputs::Manual {
            initial_thickness: initial_thick,
            final_thickness: final_thick,
            n_layers: self.parameters.n_layers,
            exp_ratio: self.parameters.expansion_ratio,
        })
    }
    
    fn get_semi_automatic_inputs(&mut self) -> Option<LayerInputs> {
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
        
        Some(LayerInputs::SemiAutomatic {
            reynolds_number: self.parameters.reynolds,
            initial_layer_thickness: self.parameters.first_layer,
            boundary_layer_length: self.parameters.characteristic_length,
        })
    }
    
    fn generate_layer_inputs(&mut self) -> Option<LayerInputs> {
        match self.parameters.mode {
            ParamMode::Manual => self.get_manual_inputs(),
            ParamMode::SemiAutomatic => self.get_semi_automatic_inputs(),
        }
    }
    
    fn get_max_case_number(workspace_directory: PathBuf) -> std::option::Option<u32> {
        let entries = match fs::read_dir(workspace_directory) {
            Ok(result) => result,
            Err(_) => return None,
        };
        
        let prefix = "case_openfoam_";
        
        entries.filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_dir())
            .filter_map(|entry| {
                let file_name = entry.file_name();
                let name = file_name.to_str()?;
                
                name.strip_prefix(prefix)?.parse::<u32>().ok()
            }).max()
    }
    
    pub(super) fn update_current_case_directory(&mut self) {
        if !self.advanced.overwrite_cases {
            let workspace_directory = self.configuration.get_workspace_directory();
            
            let max_case_number = Self::get_max_case_number(workspace_directory.clone());
            
            let workspace = workspace_directory.display().to_string();
            
            self.current_case_directory = match max_case_number {
                Some(number) => PathBuf::from(format!("{workspace}/case_openfoam_{:02}", (number + 1))),
                None => PathBuf::from(format!("{workspace}/case_openfoam_00")),
            };
        }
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

        let Some(layer_inputs) = self.generate_layer_inputs() else {
            return;
        };
        self.update_current_case_directory();
        
        let result = threads::start_config(
            self.current_case_directory.clone(),
            self.sender.clone(),
            PathBuf::from(&self.path_stl),
            loaded,
            layer_inputs,
            self.mesh_options(),
        );

        match result {
            Ok(()) => {
                self.configuration.parameters = Some(self.parameters.clone());
                self.configuration.path_stl = Some(self.path_stl.clone());
                self.configuration.last_case_directory = Some(self.current_case_directory.clone());
                
                let _ = self.configuration.save_configuration();
                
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
            tbl_coverage: a.tbl_coverage,
        }
    }

    fn is_valid_case(case_directory: &Path) -> bool {
        let system = case_directory.join("system");
        ["controlDict", "blockMeshDict", "snappyHexMeshDict"]
            .iter()
            .all(|name| system.join(name).is_file())
    }

    fn set_invalid_case_status(&mut self, case_directory: &Path) {
        self.set_status(StatusMessage::Error(format!(
            "Error: '{}' no parece un caso de OpenFOAM válido (faltan archivos en 'system').",
            case_directory.display()
        )));
    }

    pub(super) fn start_meshing_in_current_case_directory(&mut self) {
        self.start_meshing_in_directory(self.current_case_directory.clone());
    }


    // Starts meshing the generated case. Goes to Meshing, or back to Configuration if the thread could not start
    pub(super) fn start_meshing_in_directory(&mut self, case_directory: PathBuf) {
        if !Self::is_valid_case(&case_directory) {
            self.set_invalid_case_status(&case_directory);
            return
        }

        self.stop_flag.store(false, Ordering::SeqCst);


        match threads::start_meshing(self.sender.clone(), case_directory, self.stop_flag.clone()) {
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
            self.sender.clone(),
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
        let result = threads::start_stl_load(
            self.sender.clone(),
            self.geometry_request,
            PathBuf::from(&self.path_stl),
        );
        if let Err(e) = result {
            self.geometry = GeometryState::Failed(e.clone());
            self.set_status(StatusMessage::Error(e));
        }
    }
}

// Runs every frame: reads messages, paints the background, shows the screen of the current stage and the floating windows
impl eframe::App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.process_messages();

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

        self.toast(ui.ctx());
        if matches!(self.state, AppState::Processing | AppState::Meshing)
            || matches!(self.geometry, GeometryState::Loading)
        {
            ui.ctx().request_repaint();
        }
    }
}