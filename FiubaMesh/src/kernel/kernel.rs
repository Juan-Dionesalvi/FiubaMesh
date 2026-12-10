use crate::mesh::LoadReport;
use crate::kernel::kernel_listener::KernelListener;
use crate::kernel::generic_error::GenericError::{self};
use crate::kernel::threads::GeometrySlot;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};


pub struct Kernel {
    case_directory: PathBuf,
    openfoam_environment: PathBuf,

    pub(super) runtime: Arc<Mutex<KernelRuntime>>,

    geometry: Arc<Mutex<GeometrySlot>>,

    pub(super) listener: Option<Arc<dyn KernelListener>>
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KernelState {
    Waiting = 0,
    LoadingStl,
    GeneratingCase,
    Meshing,
}

pub struct KernelRuntime {
    pub state: KernelState,

    pub pid: u32,
    pub stop_requested: bool,
}

impl KernelRuntime {
    pub fn new() -> Self {
        Self { state: KernelState::Waiting, pid: 0, stop_requested: false }
    }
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
    // Status text shown in the window
    Progress(String),
    // OpenFOAM command being run (debug console, shown after a "$")
    Command(String),
    // Something failed, with the reason
    Error(GenericError),
    // Plain line for the debug console
    Log(String),
    // Clears the history
    Clear,
    // Process interrupted by user
    Stopped,
    // The STL finished loading. `request` identifies which load it answers
    
    StlLoaded(LoadReport),

    StateUpdated(KernelState),

    MeshingSuccess,

    CaseGenerationSuccess
}



impl Kernel {
    pub fn new(case_directory: PathBuf, openfoam_environment: PathBuf) -> Kernel {
        Kernel {
            case_directory,
            openfoam_environment,

            runtime: Arc::new(Mutex::new(KernelRuntime::new())),
            geometry: Arc::new(Mutex::new(GeometrySlot::new())),
            listener: None,
        }
    }

    pub fn suscribe(&mut self, listener: Arc<dyn KernelListener>) {
        self.listener = Some(listener);
    }


    pub fn load_stl_file(&self, stl_path: &str) {
        self.spawn_stl_load(
            PathBuf::from(stl_path),
            Arc::clone(&self.geometry));
    }


    pub fn generate_case_manually(
        &self, 
        manual_params: ManualParams,
        advanced_params: AdvancedParams,
    ) { 
        self.spawn_generate_case_manually(
            Arc::clone(&self.geometry), self.case_directory.clone(),
            manual_params, advanced_params);
    }

    pub fn generate_case_semi_automatically(
        &self, 
        semi_automatic_params: SemiAutomaticParams,
        advanced_params: AdvancedParams,
    ) {
        self.spawn_generate_case_semi_automatically(
            Arc::clone(&self.geometry), 
            self.case_directory.clone(), 
            semi_automatic_params, advanced_params);
    }


    pub fn mesh_case_openfoam(&self) {
        self.spawn_mesh_case_openfoam(
            self.case_directory.clone(),
            self.openfoam_environment.clone());
    }

    pub fn mesh_queue(&self, configurations_dir: &Path) {

    }

    
    pub fn open_paraview(&self) {
        self.spawn_open_paraview(self.case_directory.clone());
    }
    
    pub fn set_case_directory(&mut self, new_directory: PathBuf) {
        self.case_directory = new_directory;
    }
    
    pub fn set_openfoam_environment(&mut self, new_directory: PathBuf) {
        self.openfoam_environment = new_directory;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::thread;
    use std::time::Duration;
    
    #[test]
    fn test_se_puede_mallar() {
        let kernel = Kernel::new(PathBuf::from("/home/juan-dionesalvi/Documents/FiubaMesh/case_openfoam/"), PathBuf::from("/opt/openfoam14/etc/bashrc"));
        kernel.load_stl_file("/home/juan-dionesalvi/Documents/UBA/2026-2C/Taller/262C-Rusteze/FiubaMesh/helice.stl");
        thread::sleep(Duration::from_secs(30));
        
        let manual_params = ManualParams { 
            initial_layer_thickness: None, 
            final_layer_thickness: Some(0.00005), 
            n_layers: 5, 
            expansion_ratio: 1.2 
        };
        let advanced_params = AdvancedParams { 
            tbl_coverage: None, 
            max_global_cells_given: Some(20000), 
            n_cpus: 2, 
            high_quality_mesh: false, 
            min_cells_at_bbox_axis: None, 
            base_cell_size: None, 
            refined_cell_size: None, 
            domain: None 
        };
        kernel.generate_case_manually(manual_params, advanced_params);
        thread::sleep(Duration::from_secs(5));
    
        kernel.mesh_case_openfoam();
        thread::sleep(Duration::from_secs(40));
    }
}