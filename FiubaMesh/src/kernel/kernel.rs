use crate::foam_executor::runner::{self, open_paraview};
use crate::kernel::kernel_listener::KernelListener;
use crate::kernel::generic_error::GenericError;

use std::sync::atomic::{AtomicBool, Ordering};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[path = "kernel_internals.rs"]
mod internals;
use internals::{lock, LoadedStl};


pub struct Kernel {
    case_directory: Mutex<PathBuf>,
    openfoam_environment: Mutex<PathBuf>,

    state: Arc<Mutex<KernelState>>,
    loaded: Mutex<Option<Arc<LoadedStl>>>,

    listener: Option<Arc<dyn KernelListener>>,
    
    stop_flag: Arc<AtomicBool>,
    running_pid: Arc<Mutex<Option<u32>>>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KernelState {
    Waiting,
    LoadingStl,
    GeneratingCase,
    Meshing,
}

pub struct ManualParams {
    pub initial_layer_thickness: Option<f64>, 
    pub final_layer_thickness: Option<f64>, 
    pub n_layers: usize, 
    pub expansion_ratio: f64,
}
pub struct SemiAutomaticParams {
    pub initial_layer_thickness: f64, 
    pub reynolds_number: f64,
    pub characteristic_length: f64,
}
pub struct AdvancedParams {
    pub tbl_coverage: Option<f64>,
    pub max_global_cells_given: Option<usize>, 
    pub n_cpus: usize, 
    pub high_quality_mesh: bool, 
    pub min_cells_at_bbox_axis: Option<usize>, 
    pub base_cell_size: Option<f64>, 
    pub refined_cell_size: Option<f64>, 
    pub domain: Option<[[f64; 3]; 2]>    
}

// Messages sent from the worker threads to the GUI (handled in MyApp::process_messages)
#[derive(Debug)]
pub enum Message {
    StlLoaded(Vec<String>),
    
    CaseGenerationSuccess,
    
    // OpenFOAM command being run (debug console, shown after a "$")
    Command(String),

    MeshingSuccess,
    
    // Plain line for the debug console
    Log(String),
    
    MeshingQueueSuccess,
    
    OpeningParaview,
    
    StateUpdated(KernelState),

    Stopped,
    
    // Something failed, with the reason
    Error(GenericError),
}


impl Kernel {
    pub fn new(case_directory: PathBuf, openfoam_environment: PathBuf, listener: Option<Arc<dyn KernelListener>>) -> Kernel {
        Kernel {
            case_directory: Mutex::new(case_directory),
            openfoam_environment: Mutex::new(openfoam_environment),
            state: Arc::new(Mutex::new(KernelState::Waiting)),
            loaded: Mutex::new(None),
            listener,
            stop_flag: Arc::new(AtomicBool::new(false)),
            running_pid: Arc::new(Mutex::new(None)),
        }
    }

    pub fn load_stl_file(&self, stl_path: PathBuf) -> Result<Vec<String>, GenericError> {
        let _guard = self.begin(KernelState::LoadingStl)?;

        match self.load_stl_blocking(&stl_path) {
            Ok((surface_mesh, report, load_report)) => {
                *lock(&self.loaded) = Some(Arc::new(LoadedStl { stl_path, surface_mesh, report }));

                let report_lines = self.load_report_lines(load_report);
                self.notify(Message::StlLoaded(report_lines.clone()));
                Ok(report_lines)
            }
            Err(e) => {
                *lock(&self.loaded) = None;
                self.notify(Message::Error(e.clone()));
                Err(e)
            }
        }
    }

    pub fn generate_case_manually(
        &self,
        manual_params: ManualParams,
        advanced_params: AdvancedParams,
    ) -> Result<(), GenericError> {
        let _guard = self.begin(KernelState::GeneratingCase)?;
        let case_directory = lock(&self.case_directory).clone();
        
        let loaded = self.get_loaded_stl()?;

        let params = match self.get_mesher_params_with_manual_inputs(&manual_params, &advanced_params, &loaded) {
            Ok(p) => p,
            Err(error) => {
                self.notify(Message::Error(error.clone()));
                return Err(error);
            }
        };

        if let Err(error) = Self::clean_current_case_directory(case_directory.clone()) {
            let error = GenericError::IOError(format!("No fue posible limpiar la carpeta de caso: {error}"));
            self.notify(Message::Error(error.clone()));
            return Err(error);
        }

        let result = self.write_case_from_slot(&params, advanced_params.n_cpus, &loaded);

        match result {
            Ok(()) => {
                self.notify(Message::CaseGenerationSuccess);
                Ok(())
            }
            Err(error) => {
                self.notify(Message::Error(error.clone()));
                Err(error)
            }
        }
    }

