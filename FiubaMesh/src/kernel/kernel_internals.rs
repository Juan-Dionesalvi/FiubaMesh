use crate::analysis::geometry_report::GeometryReport;
use crate::engine::mesher_params::MesherParams;
use crate::engine::program_inputs::ProgramInputs;
use crate::engine::user_inputs::UserInputs;
use crate::foam_executor::runner;
use crate::foam_executor::runner_errors::RunnerError;
use crate::foam_executor::writer::write_case;
use crate::mesh::{LoadReport, StlParser, SurfaceMesh};
use crate::kernel::kernel_listener::KernelListener;
use crate::kernel::generic_error::GenericError::{self, SystemFailureError};
use crate::foam_executor::case_report_writer::CaseReportWriter;
use crate::foam_executor::{CheckMeshReport, SnappyReport};

use super::{Kernel, KernelState, Message, ManualParams, SemiAutomaticParams, AdvancedParams};

use std::sync::atomic::Ordering;
use std::{fs, io};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};


pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(super) struct StateGuard {
    state: Arc<Mutex<KernelState>>,
    listener: Listener,
}

impl Drop for StateGuard {
    fn drop(&mut self) {
        *lock(&self.state) = KernelState::Waiting;
        if let Some(l) = &self.listener {
            l.listen(Message::StateUpdated(KernelState::Waiting));
        }
    }
}

pub(super) struct LoadedStl {
    pub(super) stl_path: PathBuf,
    pub(super) surface_mesh: SurfaceMesh,
    pub(super) report: GeometryReport,
}

type Listener = Option<Arc<dyn KernelListener>>;


impl Kernel {
    pub(super) fn begin(&self, new_state: KernelState) -> Result<StateGuard, GenericError> {
        let mut state = lock(&self.state);
        
        if *state != KernelState::Waiting {
            let error = GenericError::Busy;
            drop(state);
            self.notify(Message::Error(error.clone()));
            return Err(error);
        }
        
        *state = new_state;

        self.notify(Message::StateUpdated(new_state));

        Ok(StateGuard {
            state: Arc::clone(&self.state),
            listener: self.listener.clone(),
        })
    }

    pub(super) fn notify(&self, message: Message) {
        if let Some(l) = &self.listener {
            l.listen(message);
        }
    }

    pub(super) fn load_stl_blocking(&self, stl_path: &PathBuf) -> Result<(SurfaceMesh, GeometryReport, LoadReport), GenericError> {
        let (surface_mesh, topology, load_report) = StlParser::load_stl(stl_path, None)
            .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;

        let report = GeometryReport::new(&surface_mesh, &topology)
            .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;

        Ok((surface_mesh, report, load_report))
    }

    pub(super) fn load_report_lines(&self, load_report: LoadReport) -> Vec<String> {
        let triangles_removed = load_report.degenerate_removed();
        let orientation_corrected = load_report.orientation_fixed();
        let vertex_welded = load_report.welded_with_tolerance();
    
        let orientation_text = if orientation_corrected {
            "Se corrigió la orientación de algunos triángulos"
        } else {
            "No se corrigió la orientación de ningún triángulo"
        };
    
        vec![
            format!("Se soldaron {} vértices", vertex_welded),
            format!(
                "Se eliminaron {} triángulos durante la soldadura",
                triangles_removed
            ),
            orientation_text.to_string(),
        ]
    }

    fn program_inputs(&self, advanced_params: &AdvancedParams) -> Result<ProgramInputs, GenericError> {
        ProgramInputs::new(
            advanced_params.max_global_cells_given,
            advanced_params.n_cpus,
            advanced_params.high_quality_mesh,
            advanced_params.min_cells_at_bbox_axis,
            advanced_params.base_cell_size,
            advanced_params.refined_cell_size,
            advanced_params.domain)
            .map_err(|e| GenericError::InvalidConfiguration(e.to_string()))
    }

    pub(super) fn get_loaded_stl(&self) -> Result<Arc<LoadedStl>, GenericError> {
        if let Some(loaded) = lock(&self.loaded).as_ref() {
            return Ok(Arc::clone(loaded));
        }
        
        let error = GenericError::InvalidStl(
            "Es necesario cargar un stl antes de realizar un mallado.".to_string(),
        );
    
        self.notify(Message::Error(error.clone()));
        Err(error)
    }

    pub(super) fn write_case_from_slot(
        &self,
        mesher_params: &MesherParams,
        n_cpus: usize,
        loaded: &LoadedStl,
    ) -> Result<(), GenericError> {
        let case_directory = lock(&self.case_directory).clone();

        write_case(
            mesher_params,
            &loaded.stl_path,
            case_directory.as_path(),
            &loaded.surface_mesh,
            n_cpus,
        )
        .map_err(|e| GenericError::IOError(e.to_string()))
    }

