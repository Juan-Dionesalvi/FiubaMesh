use crate::kernel::kernel_listener::KernelListener;
use crate::mesh::SurfaceMesh;
use crate::analysis::geometry_report::GeometryReport;
use crate::engine::user_inputs::UserInputs;
use crate::kernel::generic_error::GenericError;
use crate::kernel::threads::{self, GeometrySlot, GeometryState};
use crate::foam::writer::write_case;
use crate::foam::runner::open_paraview;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct Kernel {
    case_directory: PathBuf,

    geometry: Arc<Mutex<GeometrySlot>>,

    pub listener: Option<Arc<dyn KernelListener>>
}

#[derive(Debug, PartialEq, Clone)]
pub enum KernelState {
    StandBy,
    SetupWorkspace,
    Processing,
    MeshingApproved,
    Meshing,
    FinishedMeshing,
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
}



impl Kernel {
    pub fn new(case_path: &str) -> Kernel {
        Kernel {
            case_directory: PathBuf::from(case_path),
            geometry: Arc::new(Mutex::new(GeometrySlot::new())),
            listener: None,
        }
    }

    pub fn suscribe(&mut self, listener: Arc<dyn KernelListener>) {
        self.listener = Some(listener);
    }


    pub fn load_stl_file(&mut self, stl_path: &str) {
        self.spawn_stl_load(PathBuf::from(stl_path), Arc::clone(&self.geometry));
    }


    pub fn generate_case_manually (
        &self, 
        manual_params: ManualParams,
        advanced_params: AdvancedParams,
    ) { 

        Self::spawn_generate_case_manually(
            Arc::clone(&self.geometry), self.case_directory.clone(),
            manual_params, advanced_params);
    }

    pub fn generate_case_semi_automatically(
        &self, 
        semi_automatic_params: SemiAutomaticParams,
        advanced_params: AdvancedParams,
    ) {

        Self::spawn_generate_case_semi_automatically(
            Arc::clone(&self.geometry), 
            self.case_directory.clone(), 
            semi_automatic_params, advanced_params);
    }


    pub fn mesh_case_openfoam(&self) {

    } 

    pub fn mesh_queue(&self, configurations_dir: &Path) {

    }

    
    pub fn open_paraview(&self) {
        let _ = open_paraview(self.case_directory.as_path());
    }

    pub fn notice_error(&self, error: GenericError) {
        if let Some(ref listener) = self.listener {
            listener.listen(Message::Error(error));
        } 
    }

    pub fn change_state_to(&mut self, state: KernelState) {

        if let Some(ref listener) = self.listener {
            listener.listen(Message::StateUpdated(state));
        } 
    }
}