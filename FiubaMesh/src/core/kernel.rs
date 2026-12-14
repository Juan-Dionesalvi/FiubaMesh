use crate::core::generic_error::GenericError;
use crate::core::kernel_listener::KernelListener;
use crate::foam_executor::runner::{self, open_paraview};

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[path = "kernel_internals.rs"]
mod internals;
use internals::{LoadedStl, lock};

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

#[derive(Debug, Clone)]
pub struct AdvancedParams {
    pub tbl_coverage: Option<f64>,
    pub max_global_cells_given: Option<usize>,
    pub n_cpus: usize,
    pub high_quality_mesh: bool,
    pub min_cells_at_bbox_axis: Option<usize>,
    pub base_cell_size: Option<f64>,
    pub refined_cell_size: Option<f64>,
    pub domain: Option<[[f64; 3]; 2]>,
}

// Messages sent from the worker threads to the GUI (handled in MyApp::process_messages)
#[derive(Debug)]
pub enum Message {
    // STL got loaded into the Kernel
    // Vec<String> contains a load report turned into strings
    StlLoaded(Vec<String>),

    // The case generation ended successfully
    CaseGenerationSuccess,

    // OpenFOAM command being run
    Command(String),

    // The meshing process ended successfully
    MeshingSuccess,

    // Log of the snappyHexMesh result or checkMesh result
    Log(String),

    // The meshing in queue process ended successfully
    MeshingQueueSuccess,

    // ParaView was found and is being opened
    OpeningParaview,

    // The Kernel had a state change
    StateUpdated(KernelState),

    // The meshing process got interrupted by user
    Stopped,

    // Something failed, with the reason
    Error(GenericError),
}

