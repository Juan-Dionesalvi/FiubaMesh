use crate::mesh::LoadReport;
use crate::gui::app::ViewState::Configuration;
use crate::gui::app::ViewState::SetupWorkspace;
use crate::gui::gui_listener::GuiListener;
use crate::kernel::generic_error::GenericError;
use crate::kernel::kernel::KernelState;
use crate::kernel::kernel::Message;
use crate::kernel::kernel::Kernel;
use std::path::Path;
use std::thread;
use crate::gui::app_configuration::AppConfiguration;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;
use crate::foam::runner::clean_processors_directories;
use eframe::egui;

use super::advanced_settings::AdvancedSettings;
use super::parameters::{ParamMode, Parameters};
use crate::foam::runner::open_paraview;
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


pub(super) enum ViewState {
    Configuration,
    SetupWorkspace,
    FinishedMeshing,
}

// Data of the whole window. The views in vistas.rs read it and the methods below change it
pub struct MyApp {
    pub(super) kernel: Arc<Kernel>,
    
    pub(super) configuration: AppConfiguration,
    pub(super) current_case_directory: PathBuf,
    pub(super) is_case_ready: bool,
    pub(super) recommended_path: PathBuf,
    
    pub(super) path_stl: String,
    pub(super) parameters: Parameters,

    pub(super) state: KernelState,
    pub(super) status: StatusMessage,
    pub(super) status_at: Instant,

    // Channel used by the threads to send messages to the GUI
    receiver: mpsc::Receiver<Message>,

    pub(super) show_debug: bool,
    pub(super) history: Vec<String>,
    // Raised when the user presses STOP. The threads check it before each step
    stop_flag: Arc<AtomicBool>,

    pub(super) show_advanced: bool,
    pub(super) advanced: AdvancedSettings,

    pub(super) show_confirmation_popup: bool,

    pub(super) current_view: ViewState,
    
    pub(super) stl_loaded: bool,
}

// Reads every pending message from the threads and updates the state of the app (once per frame)
impl MyApp {
    pub fn new() -> Self {
        let configuration = AppConfiguration::load_configuration();
        
        let current_case_directory = configuration.get_current_case_directory();
        
        let is_case_ready = Self::case_generated(&current_case_directory);
        
        let mut initial_view = Configuration;

        if !configuration.workspace_directory.is_some() {
            initial_view = SetupWorkspace;
        }
        
        let (sender, receiver) = mpsc::channel();
        let listener = GuiListener::new(sender);
        let kernel = Arc::new(Kernel::new(current_case_directory.clone(), configuration.get_openfoam_environment()));
        kernel.suscribe(Arc::new(listener));

        Self {
            kernel,
            configuration: configuration.clone(), 
            current_case_directory: current_case_directory.clone(), 
            is_case_ready,
            recommended_path: Self::get_recommended_path(),
            state: KernelState::Waiting,
            status: StatusMessage::None,
            status_at: Instant::now(),
            receiver,
            path_stl: configuration.get_path_stl(),
            parameters: configuration.get_parameters(),
            show_debug: false,
            history: Vec::new(),
            stop_flag: Arc::new(AtomicBool::new(false)),
            show_advanced: false,
            advanced: configuration.get_advanced_settings(),
            show_confirmation_popup: false,
            current_view: initial_view,
            stl_loaded: false,
        }
    }
    
    // Returns true if a case was already generated in case_directory
    pub(super) fn case_generated(case_directory: &Path) -> bool {
        Path::new(case_directory).join("system").exists()
    }
    
    
    fn get_recommended_path() -> PathBuf {
        let recommended_path = match dirs::document_dir().or_else(dirs::home_dir) {
            Some(path) => path,
            None => ".".into(),
        };
        
        recommended_path.join("FiubaMesh")
    }

    fn process_change_of_state(&mut self, kernel_state: KernelState) {
        self.state = kernel_state.clone();

        match kernel_state {
            KernelState::GeneratingCase => {
                self.update_configuration();
            }
            KernelState::LoadingStl => {
            }
            KernelState::Meshing => {
            }
            _ => {}
        }
    }