    pub fn generate_case_semi_automatically(
        &self,
        semi_automatic_params: SemiAutomaticParams,
        advanced_params: AdvancedParams,
    ) -> Result<(), GenericError> {
        let _guard = self.begin(KernelState::GeneratingCase)?;
        let case_directory = lock(&self.case_directory).clone();

        let loaded = self.get_loaded_stl()?;

        let params = match self.get_mesher_params_with_semi_automatic_inputs(&semi_automatic_params, &advanced_params, &loaded) {
            Ok(p) => p,
            Err(error) => {
                self.notify(Message::Error(error.clone()));
                return Err(error);
            }
        };

        if let Err(error) = Self::clean_current_case_directory(case_directory) {
            let error = GenericError::IOError(format!("No fue posible limpiar la carpeta de caso: {error}"));
            self.notify(Message::Error(error.clone()));
            return Err(error);
        }

        match self.write_case_from_slot(&params, advanced_params.n_cpus, &loaded) {
            Ok(()) => {
                self.notify(Message::CaseGenerationSuccess);
                Ok(())
            }
            Err(error) => {
                self.notify(Message::Error(error.clone()));
                Err(error)
            }
        }
    }

    pub fn mesh_case_openfoam(&self) -> Result<(), GenericError> {
        let case_directory = lock(&self.case_directory).clone();
        let openfoam_environment = lock(&self.openfoam_environment).clone();
        let _guard = self.begin(KernelState::Meshing)?;

        self.stop_flag.store(false, Ordering::SeqCst);

        match self.mesh_single_case(case_directory.as_path(), openfoam_environment.as_path()) {
            Ok(()) => {
                self.notify(Message::MeshingSuccess);
                Ok(())
            }
            Err(GenericError::Stopped) => {
                self.notify(Message::Stopped);
                Err(GenericError::Stopped)
            }
            Err(error) => {
                self.notify(Message::Error(error.clone()));
                Err(error)
            }
        }
    }

    pub fn mesh_queue(&self, configurations_dir: &Path) -> Result<(), GenericError> {
        let openfoam_environment = lock(&self.openfoam_environment).clone();
        let _guard = self.begin(KernelState::Meshing)?;
        
        self.stop_flag.store(false, Ordering::SeqCst);

        let (succeeded, failed) = match self.process_directories(configurations_dir, &openfoam_environment) {
            Ok(counts) => counts,
            Err(e) => {
                let error = GenericError::IOError(e.to_string());
                self.notify(Message::Error(error.clone()));
                return Err(error);
            }
        };

        if self.stop_flag.load(Ordering::SeqCst) {
            self.notify(Message::Stopped);
            return Err(GenericError::Stopped);
        }

        self.notify(Message::Log(format!(
            "Cola de mallado terminada: {} exitosos, {} fallidos",
            succeeded, failed
        )));
        self.notify(Message::MeshingQueueSuccess);
        Ok(())
    }

    pub fn open_paraview(&self) -> Result<(), GenericError> {
        let case_directory = lock(&self.case_directory).clone();

        if let Err(error) = open_paraview(case_directory.as_path()) {
            let error = GenericError::IOError(error.to_string());
            self.notify(Message::Error(error.clone()));
            return Err(error);
        }

        self.notify(Message::OpeningParaview);
        Ok(())
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        
        if let Some(pid) = *lock(&self.running_pid) {
            let running_pid = Arc::clone(&self.running_pid);
            std::thread::spawn(move || {
                runner::kill_process_group(pid);
                std::thread::sleep(std::time::Duration::from_secs(2));
                if *lock(&running_pid) == Some(pid) {
                    runner::force_kill_process_group(pid);
                }
            });
        }
    }

    pub fn set_case_directory(&self, new_directory: PathBuf) {
        *lock(&self.case_directory) = new_directory;
    }

    pub fn set_openfoam_environment(&self, new_directory: PathBuf) {
        *lock(&self.openfoam_environment) = new_directory;
    }
}
