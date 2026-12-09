use crate::kernel::generic_error::GenericError::CommandFailure;
use crate::kernel::generic_error::GenericError::IOError;
use crate::kernel::generic_error::GenericError::InvalidStl;
use crate::kernel::kernel::KernelState;
use crate::kernel::generic_error::GenericError::InvalidConfiguration;
use crate::kernel::generic_error::GenericError::SystemFailureError;
use crate::kernel::kernel::AdvancedParams;
use crate::kernel::kernel::Kernel;
use crate::kernel::kernel::ManualParams;
use crate::kernel::kernel::Message;
use crate::kernel::kernel::SemiAutomaticParams;
use crate::kernel::kernel_listener::KernelListener;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;
use std::io;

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


pub struct GeometrySlot {
    pub report: Option<GeometryReport>,
    pub stl_path: Option<PathBuf>,
    pub surface_mesh: Option<SurfaceMesh>,
}

impl GeometrySlot {
    pub fn new() -> Self {
        Self {
            report: None,
            stl_path: None,
            surface_mesh: None,
        }
    }
}

impl Kernel {
    pub(super) fn spawn_stl_load(
        &mut self,
        path: PathBuf,
        slot: Arc<Mutex<GeometrySlot>>,
    ) {
        let listener = self.listener.clone();
        self.state.store(KernelState::LoadingStl, Ordering::SeqCst);

        let state = self.state.clone();

        Self::notify_state_change(listener, KernelState::LoadingStl);
        let listener = self.listener.clone();
        thread::spawn(move || {
            let result = Self::load_stl_blocking(&path);

            let mut slot = match slot.lock() {
                Ok(value) => value,
                Err(e) => {
                    if let Some(l) = listener.clone() {
                        l.listen(Message::Error(SystemFailureError(e.to_string())));
                    }


                    state.store(KernelState::Waiting, Ordering::SeqCst);
                    Self::notify_state_change(listener.clone(), KernelState::Waiting);
                    return;
                }
            };

            state.store(KernelState::Waiting, Ordering::SeqCst);
            Self::notify_state_change(listener.clone(), KernelState::Waiting);
            match result {
                Ok((surface_mesh, report)) => {
                    slot.stl_path = Some(path);
                    slot.surface_mesh = Some(surface_mesh);
                    slot.report = Some(report);
                }
                Err(e) => {
                    if let Some(l) = listener {
                        l.listen(Message::Error(SystemFailureError(e.to_string())));
                    }
                    slot.stl_path = None;
                    slot.surface_mesh = None;
                    slot.report = None;
                }
            }
            state.store(KernelState::Waiting, Ordering::SeqCst);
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
        &mut self,
        slot: Arc<Mutex<GeometrySlot>>,
        case_directory: PathBuf,
        manual_params: ManualParams,
        advanced_params: AdvancedParams,
    ) {
        let listener = self.listener.clone();
        self.state.store(KernelState::GeneratingCase, Ordering::SeqCst);

        let state = self.state.clone();
        
        thread::spawn(move || {
            let slot = match slot.lock() {
                Ok(value) => value,
                Err(e) => {
                    if let Some(l) = listener {
                        l.listen(Message::Error(SystemFailureError(e.to_string())));
                    }
                    state.store(KernelState::Waiting, Ordering::SeqCst);
                    return;    
                }
            };

            let mesher_params = match Self::get_mesher_params(
                &slot, &manual_params, &advanced_params) {
                Ok(params) => params,
                Err(error) => {
                    if let Some(l) = listener {
                        l.listen(Message::Error(InvalidConfiguration(error.to_string())));
                    }
                    state.store(KernelState::Waiting, Ordering::SeqCst);
                    return;
                },
            };

            let (stl_path, surface_mesh) = match (slot.stl_path.as_ref(), slot.surface_mesh.as_ref()) {
                (Some(path), Some(mesh)) => (path, mesh),
                (_, _) => {
                    if let Some(l) = listener {
                        l.listen(Message::Error(InvalidStl("Es necesario cargar un stl antes de realizar un mallado.".to_string())));
                    }
                    state.store(KernelState::Waiting, Ordering::SeqCst);
                    return;
                }
            };
            

            let out_dir = &case_directory;
            
            if let Err(error) = write_case(&mesher_params, stl_path, &out_dir, surface_mesh, advanced_params.n_cpus) {
                if let Some(l) = listener {
                    l.listen(Message::Error(IOError(error.to_string())));
                }
            };
            state.store(KernelState::Waiting, Ordering::SeqCst);
        });
    }

    fn get_mesher_params(
        slot: &GeometrySlot,
        manual_params: &ManualParams,
        advanced_params: &AdvancedParams)
    -> Result<MesherParams, GenericError> {
        let user_inputs = match UserInputs::new(
            manual_params.initial_layer_thickness, 
            manual_params.final_layer_thickness, 
            manual_params.n_layers, 
            manual_params.expansion_ratio) {
                Ok(inputs) => inputs,
                Err(error) => return Err(InvalidConfiguration(error.to_string())),
            };

            let geometry_report = match &slot.report {
                Some(report) => report,
                _ => return Err(GenericError::InvalidStl("Es necesario cargar un stl antes de realizar un mallado.".to_string())),
            };

            let program_inputs = match ProgramInputs::new(
                advanced_params.max_global_cells_given, 
                advanced_params.n_cpus, 
                advanced_params.high_quality_mesh, 
                advanced_params.min_cells_at_bbox_axis, 
                advanced_params.base_cell_size, 
                advanced_params.refined_cell_size, 
                advanced_params.domain) 
            {
                Ok(inputs) => inputs,
                Err(error) => return Err(InvalidConfiguration(error.to_string())),
            };
            
            let mesher_params = match MesherParams::new(
                &user_inputs, 
                geometry_report, 
                &program_inputs) 
            {
                Ok(params) => params,
                Err(error) => return Err(InvalidConfiguration(error.to_string())),
            };
            
            Ok(mesher_params)
        }


    pub fn spawn_generate_case_semi_automatically(
        &mut self,
        slot: Arc<Mutex<GeometrySlot>>,
        case_directory: PathBuf,
        semi_automatic_params: SemiAutomaticParams,
        advanced_params: AdvancedParams,
    ) {
        let listener = self.listener.clone();
        self.state.store(KernelState::GeneratingCase, Ordering::SeqCst);

        let state = self.state.clone();
        
        thread::spawn(move || {
            let slot = match slot.lock() {
                Ok(value) => value,
                Err(e) => {
                    if let Some(l) = listener {
                        l.listen(Message::Error(SystemFailureError(e.to_string())));
                    }
                    state.store(KernelState::Waiting, Ordering::SeqCst);
                    return;    
                }
            };
            
            let n_cpus = advanced_params.n_cpus;

            let mesher_params = match Self::get_mesher_params_with_automatic_inputs(
                &slot, &semi_automatic_params, &advanced_params) 
            {
                Ok(params) => params,
                Err(error) => {
                    if let Some(l) = listener {
                        l.listen(Message::Error(error));
                    }
                    state.store(KernelState::Waiting, Ordering::SeqCst);
                    return;
                }
            };

            let (stl_path, surface_mesh) = match (slot.stl_path.as_ref(), slot.surface_mesh.as_ref()) {
                (Some(path), Some(mesh)) => (path, mesh),
                (_, _) => {
                    if let Some(l) = listener {
                        l.listen(Message::Error(InvalidStl("Es necesario cargar un stl antes de realizar un mallado.".to_string())));
                    }
                    state.store(KernelState::Waiting, Ordering::SeqCst);
                    return;
                }
            };

            let out_dir = &case_directory;
            
            if let Err(error) = write_case(&mesher_params, stl_path, &out_dir, surface_mesh, n_cpus) {
                if let Some(l) = listener {
                    l.listen(Message::Error(IOError(error.to_string())));
                }
            };

            state.store(KernelState::Waiting, Ordering::SeqCst);
        });
    }

    fn get_mesher_params_with_automatic_inputs(
        slot: &GeometrySlot,
        semi_automatic_params: &SemiAutomaticParams,
        advanced_params: &AdvancedParams,
    ) -> Result<MesherParams, GenericError> {

        let geometry_report = match &slot.report {
            Some(report) => report,
            _ => return Err(GenericError::InvalidStl("Es necesario cargar un stl antes de realizar un mallado.".to_string())),
        };

        let program_inputs = match ProgramInputs::new(
            advanced_params.max_global_cells_given, 
            advanced_params.n_cpus, 
            advanced_params.high_quality_mesh, 
            advanced_params.min_cells_at_bbox_axis, 
            advanced_params.base_cell_size, 
            advanced_params.refined_cell_size, 
            advanced_params.domain)
        {
            Ok(inputs) => inputs,
            Err(error) => return Err(InvalidConfiguration(error.to_string())),
        };

        let mesher_params = match MesherParams::with_semi_automatic_inputs(
            semi_automatic_params.reynolds_number, 
            semi_automatic_params.initial_layer_thickness, 
            semi_automatic_params.characteristic_length, 
            advanced_params.tbl_coverage, 
            geometry_report, 
            &program_inputs)
        {
            Ok(params) => params,
            Err(error) => return Err(InvalidConfiguration(error.to_string())),
        };

        Ok(mesher_params)
    }


    pub fn spawn_mesh_case_openfoam(&self, case_directory: PathBuf, openfoam_environment: PathBuf) {
        let listener = self.listener.clone();
        self.state.store(KernelState::Meshing, Ordering::SeqCst);

        let state = self.state.clone();

        thread::spawn(move || {
            if let Err(error) = run_case_openfoam(case_directory.as_path(), openfoam_environment.as_path()) {
                if let Some(listener) = &listener {
                    listener.listen(Message::Error(CommandFailure(error.to_string())));
                }
                state.store(KernelState::Waiting, Ordering::SeqCst);
                return;
            }

            if let Err(error) = Self::write_case_report(&case_directory) {
                if let Some(listener) = listener {
                    listener.listen(Message::Error(IOError(error.to_string())));
                }
            }
            state.store(KernelState::Waiting, Ordering::SeqCst);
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


    pub fn spawn_open_paraview(&self, case_directory: PathBuf) {
        let listener = self.listener.clone();

        thread::spawn(move || {
            if let Err(error) = open_paraview(case_directory.as_path()) {
                if let Some(listener) = listener {
                    listener.listen(Message::Error(IOError(error.to_string())));
                }
            }
        });
    }
    
    fn notice_error(&self, error: GenericError) {
        if let Some(ref listener) = self.listener {
            listener.listen(Message::Error(error));
            println!("HOLA");
        } 
    }

    fn notify_state_change(listener: Option<Arc<dyn KernelListener>>, state: KernelState) {
        if let Some(ref listener) = listener {
            listener.listen(Message::StateUpdated(state));
            println!("Cambiando estado");
        } 
    }
}