    pub(super) fn get_mesher_params_with_manual_inputs(
        &self,
        manual_params: &ManualParams,
        advanced_params: &AdvancedParams,
        loaded: &LoadedStl,
    ) -> Result<MesherParams, GenericError> 
    {
        let user_inputs = UserInputs::new(
            manual_params.initial_layer_thickness,
            manual_params.final_layer_thickness,
            manual_params.n_layers,
            manual_params.expansion_ratio,
        )
        .map_err(|e| GenericError::InvalidConfiguration(e.to_string()))?;

        let program_inputs = self.program_inputs(advanced_params)?;

        MesherParams::new(&user_inputs, &loaded.report, &program_inputs)
            .map_err(|e| GenericError::InvalidConfiguration(e.to_string()))
    }

    pub(super) fn get_mesher_params_with_semi_automatic_inputs(
        &self,
        semi_automatic_params: &SemiAutomaticParams,
        advanced_params: &AdvancedParams,
        loaded: &LoadedStl
    ) -> Result<MesherParams, GenericError> {
        let program_inputs = self.program_inputs(advanced_params)?;

        MesherParams::with_semi_automatic_inputs(
            semi_automatic_params.reynolds_number,
            semi_automatic_params.initial_layer_thickness,
            semi_automatic_params.characteristic_length,
            advanced_params.tbl_coverage,
            &loaded.report,
            &program_inputs,
        )
        .map_err(|e| GenericError::InvalidConfiguration(e.to_string()))
    }

    fn delete_proccesor_directories(dir_case: &Path) -> io::Result<()> {
        let entries = fs::read_dir(dir_case)?;

        for entry in entries {
            let entry = entry?;
            
            if !entry.file_type()?.is_dir(){
                continue;
            }

            if entry.file_name().to_string_lossy().starts_with("processor"){
                fs::remove_dir_all(entry.path())?;
            }
        }

        Ok(())
    } 

    fn execute_openfoam_command(
        &self, 
        command: &str, 
        dir_case: &Path, 
        openfoam_environment: &Path, 
        log_name: &str, 
        dict_name: &str,
    ) -> Result<(), GenericError> 
    {
        if self.stop_flag.load(Ordering::SeqCst) {
            return Err(GenericError::Stopped);
        }

        self.notify(Message::Command(command.to_string()));
        
        let result = runner::execute_openfoam_command(
            command, dir_case, openfoam_environment, log_name, dict_name, 
            &self.stop_flag, &self.running_pid
        );
        
        *lock(&self.running_pid) = None;
        
        result.map_err(|err| match err {
                RunnerError::StoppedByUser =>  {
                    let _ = Self::delete_proccesor_directories(dir_case);
                    GenericError::Stopped      
                },
                _ => {
                    let _ = Self::delete_proccesor_directories(dir_case);
                    GenericError::CommandFailure(command.to_string())
                },
            })
    }

    fn run_case_openfoam(
        &self,
        dir_case: &Path,
        openfoam_environment: &Path,
    ) -> Result<(), GenericError> 
    {
        runner::verify_openfoam_environment(openfoam_environment)
            .map_err(|e| GenericError::InvalidOpenFoamEnviroment(e.to_string()))?;

        fs::create_dir_all(dir_case.join("logs"))
            .map_err(|e| GenericError::IOError(e.to_string()))?;

        runner::clean_polymesh(dir_case)
            .map_err(|e| GenericError::IOError(e.to_string()))?;

        runner::clean_processors_directories(dir_case)
            .map_err(|e| GenericError::IOError(e.to_string()))?;

        self.execute_openfoam_command("blockMesh", dir_case, openfoam_environment, "blockMesh.log", "blockMeshDict")?;

        self.execute_openfoam_command("surfaceFeatures", dir_case, openfoam_environment, "surfaceFeatures.log", "surfaceFeaturesDict")?;

        if self.stop_flag.load(Ordering::SeqCst) {
            return Ok(());
        }

        let cores = runner::read_cores_from_case(dir_case)
            .map_err(|e| GenericError::IOError(e.to_string()))?;
        runner::verify_cpus_number(cores)
            .map_err(|e| GenericError::InvalidConfiguration(e.to_string()))?;

        if cores == 1 {
            self.execute_openfoam_command("snappyHexMesh -overwrite", dir_case, openfoam_environment, "snappyHexMesh.log", "snappyHexMeshDict")?;
        } else {
            self.execute_openfoam_command("decomposePar -force", dir_case, openfoam_environment, "decomposePar.log", "decomposeParDict")?;

            let snappy_command = format!("mpirun -np {} --bind-to core --map-by core --report-bindings -mca orte_base_help_aggregate 0 snappyHexMesh -overwrite -parallel", cores);
            self.execute_openfoam_command(&snappy_command, dir_case, openfoam_environment, "snappyHexMesh.log", "snappyHexMeshDict")?;
                
            self.execute_openfoam_command("reconstructPar -withZero", dir_case, openfoam_environment, "reconstructPar.log", "decomposeParDict")?;

            runner::clean_processors_directories(dir_case)
                .map_err(|e| GenericError::IOError(e.to_string()))?;
        }

        self.execute_openfoam_command("checkMesh", dir_case, openfoam_environment, "checkMesh.log", "meshQualityDict")?;

        Ok(())
    }

