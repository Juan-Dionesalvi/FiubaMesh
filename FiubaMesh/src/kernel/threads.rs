use crate::kernel::generic_error::GenericError::SystemFailureError;
use crate::kernel::kernel::AdvancedParams;
use crate::kernel::kernel::Kernel;
use crate::kernel::kernel::ManualParams;
use crate::kernel::kernel::Message;
use crate::kernel::kernel::SemiAutomaticParams;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use crate::analysis::geometry_report::GeometryReport;
use crate::kernel::generic_error::GenericError;
use crate::mesh::{SurfaceMesh, StlParser};
use crate::engine::mesher_params::MesherParams;
use crate::engine::program_inputs::ProgramInputs;
use crate::engine::user_inputs::UserInputs;
use crate::foam::writer::write_case;
use crate::foam::runner::{run_case_openfoam, open_paraview};
use crate::run_report::case_report_writer::CaseReportWriter;
use crate::run_report::{CheckMeshReport, SnappyReport};

use std::io;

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
impl Kernel {
    pub(super) fn spawn_stl_load(&mut self, path: PathBuf, slot: Arc<Mutex<GeometrySlot>>) {
        let my_generation = {
            let mut s = match slot.lock() {
                Ok(value) => value,
                Err(e) => {
                    self.notice_error(SystemFailureError(e.to_string()));

                    return;    
                }
            };
            s.generation += 1;
            s.state = GeometryState::Loading;
            s.generation
        };

        let listener = self.listener.clone();

        thread::spawn(move || {
            let result = Self::load_stl_blocking(&path);

            let mut s = match slot.lock() {
                Ok(value) => value,
                Err(e) => {
                    if let Some(l) = listener {
                        l.listen(Message::Error(SystemFailureError(e.to_string())));
                    }
                    
                    return;    
                }
            };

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


    pub fn spawn_generate_case_manually(
        slot: Arc<Mutex<GeometrySlot>>,
        case_directory: PathBuf,
        manual_params: ManualParams,
        advanced_params: AdvancedParams,
    ) {
        thread::spawn(move || {
            let slot = slot.lock().unwrap();

            let mesher_params = Self::get_mesher_params(
                &slot, &manual_params, &advanced_params).unwrap();

            let stl_path = slot.stl_path.as_ref().unwrap();
            let surface_mesh = slot.surface_mesh.as_ref().unwrap();

            let out_dir = &case_directory;
            // if let Err(e) = write_case(&mesher_params, stl_path, &out_dir, surface_mesh, n_cpus) {
                // return Err(GenericError::SystemFailureError(e.to_string()));
            // };
            write_case(&mesher_params, stl_path, &out_dir, surface_mesh, advanced_params.n_cpus);
        });
    }

    fn get_mesher_params(
        slot: &GeometrySlot,
        manual_params: &ManualParams,
        advanced_params: &AdvancedParams)
    -> Result<MesherParams, GenericError> {
        let user_inputs = UserInputs::new(
            manual_params.initial_layer_thickness, 
            manual_params.final_layer_thickness, 
            manual_params.n_layers, 
            manual_params.expansion_ratio).unwrap();

            let geometry_report = match &slot.state {
                GeometryState::Loaded(report) => {report},
                _ => {return Err(GenericError::SystemFailureError("ups explote".to_string()))}
            };

            let program_inputs = ProgramInputs::new(
                advanced_params.max_global_cells_given, 
                advanced_params.n_cpus, 
                advanced_params.high_quality_mesh, 
                advanced_params.min_cells_at_bbox_axis, 
                advanced_params.base_cell_size, 
                advanced_params.refined_cell_size, 
                advanced_params.domain).unwrap();

            Ok(MesherParams::new(&user_inputs, geometry_report, &program_inputs).unwrap())
        }


    pub fn spawn_generate_case_semi_automatically(
        slot: Arc<Mutex<GeometrySlot>>,
        case_directory: PathBuf,
        semi_automatic_params: SemiAutomaticParams,
        advanced_params: AdvancedParams,
    ) {
        thread::spawn(move || {
            let slot = slot.lock().unwrap();
            let n_cpus = advanced_params.n_cpus;

            let mesher_params = Self::get_mesher_params_with_automatic_inputs(
                &slot, &semi_automatic_params, &advanced_params).unwrap();

                let stl_path = slot.stl_path.as_ref().unwrap();
                let surface_mesh = slot.surface_mesh.as_ref().unwrap();

            let out_dir = &case_directory;
            // if let Err(e) = write_case(&mesher_params, stl_path, &out_dir, surface_mesh, n_cpus) {
            //     return Err(GenericError::SystemFailureError(e.to_string()));
            // };
            write_case(&mesher_params, stl_path, &out_dir, surface_mesh, n_cpus);
        });
    }

        fn get_mesher_params_with_automatic_inputs(
            slot: &GeometrySlot,
            semi_automatic_params: &SemiAutomaticParams,
            advanced_params: &AdvancedParams,
        ) -> Result<MesherParams, GenericError> {

            let geometry_report = match &slot.state {
                GeometryState::Loaded(report) => {report},
                _ => {return Err(GenericError::SystemFailureError("ups explote".to_string()))}
            };

            let program_inputs = ProgramInputs::new(
                advanced_params.max_global_cells_given, 
                advanced_params.n_cpus, 
                advanced_params.high_quality_mesh, 
                advanced_params.min_cells_at_bbox_axis, 
                advanced_params.base_cell_size, 
                advanced_params.refined_cell_size, 
                advanced_params.domain).unwrap();

            Ok(MesherParams::with_semi_automatic_inputs(
                semi_automatic_params.reynolds_number, 
                semi_automatic_params.initial_layer_thickness, 
                semi_automatic_params.characteristic_length, 
                advanced_params.tbl_coverage, 
                geometry_report, 
                &program_inputs).unwrap())
        }


    pub fn spawn_mesh_case_openfoam(case_directory: PathBuf, openfoam_environment: PathBuf) {
        thread::spawn(move || {
            run_case_openfoam(case_directory.as_path(), openfoam_environment.as_path());

            let _ = Self::write_case_report(&case_directory);
        });
    }

    fn write_case_report(case_directory: &PathBuf) -> io::Result<()> {
        let snappy_path = case_directory.join("snappyHexMesh.log");
        let checkmesh_path = case_directory.join("checkMesh.log");
        let snappy_report = SnappyReport::get_log_information(&snappy_path);
        let check_mesh_report = CheckMeshReport::get_checkmesh_log_information(&checkmesh_path);

        CaseReportWriter::write_to_case_dir(case_directory, snappy_report.as_ref().ok(), check_mesh_report.as_ref().ok())?;
        Ok(())
    }


    pub fn spawn_open_paraview(case_directory: PathBuf) {
        thread::spawn(move || {
            let _ = open_paraview(case_directory.as_path());
        });
    }
}