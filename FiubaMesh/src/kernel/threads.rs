// use crate::mesh::LoadReport;
// use crate::kernel::generic_error::GenericError::CommandFailure;
// use crate::kernel::generic_error::GenericError::IOError;
// use crate::kernel::generic_error::GenericError::InvalidStl;
// use crate::kernel::generic_error::GenericError::InvalidConfiguration;
// use crate::kernel::generic_error::GenericError::InvalidTransitionError;
// use crate::kernel::generic_error::GenericError::SystemFailureError;
// use crate::kernel::kernel::AdvancedParams;
// use crate::kernel::kernel::Kernel;
// use crate::kernel::kernel::KernelRuntime;
// use crate::kernel::kernel::KernelState;
// use crate::kernel::kernel::ManualParams;
// use crate::kernel::kernel::Message;
// use crate::kernel::kernel::SemiAutomaticParams;
// use crate::kernel::kernel_listener::KernelListener;
// use std::path::PathBuf;
// use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
// use std::thread;
// use std::io;

// use crate::analysis::geometry_report::GeometryReport;
// use crate::kernel::generic_error::GenericError;
// use crate::mesh::{SurfaceMesh, StlParser};
// use crate::engine::mesher_params::MesherParams;
// use crate::engine::program_inputs::ProgramInputs;
// use crate::engine::user_inputs::UserInputs;
// use crate::foam::writer::write_case;
// use crate::foam::runner::{run_case_openfoam, open_paraview, kill_process_group};
// use crate::foam::runner_errors::RunnerError;
// use crate::run_report::case_report_writer::CaseReportWriter;
// use crate::run_report::{CheckMeshReport, SnappyReport};

// type Listener = Option<Arc<dyn KernelListener>>;

// struct WaitingGuard {
//     runtime: Arc<Mutex<KernelRuntime>>,
//     listener: Listener,
// }

// impl Drop for WaitingGuard {
//     fn drop(&mut self) {
//         let mut runtime = lock(&self.runtime);
//         runtime.state = KernelState::Waiting;
//         runtime.pid = 0;
//         Kernel::notify(&self.listener, Message::StateUpdated(KernelState::Waiting));
//     }
// }

// fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
//     mutex.lock().unwrap_or_else(PoisonError::into_inner)
// }

