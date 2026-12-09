use crate::kernel::kernel_listener::KernelListener;
use crate::mesh::SurfaceMesh;
use crate::analysis::geometry_report::GeometryReport;
use crate::kernel::generic_error::GenericError::{self, InvalidTransitionError};
use crate::kernel::threads::GeometrySlot;

use atomic_enum::atomic_enum;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};


pub struct Kernel {
    case_directory: PathBuf,
    openfoam_environment: PathBuf,

    pub(super) state: Arc<AtomicKernelState>,

    geometry: Arc<Mutex<GeometrySlot>>,

    pub(super) listener: Option<Arc<dyn KernelListener>>
}

#[atomic_enum]
#[derive(PartialEq)]
pub enum KernelState {
    Waiting = 0,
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


pub struct LoadedStl {
    pub surface_mesh: SurfaceMesh,
    pub geometry_report: GeometryReport,
    pub load_lines: Vec<String>,
}

impl std::fmt::Debug for LoadedStl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LoadedStl")
    }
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
    StlLoaded { request: u64, result: Result<LoadedStl, String> },

    StateUpdated(KernelState),

    MeshingSuccess,

    CaseGenerationSuccess
}



impl Kernel {
    pub fn new(case_path: &str) -> Kernel {
        Kernel {
            case_directory: PathBuf::from(case_path),
            openfoam_environment: PathBuf::from("/opt/openfoam14/etc/bashrc"),

            state: Arc::new(AtomicKernelState::new(KernelState::Waiting)),
            geometry: Arc::new(Mutex::new(GeometrySlot::new())),
            listener: None,
        }
    }

    pub fn suscribe(&mut self, listener: Arc<dyn KernelListener>) {
        self.listener = Some(listener);
    }


    pub fn load_stl_file(&mut self, stl_path: &str) {
        match self.state.load(Ordering::SeqCst) {
            KernelState::GeneratingCase | KernelState::Meshing => {
                if let Some(l) = self.listener.clone() {
                    l.listen(Message::Error(InvalidTransitionError));
                }
                return;
            }
            _ => {}
        }

        self.spawn_stl_load(
            PathBuf::from(stl_path),
            Arc::clone(&self.geometry));
    }


    pub fn generate_case_manually (
        &mut self, 
        manual_params: ManualParams,
        advanced_params: AdvancedParams,
    ) { 
        match self.state.load(Ordering::SeqCst) {
            KernelState::LoadingStl | KernelState::Meshing => {
                if let Some(l) = self.listener.clone() {
                    l.listen(Message::Error(InvalidTransitionError));
                }
                return;
            }
            _ => {}
        }

        self.spawn_generate_case_manually(
            Arc::clone(&self.geometry), self.case_directory.clone(),
            manual_params, advanced_params);
    }

    pub fn generate_case_semi_automatically(
        &mut self, 
        semi_automatic_params: SemiAutomaticParams,
        advanced_params: AdvancedParams,
    ) {
        match self.state.load(Ordering::SeqCst) {
            KernelState::LoadingStl | KernelState::Meshing => {
                if let Some(l) = self.listener.clone() {
                    l.listen(Message::Error(InvalidTransitionError));
                }
                return;
            }
            _ => {}
        }

        self.spawn_generate_case_semi_automatically(
            Arc::clone(&self.geometry), 
            self.case_directory.clone(), 
            semi_automatic_params, advanced_params);
    }


    pub fn mesh_case_openfoam(&mut self) {
        match self.state.load(Ordering::SeqCst) {
            KernelState::LoadingStl | KernelState::GeneratingCase => {
                if let Some(l) = self.listener.clone() {
                    l.listen(Message::Error(InvalidTransitionError));
                }
                return;
            }
            _ => {}
        }

        self.spawn_mesh_case_openfoam(
            self.case_directory.clone(),
            self.openfoam_environment.clone());
    }

    pub fn mesh_queue(&self, configurations_dir: &Path) {

    }

    
    pub fn open_paraview(&self) {
        self.spawn_open_paraview(self.case_directory.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_se_puede_mallar() {
        let mut kernel = Kernel::new("/home/juan-dionesalvi/Documents/FiubaMesh/case_openfoam/");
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