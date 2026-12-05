use crate::gui::app_configuration::AppConfiguration;
use std::path::PathBuf;
use std::sync::mpsc;

use eframe::egui;

use super::advanced_settings::AdvancedSettings;
use super::parameters::{ParamMode, Parameters, Thickness};
use super::threads::{self, LayerInputs, Message};
use crate::foam::runner::open_paraview;
use crate::foam::runner::stop_meshing;
use crate::gui::threads::MeshOptions;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

// Stage of the app: Configuration (input form), Processing (generating the case files),
// MeshingApproved (asks to run OpenFOAM) and Meshing (OpenFOAM running)
#[derive(PartialEq)]
pub(super) enum AppState {
    Configuration,
    SetupWorkspace,
    Processing,
    MeshingApproved,
    Meshing,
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
    pub(super) current_msg: String,

    // Channel used by the threads to send messages to the GUI
    receptor_message: mpsc::Receiver<Message>,
    emisor_message: mpsc::Sender<Message>,

    pub(super) show_debug: bool,
    pub(super) historial_debug: Vec<String>,
    // Raised when the user presses STOP. The threads check it before each step
    stop_flag: Arc<AtomicBool>,

    pub(super) show_advanced: bool,
    pub(super) advanced: AdvancedSettings,
}

// Creates the app in the Configuration stage with default parameters and an empty channel
/*
impl Default for MyApp {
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
            stop_flag: Arc::new(AtomicBool::new(false)),
            show_advanced: false,
            advanced: AdvancedSettings::default(),
        }
    }
}
*/