    fn process_error(&mut self, error: GenericError) {
        match error {
            GenericError::SystemFailureError(text) => {
                self.set_status(StatusMessage::Error(text));
            }
            GenericError::InvalidConfiguration(text) => {
                self.set_status(StatusMessage::Error(text));
            }
            GenericError::IOError(text) => {
                self.set_status(StatusMessage::Error(text));
            }
            GenericError::InvalidOpenFoamEnviroment(text) => {
                self.set_status(StatusMessage::Error(text));
            }
            GenericError::CommandFailure(text) => {
                self.set_status(StatusMessage::Error(text));
            }
            GenericError::InvalidLog(text) => {
                self.set_status(StatusMessage::Error(text));
            }
            GenericError::InvalidStl(text) => {
                self.set_status(StatusMessage::Error(text));
            }
            _ => {}
        }
    }
    
    fn load_report_lines(load_report: LoadReport) -> Vec<String> {
        let triangles_removed = load_report.degenerate_removed();
        let orientation_corrected = load_report.orientation_fixed();
        let vertex_welded = load_report.welded_with_tolerance();
    
        let orientation_text = if orientation_corrected {
            "Se corrigió la orientación de algunos triángulos"
        } else {
            "No se corrigió la orientación de ningún triángulo"
        };
    
        vec![
            format!("Se soldaron {} vértices", vertex_welded),
            format!(
                "Se eliminaron {} triángulos durante la soldadura",
                triangles_removed
            ),
            orientation_text.to_string(),
        ]
    }
    
    fn process_messages(&mut self, message: Message) {
        match message {
            Message::Command(command) => {
                self.history.push(format!("$ {}", command));
            }
            Message::Progress(text) => {
                self.set_status(StatusMessage::Info(text));
            }
            Message::StateUpdated(kernel_state) => {
                self.process_change_of_state(kernel_state);
            }
            Message::Error(error) => {
                self.process_error(error);
            }
            Message::Log(line) => {
                self.history.push(line);
            }
            Message::Clear => {
                self.history.clear();
            }
            Message::Stopped => {
                let _ = clean_processors_directories(&self.current_case_directory);
                
                self.set_status(StatusMessage::Info(
                    "Proceso cancelado por el usuario. Archivos guardados.".to_string(),
                ));
            }
            Message::StlLoaded(report) => {
                self.history.push("--- Reporte de carga del STL ---".to_string());
                
                for line in Self::load_report_lines(report) {
                    self.history.push(line);
                }
                
                self.stl_loaded = true;    
            }
            Message::MeshingSuccess => {
                self.current_view = ViewState::FinishedMeshing;
            }
            Message::CaseGenerationSuccess => {
                self.set_status(StatusMessage::Success(
                    "Archivos de caso generados con éxito.".to_string(),
                ));
            }
        }
    }

    fn spawn_kernel_task<F>(&self, task: F)
    where
        F: FnOnce(&Kernel) + Send + 'static,
    {
        let kernel = Arc::clone(&self.kernel);
        thread::spawn(move || {
            task(&kernel);
        });
    }

    // Starts generating the case files from the STL, the layer parameters and the advanced options
    // Shows an error instead if there is no STL or the domain is invalid
    pub(super) fn generate_case(&mut self) {
        if self.current_case_directory.join("system").is_dir() ||
            self.current_case_directory.join("constant").is_dir() 
        {
            self.show_confirmation_popup = true;
            return;
        }
        
        match self.parameters.mode {
            ParamMode::Manual => {
                if let Some(inputs) = self.parameters.to_kernel_manual_params().ok() {
                    let advanced_params = self.advanced.to_kernel_advanced_params();
                    self.spawn_kernel_task(move |kernel| {
                        kernel.generate_case_manually(inputs, advanced_params);
                    });
                }
            },
            ParamMode::SemiAutomatic => {
                if let Some(inputs) = self.parameters.to_kernel_semi_automatic_params().ok() {
                    let advanced_params = self.advanced.to_kernel_advanced_params();
                    self.spawn_kernel_task(move |kernel| {
                        kernel.generate_case_semi_automatically(inputs, advanced_params);
                    });
                }
            },
        }
    }    
    
