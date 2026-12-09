use crate::engine::user_inputs::UserInputs;
use crate::generic_error::GenericError;
use crate::kernel::threads::{self, GeometrySlot, GeometryState};
use crate::foam::writer::write_case;
use crate::foam::runner::open_paraview;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub struct Kernel {
    case_directory: PathBuf,

    geometry: Arc<Mutex<GeometrySlot>>,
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



impl Kernel {
    pub fn new(case_path: &str) -> Kernel {
        Kernel {
            case_directory: PathBuf::from(case_path),
            geometry: Arc::new(Mutex::new(GeometrySlot::new())),
        }
    }


    pub fn load_stl_file(&self, stl_path: &str) {
        threads::spawn_stl_load(PathBuf::from(stl_path), Arc::clone(&self.geometry));
    }


    pub fn generate_case_manually (
        &self, 
        manual_params: ManualParams,
        advanced_params: AdvancedParams,
    ) { 

        threads::spawn_generate_case_manually(
            Arc::clone(&self.geometry), self.case_directory.clone(),
            manual_params, advanced_params);
    }

    pub fn generate_case_semi_automatically(
        &self, 
        semi_automatic_params: SemiAutomaticParams,
        advanced_params: AdvancedParams,
    ) {

        threads::spawn_generate_case_semi_automatically(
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
}