    fn write_case_report(&self, case_directory: &Path) -> io::Result<()> {
        let logs_directory = case_directory.join("logs");

        let snappy_path = logs_directory.join("snappyHexMesh.log");
        let checkmesh_path = logs_directory.join("checkMesh.log");
        let snappy_report = SnappyReport::get_log_information(&snappy_path);

        let check_mesh_report = CheckMeshReport::get_checkmesh_log_information(&checkmesh_path);

        CaseReportWriter::write_to_case_dir(logs_directory.as_path(), snappy_report.as_ref().ok(), check_mesh_report.as_ref().ok())?;

        let mut buffer: Vec<u8> = Vec::new();
        CaseReportWriter::report_content(case_directory, &mut buffer, snappy_report.as_ref().ok(), check_mesh_report.as_ref().ok())?;

        match String::from_utf8(buffer) {
            Ok(string) => self.notify(Message::Log(string)),
            Err(_) => self.notify(Message::Error(SystemFailureError("No se pudo generar el log".to_string()))),
        }

        Ok(())
    }

    pub(super) fn mesh_single_case(&self, case_dir: &Path, openfoam_environment: &Path) -> Result<(), GenericError> {
        self.run_case_openfoam(case_dir, openfoam_environment)?;

        *lock(&self.running_pid) = None;

        if self.stop_flag.load(Ordering::SeqCst) {
            return Err(GenericError::Stopped);
        }

        self.write_case_report(case_dir)
            .map_err(|e| GenericError::IOError(e.to_string()))
    }

    // Executes the meshing process for every case in every directory
    // If the directory is not prepared for executing a meshing process in it, it continues to the next one
    pub(super) fn process_directories(
        &self,
        configurations_dir: &Path,
        openfoam_environment: &Path,
    ) -> io::Result<(usize, usize)> {
        let mut succeeded = 0;
        let mut failed = 0;

        for entry in fs::read_dir(configurations_dir)? {
            if self.stop_flag.load(Ordering::SeqCst) {
                break;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    self.notify(Message::Error(GenericError::IOError(error.to_string())));
                    continue;
                }
            };

            let entry_path = entry.path();

            let file_type = match entry.file_type() {
                Ok(ft) => ft,
                Err(error) => {
                    let msg = format!("No se pudo obtener el tipo de {:?}: {}", entry_path, error);
                    self.notify(Message::Error(GenericError::IOError(msg)));
                    self.notify(Message::Log(format!("No se pudo mallar el caso: {:?}", entry_path)));
                    continue;
                }
            };

            if !file_type.is_dir() {
                continue;
            }

            match self.mesh_single_case(&entry_path, openfoam_environment) {
                Ok(()) => succeeded += 1,
                Err(GenericError::Stopped) => break,
                Err(e) => {
                    failed += 1;
                    let msg = format!("La ejecución en la carpeta {:?} falló por el motivo: {}", entry_path, e);
                    self.notify(Message::Error(GenericError::CommandFailure(msg)));
                    self.notify(Message::Log(format!("No se pudo mallar el caso: {:?}", entry_path)));
                }
            }
        }

        Ok((succeeded, failed))
    }

    pub(super) fn clean_current_case_directory(case_directory: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
        for target in ["constant", "system", "0", "logs"] {
            let target_path = case_directory.join(target);
            if target_path.is_dir() {
                fs::remove_dir_all(&target_path)?;
            }
        }

        Ok(())
    }
}


#[cfg(test)]
mod tests {
    use std::{thread, time::Duration};

    use super::*;

    #[test]
    fn test_se_puede_mallar() {
        let kernel = Kernel::new(PathBuf::from("/home/juan-dionesalvi/Documents/FiubaMesh/case_openfoam/"), PathBuf::from("/opt/openfoam14/etc/bashrc"), None);
        assert!(kernel.load_stl_file(PathBuf::from("/home/juan-dionesalvi/Documents/UBA/2026-2C/Taller/262C-Rusteze/FiubaMesh/helice.stl")).is_ok());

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
        assert!(kernel.generate_case_manually(manual_params, advanced_params).is_ok());
    
        assert!(kernel.mesh_case_openfoam().is_ok());
    }

    #[test]
    fn test_no_se_puede_lanzar_dos_operaciones_simultaneamente() {
        let kernel = Kernel::new(PathBuf::from("/home/juan-dionesalvi/Documents/FiubaMesh/case_openfoam/"), PathBuf::from("/opt/openfoam14/etc/bashrc"), None);
        assert!(kernel.load_stl_file(PathBuf::from("/home/juan-dionesalvi/Documents/UBA/2026-2C/Taller/262C-Rusteze/FiubaMesh/helice.stl")).is_ok());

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

        thread::scope(|s| {
            let handle = s.spawn(|| {
                kernel.generate_case_manually(manual_params, advanced_params)
            });

            thread::sleep(Duration::from_millis(500));

            assert_eq!(kernel.mesh_case_openfoam(), Err(GenericError::Busy));

            assert!(handle.join().unwrap().is_ok());
        });
    }
}