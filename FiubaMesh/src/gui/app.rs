use crate::core::generic_error::GenericError;
use crate::core::kernel::Kernel;
use crate::core::kernel::KernelState;
use crate::core::kernel::Message;
use crate::gui::app_configuration::AppConfiguration;
use crate::gui::gui_listener::GuiListener;
use eframe::egui;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

use super::advanced_settings::AdvancedSettings;
use super::parameters::{ParamMode, Parameters};
use std::sync::Arc;

pub enum StatusMessage {
    None,
    Info(String),
    Success(String),
    Error(String),
}

// Data of the whole window. The views in vistas.rs read it and the methods below change it
pub struct MyApp {
    pub(super) kernel: Arc<Kernel>,

    pub(super) configuration: AppConfiguration,

    pub(super) parameters: Parameters,

    pub(super) status: StatusMessage,
    pub(super) status_at: Instant,

    receiver: mpsc::Receiver<Message>,

    pub(super) show_debug: bool,
    pub(super) history: Vec<String>,

    pub(super) show_advanced: bool,
    pub(super) advanced: AdvancedSettings,

    pub(super) show_confirmation_popup: bool,

    pub(super) is_in_setup: bool,
    pub(super) is_stl_loaded: bool,
}

// Reads every pending message from the threads and updates the state of the app (once per frame)
impl MyApp {
    pub fn new() -> Self {
        let configuration = AppConfiguration::load_configuration();

        let current_case_directory = configuration.get_case_directory();

        let mut is_in_setup = true;

        if configuration.workspace_directory.is_some() {
            is_in_setup = false;
        }

        let (sender, receiver) = mpsc::channel();
        let listener = GuiListener::new(sender);

        let kernel = Arc::new(Kernel::new(
            current_case_directory.clone(),
            configuration.get_openfoam_environment(),
            Some(Arc::new(listener)),
        ));

        Self {
            kernel,
            configuration: configuration.clone(),
            status: StatusMessage::None,
            status_at: Instant::now(),
            receiver,
            parameters: configuration.get_parameters(),
            show_debug: false,
            history: Vec::new(),
            show_advanced: false,
            advanced: configuration.get_advanced_settings(),
            show_confirmation_popup: false,
            is_in_setup,
            is_stl_loaded: false,
        }
    }

    // Returns true if the system_dir contains the openFoam dicts
    fn is_valid_system_dir(system_dir: &Path) -> bool {
        let required_system_dicts = [
            "blockMeshDict",
            "controlDict",
            "snappyHexMeshDict",
            "surfaceFeaturesDict",
            "meshQualityDict"
        ];

        for dict_name in required_system_dicts {
            let dict_path = system_dir.join(dict_name);
            if !dict_path.is_file() {
                return false;
            }
        }
        true
    }
    