// Reads every pending message from the threads and updates the state of the app (once per frame)
impl MyApp {
    pub fn new() -> Self {
        let configuration = AppConfiguration::load_configuration();
        
        let current_case_directory = configuration.get_workspace_directory().join("case_openfoam");
        
        let is_case_ready = threads::case_generated(&current_case_directory);
        
        let initial_state = if configuration.workspace_directory.is_some() {
            AppState::Configuration
        } else {
            AppState::SetupWorkspace
        };
        
        let (emisor, receptor) = mpsc::channel();
        
        Self {
            configuration, 
            current_case_directory: current_case_directory.to_path_buf(), 
            is_case_ready,
            recommended_path: Self::get_recommended_path(),
            state: initial_state,
            receptor_message: receptor,
            emisor_message: emisor,
            path_stl: String::new(),
            parameters: Parameters::default(),
            current_msg: String::new(),
            show_debug: false,
            historial_debug: Vec::new(),
            stop_flag: Arc::new(AtomicBool::new(false)),
            show_advanced: false,
            advanced: AdvancedSettings::default(),
            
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
            self.current_msg = format!("Error: {error}");
            return false;
        }
        
        self.current_case_directory = self.configuration.get_workspace_directory().join("case_openfoam");
        self.is_case_ready = threads::case_generated(&self.current_case_directory);
        
        true
    }
    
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
                Message::Log(line) => {
                    self.historial_debug.push(line);
                }
                Message::Clear => {
                    self.historial_debug.clear();
                }
            }
        }
    }
    
    fn get_manual_inputs(parameters: &Parameters, current_msg: &mut String) -> Option<LayerInputs> {
        if parameters.thickness_value_str.trim().is_empty()
            || parameters.expansion_ratio_str.trim().is_empty()
            || parameters.n_layers_str.trim().is_empty()
        {
            *current_msg =
                "Error: Debes especificar espesor, expansion ratio y número de capas."
                    .to_string();
            return None;
        }
        
        let (initial_thick, final_thick) = match parameters.thickness {
            Thickness::Inicial => (Some(parameters.thickness_value), None),
            Thickness::Final => (None, Some(parameters.thickness_value)),
        };
        
        Some(LayerInputs::Manual {
            initial_thickness: initial_thick,
            final_thickness: final_thick,
            n_layers: parameters.n_layers,
            exp_ratio: parameters.expansion_ratio,
        })
    }
    
    fn get_semi_automatic_inputs(parameters: &Parameters, current_msg: &mut String) -> Option<LayerInputs> {
        if parameters.first_layer_str.trim().is_empty()
            || parameters.reynolds_str.trim().is_empty()
            || parameters.characteristic_length_str.trim().is_empty()
        {
            *current_msg =
                "Error: Debes especificar espesor de primera capa, número de Reynolds y longitud característica."
                    .to_string();
            return None;
        }
        
        Some(LayerInputs::SemiAutomatic {
            reynolds_number: parameters.reynolds,
            initial_layer_thickness: parameters.first_layer,
            boundary_layer_length: parameters.characteristic_length,
        })
    }
    
    fn generate_layer_inputs(parameters: &Parameters, current_msg: &mut String) -> Option<LayerInputs> {
        match parameters.mode {
            ParamMode::Manual => Self::get_manual_inputs(parameters, current_msg),
            ParamMode::SemiAutomatic => Self::get_semi_automatic_inputs(parameters, current_msg),
        }
    }

    // Starts generating the case files from the STL, the layer parameters and the advanced options
    // Shows an error instead if there is no STL or the domain is invalid
    pub(super) fn generate_case(&mut self) {
        if self.path_stl.is_empty() {
            self.current_msg = "Error: Debes seleccionar un archivo STL.".to_string();
            return;
        }

        match self.advanced.domain_bounds() {
            Ok(_) => {}
            Err(e) => {
                self.current_msg = format!("Error: {}", e);
                return;
            }
        };

        let Some(layer_inputs) = Self::generate_layer_inputs(&self.parameters, &mut self.current_msg) else {
            return;
        };
        
        let resultado = threads::start_config(
            self.emisor_message.clone(),
            self.current_case_directory.clone(),
            PathBuf::from(&self.path_stl),
            layer_inputs,
            self.mesh_options(),
        );

        match resultado {
            Ok(()) => {
                self.state = AppState::Processing;
                self.current_msg = "Iniciando...".to_string();
            }
            Err(error) => self.current_msg = error,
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

    // Starts meshing the generated case. Goes to Meshing, or back to Configuration if the thread could not start
    pub(super) fn start_meshing(&mut self) {
        self.stop_flag.store(false, Ordering::SeqCst);
        
        match threads::start_meshing(self.emisor_message.clone(), self.current_case_directory.clone(), self.stop_flag.clone()) {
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

    pub(super) fn start_batch_meshing(&mut self, root: PathBuf) {
        self.stop_flag.store(false, Ordering::SeqCst);
        match threads::start_batch_meshing(
            self.emisor_message.clone(),
            root,
            self.stop_flag.clone(),
        ) {
            Ok(()) => {
                self.state = AppState::Meshing; // bloquea la UI y muestra STOP
                self.current_msg = "Iniciando mallado por lotes...".to_string();
            }
            Err(error) => self.current_msg = error,
        }
    }

    pub(super) fn open_paraview(&mut self) {
        let out_dir = PathBuf::from(self.current_case_directory.clone());
        match open_paraview(&out_dir) {
            Ok(_) => {
                self.current_msg = " ParaView ejecutándose.".to_string();
            }
            Err(mensaje_error) => {
                self.current_msg = format!("Error: {}", mensaje_error);
            }
        }
    }
    // Handles STOP: raises the stop flag first so no new step begins, then kills the running OpenFOAM processes
    pub(super) fn stop_meshing(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        stop_meshing();
        self.current_msg = "Deteniendo procesos...".to_string();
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
                    AppState::SetupWorkspace => self.setup_workspace_view(ui),
                });
        });

        if self.show_debug {
            self.debug_window(ui.ctx());
        }

        if self.show_advanced {
            self.advanced_window(ui.ctx());
        }

        if matches!(self.state, AppState::Processing | AppState::Meshing) {
            ui.ctx().request_repaint();
        }
    }
}
