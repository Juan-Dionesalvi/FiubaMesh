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
        initial_layer_thickness: Option<f64>, 
        final_layer_thickness: Option<f64>, 
        n_layers: usize, 
        expansion_ratio: f64,
        max_global_cells_given: Option<usize>, 
        n_cpus: usize, 
        high_quality_mesh: bool, 
        min_cells_at_bbox_axis: Option<usize>, 
        base_cell_size: Option<f64>, 
        refined_cell_size: Option<f64>, 
        domain: Option<[[f64; 3]; 2]>
    ) { 

        threads::spawn_generate_case_manually(
            Arc::clone(&self.geometry), self.case_directory.clone(),
            initial_layer_thickness, final_layer_thickness, n_layers, expansion_ratio, 
            max_global_cells_given, n_cpus, high_quality_mesh, min_cells_at_bbox_axis, 
            base_cell_size, refined_cell_size, domain);
    }

    pub fn generate_case_automatically(
        &self, 
        initial_layer_thickness: f64, 
        reynolds_number: f64,
        characteristic_length: f64,
        tbl_coverage: Option<f64>,
        max_global_cells_given: Option<usize>, 
        n_cpus: usize, 
        high_quality_mesh: bool, 
        min_cells_at_bbox_axis: Option<usize>, 
        base_cell_size: Option<f64>, 
        refined_cell_size: Option<f64>, 
        domain: Option<[[f64; 3]; 2]>
    ) {

        threads::spawn_generate_case_automatically(
            Arc::clone(&self.geometry), self.case_directory.clone(),
            initial_layer_thickness, reynolds_number, characteristic_length, tbl_coverage, 
            max_global_cells_given, n_cpus, high_quality_mesh, min_cells_at_bbox_axis, 
            base_cell_size, refined_cell_size, domain);
    }


    pub fn mesh_case_openfoam(&self) {

    } 

    pub fn mesh_queue(&self, configurations_dir: &Path) {

    }

    
    pub fn open_paraview(&self) {
        let _ = open_paraview(self.case_directory.as_path());
    }
}