    // Returns true if a case was already generated in case_directory
    pub(super) fn case_generated(case_directory: &Path) -> bool {
        let system_dir = case_directory.join("system");
        let constant_dir = case_directory.join("constant");

        if !system_dir.is_dir() || !constant_dir.is_dir() {
            return false;
        }

        if !Self::is_valid_system_dir(&system_dir) {
            return false
        }

        constant_dir.join("triSurface").is_dir()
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
            GenericError::InvalidStl(text) => {
                self.set_status(StatusMessage::Error(text));
            }
            _ => {}
        }
    }

    fn process_messages(&mut self, message: Message) {
        match message {
            Message::Command(command) => {
                self.history.push(format!("$ {}", command));
            }
            Message::StateUpdated(_kernel_state) => {
                // CHAU CHAU
            }
            Message::Error(error) => {
                self.process_error(error);
            }
            Message::Log(log_info) => {
                self.history.push(log_info);
            }
            Message::StlLoaded(report) => {
                self.history
                    .push("--- Reporte de carga del STL ---".to_string());

                for line in report {
                    self.history.push(line);
                }

                self.is_stl_loaded = true;
            }
            Message::MeshingSuccess => {
                self.set_status(StatusMessage::Success(
                    "El mallado finalizó con éxito".to_string(),
                ));
            }
            Message::MeshingQueueSuccess => {
                self.set_status(StatusMessage::Success(
                    "Mallado en cola finalizado con éxito".to_string(),
                ));
            }
            Message::CaseGenerationSuccess => {
                self.set_status(StatusMessage::Success(
                    "Archivos de caso generados con éxito.".to_string(),
                ));
            }
            Message::Stopped => {
                self.set_status(StatusMessage::Info(
                    "Mallado detenido por el usuario.".to_string(),
                ));
            }
            Message::OpeningParaview => {
                self.set_status(StatusMessage::Info("Abriendo ParaView...".to_string()));
            }
        }
    }

    fn spawn_kernel_task<F>(&mut self, task: F)
    where
        F: FnOnce(&Kernel) + Send + 'static,
    {
        let kernel = Arc::clone(&self.kernel);

        let spawned = thread::Builder::new()
            .name("kernel-task".into())
            .spawn(move || {
                task(&kernel);
            });

        match spawned {
            Ok(_) => {}
            Err(error) => {
                self.set_status(StatusMessage::Error(format!(
                    "No se pudo iniciar el proceso: {error}"
                )));
            }
        }
    }

    fn generate_case_manually(&mut self) {
        match self.parameters.to_kernel_manual_params() {
            Ok(inputs) => {
                let advanced_params = self.advanced.to_kernel_advanced_params();

                self.spawn_kernel_task(move |kernel| {
                    let _ = kernel.generate_case_manually(inputs, advanced_params);
                });
            }
            Err(error) => {
                self.set_status(StatusMessage::Error(format!(
                    "No fue posible generar el caso: {error}"
                )));
            }
        }
    }

    fn generate_case_semi_automatically(&mut self) {
        match self.parameters.to_kernel_semi_automatic_params() {
            Ok(inputs) => {
                let advanced_params = self.advanced.to_kernel_advanced_params();

                self.spawn_kernel_task(move |kernel| {
                    let _ = kernel.generate_case_semi_automatically(inputs, advanced_params);
                });
            }
            Err(error) => {
                self.set_status(StatusMessage::Error(format!(
                    "No fue posible generar el caso: {error}"
                )));
            }
        }
    }

    // Starts generating the case files from the STL, the layer parameters and the advanced options
    // Shows an error instead if there is no STL or the domain is invalid
    pub(super) fn generate_case(&mut self) {
        match self.parameters.mode {
            ParamMode::Manual => {
                self.generate_case_manually();
            }
            ParamMode::SemiAutomatic => {
                self.generate_case_semi_automatically();
            }
        }
    }

    pub(super) fn start_meshing_in_current_case_directory(&mut self) {
        self.spawn_kernel_task(move |kernel| {
            let _ = kernel.mesh_case_openfoam();
        });
    }

    pub(super) fn is_cases_directory(configurations_dir: &PathBuf) -> bool {
        let dir_entry = match fs::read_dir(configurations_dir) {
            Ok(dir_entry) => dir_entry,
            Err(_) => {return false;},
        };

        for entry in dir_entry {
            match entry {
                Ok(entry) => {
                    if Self::case_generated(entry.path().as_path()) {
                        return true
                    }
                },
                Err(_) => {
                    continue;
                }
            };
        };

        false
    }

    pub(super) fn start_batch_meshing(&mut self, root: PathBuf) {
        if Self::is_cases_directory(&root) {
            self.spawn_kernel_task(move |kernel| {
                let _ = kernel.mesh_queue(&root);
            });
        } else {
            self.set_status(StatusMessage::Error("La carpeta de casos es inválida".to_string()));
        }

    }

    pub(super) fn open_paraview(&mut self) {
        self.set_status(StatusMessage::Info("Buscando paraview...".to_string()));
        self.spawn_kernel_task(move |kernel| {
            let _ = kernel.open_paraview();
        });
    }

    // Handles STOP: raises the stop flag first so no new step begins, then kills the running OpenFOAM processes
    pub(super) fn stop_meshing(&mut self) {
        self.kernel.stop();
        self.set_status(StatusMessage::Info("Deteniendo procesos...".to_string()));
    }

    pub(super) fn set_status(&mut self, status: StatusMessage) {
        self.status = status;
        self.status_at = Instant::now();
    }
    
    pub(super) fn set_case_directory(&mut self, new_directory: PathBuf) {
        self.configuration.case_directory = Some(new_directory.clone());
        self.kernel.set_case_directory(new_directory);
    }

    pub(super) fn set_openfoam_environment(&mut self, new_directory: PathBuf) {
        self.configuration.openfoam_environment = Some(new_directory.clone());
        self.kernel.set_openfoam_environment(new_directory);
    }

    pub fn check_stl_parsing(&mut self) {
        if self.configuration.get_stl_path().is_empty() {
            return;
        }

        let path = PathBuf::from(self.configuration.get_stl_path().clone());
        self.spawn_kernel_task(move |kernel| {
            let _ = kernel.load_stl_file(path);
        });
    }
}

// Runs every frame: reads messages, paints the background, shows the screen of the current stage and the floating windows
impl eframe::App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Some(zoom) = self.configuration.has_stored_zoom() {
            ui.ctx().set_zoom_factor(zoom);
        }
        
        while let Ok(message) = self.receiver.try_recv() {
            self.process_messages(message);
        }

        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);

        let bg_image = egui::Image::new(egui::include_image!("../../assets/BackgroundGui.jpeg"))
            .tint(egui::Color32::from_gray(200));
            
        if let Some(original_size) = bg_image.load_and_calc_size(ui, rect.size()) {
            let aspect_ratio = original_size.x / original_size.y;
            let target_height = rect.height();
            let target_width = target_height * aspect_ratio;

            let image_rect = egui::Rect::from_min_size(
                egui::pos2(rect.right() - target_width, rect.top()),
                egui::vec2(target_width, target_height),
            );

            bg_image.paint_at(ui, image_rect);
        }

        let main_frame = egui::Frame::NONE
            .inner_margin(25.0)
            .fill(egui::Color32::TRANSPARENT);
        main_frame.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.style_mut().spacing.item_spacing = egui::vec2(10.0, 15.0);
            ui.style_mut().spacing.button_padding = egui::vec2(15.0, 8.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if self.is_in_setup {
                        self.setup_workspace_view(ui)
                    } else {
                        self.configuration_view(ui)
                    }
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
        
        if matches!(
            self.kernel.get_state(),
            KernelState::LoadingStl | KernelState::GeneratingCase | KernelState::Meshing
        ) {
            ui.ctx().request_repaint();
        }
    }

    fn on_exit(&mut self) {
        if self.kernel.get_state() == KernelState::Meshing {
            self.kernel.stop();
        }
        
        self.configuration.parameters = Some(self.parameters.clone());
        let _ = self.configuration.save_configuration();
    }
}