impl Kernel {
    // return an initialized Kernel
    pub fn new(
        case_directory: PathBuf,
        openfoam_environment: PathBuf,
        listener: Option<Arc<dyn KernelListener>>,
    ) -> Kernel {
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

    // loads an stl into the Kernel
    // returns a load report turned into strings
    // fails if the Kernel is busy or the stl could not be loaded
    pub fn load_stl_file(&self, stl_path: PathBuf) -> Result<Vec<String>, GenericError> {
        let _guard = self.begin(KernelState::LoadingStl)?;

        match self.load_stl_blocking(&stl_path) {
            Ok((surface_mesh, report, load_report)) => {
                *lock(&self.loaded) = Some(Arc::new(LoadedStl {
                    stl_path,
                    surface_mesh,
                    report,
                }));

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

    // generates the OpenFOAM case in the case directory out of the manual params
    // fails if the Kernel is busy, if there is no loaded stl,
    // if the current case could not be cleaned, or if the case could not be writen
    pub fn generate_case_manually(
        &self,
        manual_params: ManualParams,
        advanced_params: AdvancedParams,
    ) -> Result<(), GenericError> {
        let _guard = self.begin(KernelState::GeneratingCase)?;
        let case_directory = lock(&self.case_directory).clone();

        let loaded = self.get_loaded_stl()?;

        let params = match self.get_mesher_params_with_manual_inputs(
            &manual_params,
            &advanced_params,
            &loaded,
        ) {
            Ok(p) => p,
            Err(error) => {
                self.notify(Message::Error(error.clone()));
                return Err(error);
            }
        };

        if let Err(error) = Self::clean_current_case_directory(case_directory.clone()) {
            let error = GenericError::IOError(format!(
                "No fue posible limpiar la carpeta de caso: {error}"
            ));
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

    // generates the OpenFOAM case in the case directory out of the semi automatic params
    // fails if the Kernel is busy, if there is no loaded stl,
    // if the current case could not be cleaned, or if the case could not be writen
    pub fn generate_case_semi_automatically(
        &self,
        semi_automatic_params: SemiAutomaticParams,
        advanced_params: AdvancedParams,
    ) -> Result<(), GenericError> {
        let _guard = self.begin(KernelState::GeneratingCase)?;
        let case_directory = lock(&self.case_directory).clone();

        let loaded = self.get_loaded_stl()?;

        let params = match self.get_mesher_params_with_semi_automatic_inputs(
            &semi_automatic_params,
            &advanced_params,
            &loaded,
        ) {
            Ok(p) => p,
            Err(error) => {
                self.notify(Message::Error(error.clone()));
                return Err(error);
            }
        };

        if let Err(error) = Self::clean_current_case_directory(case_directory) {
            let error = GenericError::IOError(format!(
                "No fue posible limpiar la carpeta de caso: {error}"
            ));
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

    // launches the OpenFOAM meshing process
    // fails if the Kernel is busy, if the meshing fails or if it gets interrupted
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

    // launches a queue of meshings in the configurations directory
    // fails if the Kernel is busy, if the processing of the directories fails or if it gets interrupted
    pub fn mesh_queue(&self, configurations_dir: &Path) -> Result<(), GenericError> {
        let openfoam_environment = lock(&self.openfoam_environment).clone();
        let _guard = self.begin(KernelState::Meshing)?;

        self.stop_flag.store(false, Ordering::SeqCst);

        let (succeeded, failed) =
            match self.process_directories(configurations_dir, &openfoam_environment) {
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

    // launches ParaView
    // fails if ParaView was not found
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

    // interrupts a launched meshing process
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

    // changes the case directory to a new one
    pub fn set_case_directory(&self, new_directory: PathBuf) {
        *lock(&self.case_directory) = new_directory;
    }

    // changes the openfoam environment to a new one
    pub fn set_openfoam_environment(&self, new_directory: PathBuf) {
        *lock(&self.openfoam_environment) = new_directory;
    }

    pub fn get_state(&self) -> KernelState {
        *lock(&self.state)
    }

    // Returns true if there is a loaded stl
    pub fn has_stl_loaded(&self) -> bool {
        lock(&self.loaded).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn make_kernel(listener: Option<Arc<dyn KernelListener>>) -> Kernel {
        Kernel::new(
            PathBuf::from("/tmp/fiubamesh_test_case"),
            PathBuf::from("/tmp/fake_openfoam/bashrc"),
            listener,
        )
    }

    fn default_manual_params() -> ManualParams {
        ManualParams {
            initial_layer_thickness: None,
            final_layer_thickness: Some(0.00005),
            n_layers: 5,
            expansion_ratio: 1.2,
        }
    }

    fn default_semi_auto_params() -> SemiAutomaticParams {
        SemiAutomaticParams {
            initial_layer_thickness: 0.0001,
            reynolds_number: 1e6,
            characteristic_length: 1.0,
        }
    }

    fn default_advanced_params() -> AdvancedParams {
        AdvancedParams {
            tbl_coverage: None,
            max_global_cells_given: Some(20000),
            n_cpus: 2,
            high_quality_mesh: false,
            min_cells_at_bbox_axis: None,
            base_cell_size: None,
            refined_cell_size: None,
            domain: None,
        }
    }

    #[test]
    fn test_kernel_initial_state_is_waiting() {
        let kernel = make_kernel(None);
        assert_eq!(*lock(&kernel.state), KernelState::Waiting);
        assert!(lock(&kernel.loaded).is_none());
        assert!(!kernel.stop_flag.load(Ordering::SeqCst));
        assert!(lock(&kernel.running_pid).is_none());
    }

    #[test]
    fn test_setters_update_routes() {
        let kernel = make_kernel(None);

        let new_case = PathBuf::from("/tmp/nuevo_caso");
        let new_foam = PathBuf::from("/opt/openfoam/etc/bashrc");

        kernel.set_case_directory(new_case.clone());
        kernel.set_openfoam_environment(new_foam.clone());

        assert_eq!(*lock(&kernel.case_directory), new_case);
        assert_eq!(*lock(&kernel.openfoam_environment), new_foam);
    }

    #[test]
    fn test_stop_without_meshing_doesnt_panic() {
        let kernel = make_kernel(None);
        kernel.stop();
        assert!(kernel.stop_flag.load(Ordering::SeqCst));
    }

    #[test]
    fn test_load_unexistent_stl_returns_error_and_cleans_loaded() {
        let kernel = make_kernel(None);
        let result = kernel.load_stl_file(PathBuf::from("/ruta/que/no/existe.stl"));

        assert!(result.is_err());
        assert!(lock(&kernel.loaded).is_none());
        assert_eq!(*lock(&kernel.state), KernelState::Waiting);
    }

    #[test]
    fn test_generate_case_manually_without_loaded_stl_fails() {
        let kernel = make_kernel(None);
        let result =
            kernel.generate_case_manually(default_manual_params(), default_advanced_params());

        assert!(result.is_err());
        assert_eq!(*lock(&kernel.state), KernelState::Waiting);
    }

    #[test]
    fn test_generate_case_semi_auto_without_loaded_stl_fails() {
        let kernel = make_kernel(None);
        let result = kernel.generate_case_semi_automatically(
            default_semi_auto_params(),
            default_advanced_params(),
        );

        assert!(result.is_err());
        assert_eq!(*lock(&kernel.state), KernelState::Waiting);
    }

    #[test]
    fn test_mesh_queue_with_unexistent_directory_returns_io_error() {
        let kernel = make_kernel(None);
        let result = kernel.mesh_queue(Path::new("/ruta/inexistente/cola"));

        assert!(matches!(result, Err(GenericError::IOError(_))));
        assert_eq!(*lock(&kernel.state), KernelState::Waiting);
    }

    #[test]
    fn test_operations_get_rejected_while_kernel_is_busy() {
        let kernel = make_kernel(None);

        *lock(&kernel.state) = KernelState::Meshing;

        assert_eq!(
            kernel.load_stl_file(PathBuf::from("cualquiera.stl")),
            Err(GenericError::Busy)
        );
        assert_eq!(
            kernel.generate_case_manually(default_manual_params(), default_advanced_params()),
            Err(GenericError::Busy)
        );
        assert_eq!(
            kernel.generate_case_semi_automatically(
                default_semi_auto_params(),
                default_advanced_params()
            ),
            Err(GenericError::Busy)
        );
        assert_eq!(kernel.mesh_case_openfoam(), Err(GenericError::Busy));
        assert_eq!(
            kernel.mesh_queue(Path::new("/tmp")),
            Err(GenericError::Busy)
        );

        assert_eq!(*lock(&kernel.state), KernelState::Meshing);
    }

    #[test]
    #[ignore = "Requires OpenFOAM installed and helice.stl file"]
    fn test_integracion_flujo_completo_mallado() {
        let stl_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("helice.stl");
        let case_dir = std::env::temp_dir().join("fiubamesh_integration_case");
        let openfoam_env = PathBuf::from(
            std::env::var("OPENFOAM_BASHRC")
                .unwrap_or_else(|_| "/opt/openfoam14/etc/bashrc".to_string()),
        );

        let kernel = Kernel::new(case_dir, openfoam_env, None);
        assert!(kernel.load_stl_file(stl_path).is_ok());
        assert!(
            kernel
                .generate_case_manually(default_manual_params(), default_advanced_params())
                .is_ok()
        );
        assert!(kernel.mesh_case_openfoam().is_ok());
    }
}
