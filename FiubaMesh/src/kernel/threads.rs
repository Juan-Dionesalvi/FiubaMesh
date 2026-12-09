use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use crate::analysis::geometry_report::GeometryReport;
use crate::kernel::GenericError;
use crate::mesh::{SurfaceMesh, StlParser};
use crate::engine::mesher_params::MesherParams;
use crate::engine::program_inputs::ProgramInputs;
use crate::engine::user_inputs::UserInputs;
use crate::foam::writer::write_case;


pub enum GeometryState {
    Empty,
    Loading,
    Loaded(GeometryReport),
    Failed(GenericError),
}

pub struct GeometrySlot {
    pub generation: u64,

    pub state: GeometryState,
    pub stl_path: Option<PathBuf>,
    pub surface_mesh: Option<SurfaceMesh>,
}

impl GeometrySlot {
    pub fn new() -> Self {
        Self {
            generation: 0,
            state: GeometryState::Empty,
            stl_path: None,
            surface_mesh: None,
        }
    }
}

pub fn spawn_stl_load(path: PathBuf, slot: Arc<Mutex<GeometrySlot>>) {
    let my_generation = {
        let mut s = slot.lock().unwrap();
        s.generation += 1;
        s.state = GeometryState::Loading;
        s.generation
    };

    thread::spawn(move || {
        let result = load_stl_blocking(&path);

        let mut s = slot.lock().unwrap();

        if my_generation != s.generation {
            return;
        }

        match result {
            Ok((surface_mesh, report)) => {
                s.stl_path = Some(path);
                s.surface_mesh = Some(surface_mesh);
                s.state = GeometryState::Loaded(report);
            }
            Err(e) => s.state = GeometryState::Failed(e),
        }
    });
}

fn load_stl_blocking(path: &PathBuf) -> Result<(SurfaceMesh, GeometryReport), GenericError> {
    let (surface_mesh, topology, _load_report) = StlParser::load_stl(path, None)
        .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;

    let report = GeometryReport::new(&surface_mesh, &topology)
        .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;

    Ok((surface_mesh, report))
}


fn get_mesher_params(
    slot: &GeometrySlot,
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
    domain: Option<[[f64; 3]; 2]>)
-> Result<MesherParams, GenericError> {
    let user_inputs = UserInputs::new(initial_layer_thickness, final_layer_thickness, n_layers, expansion_ratio).unwrap();

    let geometry_report = match &slot.state {
        GeometryState::Loaded(report) => {report},
        _ => {return Err(GenericError::SystemFailureError("ups explote".to_string()))}
    };

    let program_inputs = ProgramInputs::new(max_global_cells_given, n_cpus, high_quality_mesh, min_cells_at_bbox_axis, base_cell_size, refined_cell_size, domain).unwrap();

    Ok(MesherParams::new(&user_inputs, geometry_report, &program_inputs).unwrap())
}

pub fn spawn_generate_case_manually(
    slot: Arc<Mutex<GeometrySlot>>,
    case_directory: PathBuf,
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
    domain: Option<[[f64; 3]; 2]>,
) {
    thread::spawn(move || {
        let slot = slot.lock().unwrap();

        let mesher_params = get_mesher_params(
            &slot, initial_layer_thickness, final_layer_thickness, n_layers, expansion_ratio,
            max_global_cells_given, n_cpus, high_quality_mesh, min_cells_at_bbox_axis,
            base_cell_size, refined_cell_size, domain).unwrap();

        let stl_path = slot.stl_path.as_ref().unwrap();
        let surface_mesh = slot.surface_mesh.as_ref().unwrap();

        let out_dir = &case_directory;
        // if let Err(e) = write_case(&mesher_params, stl_path, &out_dir, surface_mesh, n_cpus) {
            // return Err(GenericError::SystemFailureError(e.to_string()));
        // };
        write_case(&mesher_params, stl_path, &out_dir, surface_mesh, n_cpus);
    });
}

fn get_mesher_params_with_automatic_inputs(
    slot: &GeometrySlot,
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
) -> Result<MesherParams, GenericError> {

    let geometry_report = match &slot.state {
        GeometryState::Loaded(report) => {report},
        _ => {return Err(GenericError::SystemFailureError("ups explote".to_string()))}
    };

    let program_inputs = ProgramInputs::new(max_global_cells_given, n_cpus, high_quality_mesh, min_cells_at_bbox_axis, base_cell_size, refined_cell_size, domain).unwrap();

    Ok(MesherParams::with_automatic_inputs(reynolds_number, initial_layer_thickness, characteristic_length, tbl_coverage, geometry_report, &program_inputs).unwrap())
}

pub fn spawn_generate_case_automatically(
    slot: Arc<Mutex<GeometrySlot>>,
    case_directory: PathBuf,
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
    domain: Option<[[f64; 3]; 2]>,
) {
    thread::spawn(move || {
        let slot = slot.lock().unwrap();

        let mesher_params = get_mesher_params_with_automatic_inputs(
            &slot, initial_layer_thickness, reynolds_number, characteristic_length, tbl_coverage,
            max_global_cells_given, n_cpus, high_quality_mesh, min_cells_at_bbox_axis,
            base_cell_size, refined_cell_size, domain).unwrap();

        let stl_path = slot.stl_path.as_ref().unwrap();
        let surface_mesh = slot.surface_mesh.as_ref().unwrap();

        let out_dir = &case_directory;
        // if let Err(e) = write_case(&mesher_params, stl_path, &out_dir, surface_mesh, n_cpus) {
        //     return Err(GenericError::SystemFailureError(e.to_string()));
        // };
        write_case(&mesher_params, stl_path, &out_dir, surface_mesh, n_cpus);
    });
}