// impl Kernel {
    // pub fn stop_instruction(&self) {
    //     let mut runtime = lock(&self.runtime);

    //     if runtime.state == KernelState::Waiting {
    //         return;
    //     }

    //     runtime.stop_requested = true;

    //     if runtime.pid != 0 {
    //         kill_process_group(runtime.pid);
    //     }
    // }

    // fn run_in_background<F>(&self, new_state: KernelState, job: F)
    // where
    //     F: FnOnce(Listener) + Send + 'static,
    // {
    //     let mut runtime = lock(&self.runtime);

    //     if runtime.state != KernelState::Waiting {
    //         self.notify(&self.listener, Message::Error(InvalidTransitionError));
    //         return;
    //     }

    //     runtime.state = new_state;
    //     runtime.pid = 0;
    //     runtime.stop_requested = false;

    //     let guard = WaitingGuard {
    //         runtime: Arc::clone(&self.runtime),
    //         listener: self.listener.clone(),
    //     };
    //     let listener = self.listener.clone();

    //     thread::spawn(move || {
    //         let _guard = guard;
    //         job(listener);
    //     });

    //     self.notify(&self.listener, Message::StateUpdated(new_state));
    // }


    // pub(super) fn spawn_stl_load(&self, path: PathBuf, slot: Arc<Mutex<GeometrySlot>>) {
    //     self.run_in_background(KernelState::LoadingStl, move |listener| {
    //         let result = Self::load_stl_blocking(&path);
    //         let mut slot = lock(&slot);

    //         match result {
    //             Ok((surface_mesh, report)) => {
    //                 slot.stl_path = Some(path);
    //                 slot.surface_mesh = Some(surface_mesh);
    //                 slot.report = Some(report);
    //             }
    //             Err(e) => {
    //                 self.notify(&listener, Message::Error(SystemFailureError(e.to_string())));
    //                 slot.stl_path = None;
    //                 slot.surface_mesh = None;
    //                 slot.report = None;
    //             }
    //         }
    //     });
    // }

    // fn load_stl_blocking(path: &PathBuf) -> Result<(SurfaceMesh, GeometryReport), GenericError> {
    //     let (surface_mesh, topology, _load_report) = StlParser::load_stl(path, None)
    //         .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;

    //     let report = GeometryReport::new(&surface_mesh, &topology)
    //         .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;

    //     Ok((surface_mesh, report))
    // }


    // pub(super) fn spawn_generate_case_manually(
    //     &self,
    //     slot: Arc<Mutex<GeometrySlot>>,
    //     case_directory: PathBuf,
    //     manual_params: ManualParams,
    //     advanced_params: AdvancedParams,
    // ) {
    //     self.run_in_background(KernelState::GeneratingCase, move |listener| {
    //         let slot = lock(&slot);

    //         let mesher_params = match Self::get_mesher_params(&slot, &manual_params, &advanced_params) {
    //             Ok(params) => params,
    //             Err(error) => {
    //                 self.notify(&listener, Message::Error(error));
    //                 return;
    //             }
    //         };
            
    //         Self::write_case_from_slot(&slot, &mesher_params, &case_directory, advanced_params.n_cpus, &listener);
    //     });
    // }

    // fn get_mesher_params(
    //     slot: &GeometrySlot,
    //     manual_params: &ManualParams,
    //     advanced_params: &AdvancedParams,
    // ) -> Result<MesherParams, GenericError> {
    //     let user_inputs = UserInputs::new(
    //         manual_params.initial_layer_thickness,
    //         manual_params.final_layer_thickness,
    //         manual_params.n_layers,
    //         manual_params.expansion_ratio)
    //         .map_err(|e| InvalidConfiguration(e.to_string()))?;

    //     let geometry_report = slot.report.as_ref()
    //         .ok_or_else(|| InvalidStl("Es necesario cargar un stl antes de realizar un mallado.".to_string()))?;

    //     let program_inputs = Self::program_inputs(advanced_params)?;

    //     MesherParams::new(&user_inputs, geometry_report, &program_inputs)
    //         .map_err(|e| InvalidConfiguration(e.to_string()))
    // }


    // pub(super) fn spawn_generate_case_semi_automatically(
    //     &self,
    //     slot: Arc<Mutex<GeometrySlot>>,
    //     case_directory: PathBuf,
    //     semi_automatic_params: SemiAutomaticParams,
    //     advanced_params: AdvancedParams,
    // ) {
    //     self.run_in_background(KernelState::GeneratingCase, move |listener| {
    //         let slot = lock(&slot);

    //         let mesher_params = match Self::get_mesher_params_with_semi_automatic_inputs(
    //             &slot, &semi_automatic_params, &advanced_params)
    //         {
    //             Ok(params) => params,
    //             Err(error) => {
    //                 self.notify(&listener, Message::Error(error));
    //                 return;
    //             }
    //         };

    //         Self::write_case_from_slot(&slot, &mesher_params, &case_directory, advanced_params.n_cpus, &listener);
    //     });
    // }

    // fn get_mesher_params_with_semi_automatic_inputs(
    //     slot: &GeometrySlot,
    //     semi_automatic_params: &SemiAutomaticParams,
    //     advanced_params: &AdvancedParams,
    // ) -> Result<MesherParams, GenericError> {
    //     let geometry_report = slot.report.as_ref()
    //         .ok_or_else(|| InvalidStl("Es necesario cargar un stl antes de realizar un mallado.".to_string()))?;

    //     let program_inputs = Self::program_inputs(advanced_params)?;

    //     MesherParams::with_semi_automatic_inputs(
    //         semi_automatic_params.reynolds_number,
    //         semi_automatic_params.initial_layer_thickness,
    //         semi_automatic_params.characteristic_length,
    //         advanced_params.tbl_coverage,
    //         geometry_report,
    //         &program_inputs)
    //         .map_err(|e| InvalidConfiguration(e.to_string()))
    // }

    // fn program_inputs(advanced_params: &AdvancedParams) -> Result<ProgramInputs, GenericError> {
    //     ProgramInputs::new(
    //         advanced_params.max_global_cells_given,
    //         advanced_params.n_cpus,
    //         advanced_params.high_quality_mesh,
    //         advanced_params.min_cells_at_bbox_axis,
    //         advanced_params.base_cell_size,
    //         advanced_params.refined_cell_size,
    //         advanced_params.domain)
    //         .map_err(|e| InvalidConfiguration(e.to_string()))
    // }

    // fn write_case_from_slot(
    //     slot: &GeometrySlot,
    //     mesher_params: &MesherParams,
    //     case_directory: &PathBuf,
    //     n_cpus: usize,
    //     listener: &Listener,
    // ) {
    //     let (stl_path, surface_mesh) = match (slot.stl_path.as_ref(), slot.surface_mesh.as_ref()) {
    //         (Some(path), Some(mesh)) => (path, mesh),
    //         _ => {
    //             self.notify(listener, Message::Error(InvalidStl(
    //                 "Es necesario cargar un stl antes de realizar un mallado.".to_string())));
    //             return;
    //         }
    //     };

    //     if let Err(error) = write_case(mesher_params, stl_path, case_directory, surface_mesh, n_cpus) {
    //         self.notify(listener, Message::Error(IOError(error.to_string())));
    //     }
    // }


    // pub(super) fn spawn_mesh_case_openfoam(&self, case_directory: PathBuf, openfoam_environment: PathBuf) {
    //     let runtime = Arc::clone(&self.runtime);

    //     self.run_in_background(KernelState::Meshing, move |listener| {
    //         match run_case_openfoam(case_directory.as_path(), openfoam_environment.as_path(), &runtime) {
    //             Ok(()) => {}
    //             Err(RunnerError::StoppedByUser) => {
    //                 self.notify(&listener, Message::Stopped);
    //                 return;
    //             }
    //             Err(error) => {
    //                 self.notify(&listener, Message::Error(CommandFailure(error.to_string())));
    //                 return;
    //             }
    //         }

    //         if let Err(error) = Self::write_case_report(&case_directory) {
    //             self.notify(&listener, Message::Error(IOError(error.to_string())));
    //         }
    //     });
    // }

    // fn write_case_report(case_directory: &PathBuf) -> io::Result<()> {
    //     let snappy_path = case_directory.join("snappyHexMesh.log");
    //     let checkmesh_path = case_directory.join("checkMesh.log");
    //     let snappy_report = SnappyReport::get_log_information(&snappy_path);
    //     let check_mesh_report = CheckMeshReport::get_checkmesh_log_information(&checkmesh_path);

    //     CaseReportWriter::write_to_case_dir(case_directory, snappy_report.as_ref().ok(), check_mesh_report.as_ref().ok())?;
    //     Ok(())
    // }


    // pub(super) fn spawn_open_paraview(&self, case_directory: PathBuf) {
    //     let listener = self.listener.clone();

    //     thread::spawn(move || {
    //         if let Err(error) = open_paraview(case_directory.as_path()) {
    //             self.notify(&listener, Message::Error(IOError(error.to_string())));
    //         }
    //     });
    // }

    // fn notify(listener: &Listener, message: Message) {
    //     if let Some(l) = listener {
    //         l.listen(message);
    //     }
    // }
// }