    pub fn update_configuration(&mut self) {
        self.configuration.parameters = Some(self.parameters.clone());
        self.configuration.path_stl = Some(self.path_stl.clone());
        self.configuration.current_case_directory = Some(self.current_case_directory.clone());
        
        if let Err(error) = self.configuration.save_configuration() {
            self.set_status(StatusMessage::Error(format!("No fue posible almacenar la configuración del programa: {error}")));
        }
    }


    pub(super) fn start_meshing_in_current_case_directory(&mut self) {
        self.stop_flag.store(false, Ordering::SeqCst);


        self.spawn_kernel_task(move |kernel| {
            kernel.mesh_case_openfoam();
        });
    }

    pub(super) fn start_batch_meshing(&mut self, root: PathBuf) {
        self.stop_flag.store(false, Ordering::SeqCst);
        
        self.spawn_kernel_task(move |kernel| {
            kernel.mesh_queue(&root);
        });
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
        self.kernel.stop_instruction();
        self.set_status(StatusMessage::Info("Deteniendo procesos...".to_string()));
    }

    pub(super) fn set_status(&mut self, status: StatusMessage) {
        self.status = status;
        self.status_at = Instant::now();
    }
    
    pub fn check_stl_parsing(&mut self) {
        if self.path_stl.len() == 0 {
            return;
        }
        let path = self.path_stl.clone();
        self.spawn_kernel_task(move |kernel| {
            kernel.load_stl_file(&path);
        });
    }
    
    pub fn try_to_update_current_case_directory(&mut self, new_directory: PathBuf) {
        let previous_value = std::mem::replace(&mut self.configuration.current_case_directory, Some(new_directory.clone()));
        
        if let Err(error) = self.configuration.save_configuration() {
            self.configuration.current_case_directory = previous_value;
            self.set_status(StatusMessage::Error(format!("No fue posible actualizar la carpeta de caso: {}", error)));
        }
        
        self.current_case_directory = new_directory.clone();
        self.kernel.set_case_directory(new_directory);
        self.set_status(StatusMessage::Success("Carpeta de caso actualizada correctamente.".to_string()));
    }
    
    
    pub fn try_to_update_openfoam_environment(&mut self, new_directory: PathBuf) {
        let previous_value = std::mem::replace(&mut self.configuration.openfoam_environment, Some(new_directory.clone()));
        
        if let Err(error) = self.configuration.save_configuration() {
            self.configuration.openfoam_environment = previous_value;
            self.set_status(StatusMessage::Error(format!("No fue posible actualizar el entorno de OpenFOAM: {error}")));
        }
        
        self.kernel.set_openfoam_environment(new_directory);
        
        self.set_status(StatusMessage::Success("Entorno de OpenFOAM actualizado correctamente.".to_string()));
    }
    
    
    pub fn try_to_update_workspace_directory(&mut self, new_directory: PathBuf) {
        let previous_value = std::mem::replace(&mut self.configuration.workspace_directory, Some(new_directory));
        
        if let Err(error) = self.configuration.save_configuration() {
            self.configuration.workspace_directory = previous_value;
            self.set_status(StatusMessage::Error(format!("No fue posible actualizar la carpeta de trabajo: {error}")));
        }
        
        self.set_status(StatusMessage::Success("Carpeta de trabajo actualizada correctamente.".to_string()));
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
                .show(ui, |ui| match self.current_view {
                    ViewState::Configuration => { self.configuration_view(ui) }
                    ViewState::SetupWorkspace => self.setup_workspace_view(ui),
                    ViewState::FinishedMeshing => self.save_view(ui),
                });
        });

        match self.receiver.try_recv() {
            Ok(message) => self.process_messages(message),
            Err(_) => {}
        }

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
        if matches!(self.state, KernelState::LoadingStl | KernelState::Meshing)
        {
            ui.ctx().request_repaint();
        }
    }
}