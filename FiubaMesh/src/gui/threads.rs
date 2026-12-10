/*use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;

use crate::analysis::geometry_report::GeometryReport;
use crate::engine::mesher_params::MesherParams;
use crate::engine::program_inputs::ProgramInputs;
use crate::engine::user_inputs::UserInputs;
use crate::foam::runner::run_case;
use crate::foam::runner_errors::RunnerError;
use crate::foam::writer::write_case;
use crate::foam::queue;
use crate::generic_error::GenericError;
use crate::mesh::stl_parser::StlParser;
use crate::mesh::{LoadReport, SurfaceMesh, Topology};
use crate::run_report::case_report_writer::CaseReportWriter;
use crate::run_report::{CheckMeshReport, SnappyReport};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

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

pub enum LayerInputs {
    Manual {
        initial_thickness: Option<f64>,
        final_thickness: Option<f64>,
        n_layers: usize,
        exp_ratio: f64,
    },
    SemiAutomatic {
        reynolds_number: f64,
        initial_layer_thickness: f64,
        boundary_layer_length: f64,
    },
}

// Returns true if a case was already generated in case_directory
pub fn case_generated(case_directory: &Path) -> bool {
    Path::new(case_directory).join("system").exists()
}

// Messages sent from the worker threads to the GUI (handled in MyApp::process_messages)
#[derive(Debug)]
pub enum Message {
    // Status text shown in the window
    Progress(String),
    // OpenFOAM command being run (debug console, shown after a "$")
    Command(String),
    // The case files were generated
    CaseReady,
    // Meshing finished successfully
    MeshingFinished,
    // Something failed, with the reason
    Error(String),
    // Plain line for the debug console
    Log(String),
    // Clears the history
    Clear,
    // Process interrupted by user
    Stopped,
    // The STL finished loading. `request` identifies which load it answers
    StlLoaded { request: u64, result: Result<LoadedStl, String> },
}
// Advanced settings chosen by the user. None means automatic
pub struct MeshOptions {
    pub max_cells: Option<usize>,
    pub cores: usize,
    pub domain: Option<[[f64; 3]; 2]>,
    pub min_cells_at_bbox_axis: Option<usize>,
    pub base_cell_size: Option<f64>,
    pub refined_cell_size: Option<f64>,
    pub high_quality_mesh: bool,
    pub tbl_coverage: Option<f64>,
}

// Starts a thread that parses the STL and builds its geometry report
// Sends StlLoaded when done. Returns Err only if the thread could not be started
pub fn start_stl_load(
    sender: Sender<Message>,
    request: u64,
    stl_path: PathBuf,
) -> Result<(), String> {
    start_thread("stl_load", move || {
        let load = || -> Result<LoadedStl, String> {
            let (surface_mesh, topology, load_report) =
                parse_stl(&stl_path).map_err(|e| format!("Error en parse_stl: {:?}", e))?;
            let geometry_report = create_geometry_report(&surface_mesh, &topology)
                .map_err(|e| format!("Error en geometry_report: {:?}", e))?;
            Ok(LoadedStl {
                surface_mesh,
                geometry_report,
                load_lines: load_report_lines(load_report),
            })
        };
        send_final(&sender, Message::StlLoaded { request, result: load() });
    })
}

// Starts a thread that parses the STL, computes the mesher parameters and writes the OpenFOAM case files
// Sends CaseReady when done or Error if something fails. Returns Err only if the thread could not be started
pub fn start_config(
    case_directory: PathBuf,
    sender: Sender<Message>,
    stl_path: PathBuf,
    loaded: Arc<LoadedStl>,
    layer_inputs: LayerInputs,
    options: MeshOptions,
) -> Result<(), String> {
    start_thread("config", move || {
        let prepare = || -> Result<(), String> {

            send(&sender, Message::Progress("Calculando parámetros...".to_string()))?;
            let mesher_params =
                get_mesher_params(&loaded.geometry_report, layer_inputs, &options)
                    .map_err(|e| format!("Error en MesherParams: {:?}", e))?;

            send(
                &sender,
                Message::Progress("Escribiendo el caso de OpenFOAM...".to_string()),
            )?;

            let out_dir = PathBuf::from(case_directory);
            write_case(&mesher_params, &stl_path, &out_dir, &loaded.surface_mesh, options.cores)
            .map_err(|e| format!("Error escribiendo el caso: {:?}", e))?;

            Ok(())
        };

        let result = match prepare() {
            Ok(()) => Message::CaseReady,
            Err(e) => Message::Error(e),
        };
        send_final(&sender, result);
    })
}


fn write_case_report(case_directory: &PathBuf) -> io::Result<()>{
    let snappy_path = case_directory.join("snappyHexMesh.log");
    let checkmesh_path = case_directory.join("checkMesh.log");
    let snappy_report = SnappyReport::get_log_information(&snappy_path);
    let check_mesh_report = CheckMeshReport::get_checkmesh_log_information(&checkmesh_path);

    CaseReportWriter::write_to_case_dir(case_directory, snappy_report.as_ref().ok(), check_mesh_report.as_ref().ok())?;
    Ok(())
}

// Starts a thread that runs OpenFOAM on the generated case and then sends the mesh report to the debug console
// Sends MeshingFinished when done or Error if something fails
pub fn start_meshing(sender: Sender<Message>, case_directory: PathBuf, openfoam_environment: PathBuf, stop: Arc<AtomicBool>) -> Result<(), String> {
    start_thread("meshing", move || {
        let _ = send(&sender, Message::Clear);
        let out_dir = PathBuf::from(&case_directory);
        let openfoam = PathBuf::from(&openfoam_environment);
        let result = match run_case(&out_dir, &openfoam, &sender, &stop) {
            Ok(_) => {
                send_mesh_results(&sender, &case_directory);
                let _ = write_case_report(&case_directory);
                Message::MeshingFinished
            },
            Err(RunnerError::StoppedByUser) => Message::Stopped,
            Err(e) => Message::Error(format!("Error ejecutando OpenFOAM: {}", e)),
        };

        send_final(&sender, result);
    })
}

// Starts a thread that meshes every case folder inside root, one after another
// Stops before the next case when the stop flag is raised
pub fn start_batch_meshing(
    sender: Sender<Message>,
    root: PathBuf,
    openfoam_environment: PathBuf,
    stop: Arc<AtomicBool>,
) -> Result<(), String> {
    start_thread("batch_meshing", move || {
        let result = match queue::queue_mesh(&root, &openfoam_environment, &sender, &stop) {
            Ok(()) if stop.load(Ordering::SeqCst) => Message::Stopped,
            Ok(()) => Message::MeshingFinished,
            Err(e) => Message::Error(format!("Error: no se pudo leer la carpeta: {}", e)),
        };
        send_final(&sender, result);
    })
}

// Spawns a named thread. Returns Err instead of panicking if the system cannot create it
fn start_thread(nombre: &str, trabajo: impl FnOnce() + Send + 'static) -> Result<(), String> {
    thread::Builder::new()
        .name(nombre.to_string())
        .spawn(trabajo)
        .map(|_| ())
        .map_err(|e| format!("Error: no se pudo iniciar el proceso ({})", e))
}

// Sends a message to the GUI. Fails only if the window was already closed
fn send(sender: &Sender<Message>, message: Message) -> Result<(), String> {
    sender
        .send(message)
        .map_err(|_| "La interfaz se cerró".to_string())
}

// Sends the last message of a thread. If the window is closed nobody is waiting, so it only prints to the terminal
fn send_final(sender: &Sender<Message>, message: Message) {
    if let Err(e) = send(sender, message) {
        eprintln!("No se pudo enviar el resultado final: {}", e);
    }
}

fn parse_stl(path: &Path) -> Result<(SurfaceMesh, Topology, LoadReport), GenericError> {
    println!("Parsing stl");
    match StlParser::load_stl(path, None) {
        Ok(res) => Ok(res),
        Err(e) => Err(GenericError::SystemFailureError(e.to_string())),
    }
}

fn create_geometry_report(
    surface_mesh: &SurfaceMesh,
    topology: &Topology,
) -> Result<GeometryReport, GenericError> {
    println!("Creating geometry report");
    match GeometryReport::new(surface_mesh, topology) {
        Ok(report) => Ok(report),
        Err(e) => Err(GenericError::SystemFailureError(e.to_string())),
    }
}

// Returns the mesher parameters for the STL from the layer inputs and the advanced options
// Uses the manual or the semi automatic calculation depending on layer_inputs
fn get_mesher_params(
    geometry_report: &GeometryReport,
    layer_inputs: LayerInputs,
    options: &MeshOptions,
) -> Result<MesherParams, GenericError> {
    let program_inputs = match ProgramInputs::new(
        options.max_cells,
        options.cores,
        options.high_quality_mesh,
        options.min_cells_at_bbox_axis,
        options.base_cell_size,
        options.refined_cell_size,
        options.domain,
    ) {
        Ok(value) => value,
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string())),
    };

    let tbl_coverage = get_adjusted_tbl_coverage(options.tbl_coverage);

    match layer_inputs {
        LayerInputs::Manual {
            initial_thickness,
            final_thickness,
            n_layers,
            exp_ratio,
        } => {
            let user_inputs =
                UserInputs::new(initial_thickness, final_thickness, n_layers, exp_ratio).map_err(
                    |e| GenericError::SystemFailureError(format!("Error en UserInputs: {:?}", e)),
                )?;
            MesherParams::new(&user_inputs, geometry_report, &program_inputs)
                .map_err(|e| GenericError::SystemFailureError(e.to_string()))
        }
        LayerInputs::SemiAutomatic {
            reynolds_number,
            initial_layer_thickness,
            boundary_layer_length,
        } => MesherParams::with_semi_automatic_inputs(
            reynolds_number,
            initial_layer_thickness,
            boundary_layer_length,
            tbl_coverage,
            geometry_report,
            &program_inputs,
        )
        .map_err(|e| GenericError::SystemFailureError(e.to_string())),
    }
}

fn get_adjusted_tbl_coverage(tbl_coverage: Option<f64>) -> Option<f64> {
    tbl_coverage.map(|val| val / 100.0)
}

fn send_mesh_results(sender: &Sender<Message>, case_directory: &Path) {
    let lines = match print_mesh_results(case_directory) {
        Ok(lines) => lines,
        Err(e) => vec![format!("No se pudo leer el reporte del mallado: {}", e)],
    };

    let _ = send(
        sender,
        Message::Log("--- Resultados del mallado ---".to_string()),
    );
    for line in lines {
        if send(sender, Message::Log(line)).is_err() {
            break;
        }
    }
}

fn send_load_report(sender: &Sender<Message>, load_report: LoadReport) {
    let _ = send(sender, Message::Log("--- Reporte de carga del STL ---".to_string()));

    for line in load_report_lines(load_report) {
        if send(sender, Message::Log(line)).is_err() {
            break;
        }
    }
}

fn print_mesh_results(case_directory: &Path) -> io::Result<Vec<String>> {
    let path = case_directory.join("snappyHexMesh.log");
    let report = SnappyReport::get_log_information(&path)?;
    let mut lines = Vec::new();

    if let Some(finished_ok) = report.get_finished_ok() {
        let text = if finished_ok {
            "El mallado finalizó exitosamente"
        } else {
            "El mallado no finalizó exitosamente"
        };
        lines.push(text.to_string());
    }

    if let Some(total_time) = report.get_total_time() {
        lines.push(format!("El mallado duró: {} segundos", total_time));
    }

    if let Some(illegal_faces) = report.get_illegal_faces() {
        lines.push(format!("Hubo {} caras ilegales", illegal_faces));
    }

    if let Some(layers_report) = report.get_layers_report() {
        lines.push(format!(
            "{:<10} {:<8} {:<7} {:<9} {}",
            "regiones", "caras", "capas", "espesor", "porcentaje del objetivo"
        ));
        for patch in layers_report {
            lines.push(format!(
                "{:<10} {:<8} {:<7} {:<9} {}",
                patch.get_patch_name(),
                patch.get_total_faces(),
                patch.get_total_layers(),
                patch.get_thickness_m(),
                patch.get_thickness_pct()
            ));
        }
    }

    Ok(lines)
}

fn load_report_lines(load_report: LoadReport) -> Vec<String> {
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
*/