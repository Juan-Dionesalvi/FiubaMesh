use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;

use crate::analysis::geometry_report::GeometryReport;
use crate::engine::mesher_params::MesherParams;
use crate::engine::program_inputs::ProgramInputs;
use crate::engine::user_inputs::UserInputs;
use crate::foam::runner::run_case;
use crate::foam::writer::write_case;
use crate::generic_error::GenericError;
use crate::mesh::stl_parser::StlParser;
use crate::mesh::{LoadReport, SurfaceMesh, Topology};
use crate::meshing_queue::queue;
use crate::run_report::SnappyReport;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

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

pub const CASE_FOLDER: &str = "./case_openfoam";
pub fn case_generated() -> bool {
    Path::new(CASE_FOLDER).join("system").exists()
}

#[derive(Debug)]
pub enum Message {
    Progress(String),
    Command(String),
    CaseReady,
    MeshingFinished,
    Error(String),
    Log(String),
}

pub fn start_config(
    emisor: Sender<Message>,
    stl_path: PathBuf,
    layer_inputs: LayerInputs,
    max_cells: Option<usize>,
    cores: usize,
    domain_min: Option<[f64; 3]>,
    domain_max: Option<[f64; 3]>,
    min_cells_at_bbox_axis: Option<usize>,
    base_cell_size: Option<f64>,
    refined_cell_size: Option<f64>,
    use_fewer_cells: bool,
) -> Result<(), String> {
    start_thread("config", move || {
        let prepare = || -> Result<(), String> {
            send(&emisor, Message::Progress("Parseando STL...".to_string()))?;
            let (surface_mesh, topology, _) =
                parse_stl(&stl_path).map_err(|e| format!("Error en parse_stl: {:?}", e))?;

            send(
                &emisor,
                Message::Progress("Calculando parámetros...".to_string()),
            )?;
            let geometry_report = create_geometry_report(&surface_mesh, &topology)
                .map_err(|e| format!("Error en geometry_report: {:?}", e))?;

            let mesher_params = get_mesher_params(
                &geometry_report,
                layer_inputs,
                max_cells,
                cores,
                domain_min,
                domain_max,
                min_cells_at_bbox_axis,
                base_cell_size,
                refined_cell_size,
                use_fewer_cells,
            )
            .map_err(|e| format!("Error en MesherParams: {:?}", e))?;

            send(
                &emisor,
                Message::Progress("Escribiendo el caso de OpenFOAM...".to_string()),
            )?;
            let out_dir = PathBuf::from(CASE_FOLDER);
            write_case(&mesher_params, &stl_path, &out_dir, &surface_mesh, cores)
                .map_err(|e| format!("Error escribiendo el caso: {:?}", e))?;

            Ok(())
        };

        let result = match prepare() {
            Ok(()) => Message::CaseReady,
            Err(e) => Message::Error(e),
        };
        send_final(&emisor, result);
    })
}

pub fn start_meshing(emisor: Sender<Message>, stop: Arc<AtomicBool>) -> Result<(), String> {
    start_thread("meshing", move || {
        let out_dir = PathBuf::from(CASE_FOLDER);
        let result = match run_case(&out_dir, &emisor, &stop) {
            Ok(_) => {
                send_mesh_results(&emisor);
                Message::MeshingFinished
            }
            Err(e) => Message::Error(format!("Error ejecutando OpenFOAM: {}", e)),
        };

        send_final(&emisor, result);
    })
}
pub fn start_batch_meshing(
    sender: Sender<Message>,
    root: PathBuf,
    stop: Arc<AtomicBool>,
) -> Result<(), String> {
    start_thread("batch_meshing", move || {
        let result = match queue::queue_mesh(&root, &sender, &stop) {
            Ok(()) if stop.load(Ordering::SeqCst) => {
                Message::Error("Error: mallado por lotes detenido por el usuario.".to_string())
            }
            Ok(()) => Message::MeshingFinished,
            Err(e) => Message::Error(format!("Error: no se pudo leer la carpeta: {}", e)),
        };
        send_final(&sender, result);
    })
}

fn start_thread(nombre: &str, trabajo: impl FnOnce() + Send + 'static) -> Result<(), String> {
    thread::Builder::new()
        .name(nombre.to_string())
        .spawn(trabajo)
        .map(|_| ())
        .map_err(|e| format!("Error: no se pudo iniciar el proceso ({})", e))
}
fn send(emisor: &Sender<Message>, message: Message) -> Result<(), String> {
    emisor
        .send(message)
        .map_err(|_| "La interfaz se cerró".to_string())
}
fn send_final(emisor: &Sender<Message>, message: Message) {
    if let Err(e) = send(emisor, message) {
        eprintln!("No se pudo enviar el resultado final: {}", e);
    }
}

fn parse_stl(path: &Path) -> Result<(SurfaceMesh, Topology, LoadReport), GenericError> {
    println!("Parsing stl");
    match StlParser::load_stl(path, None) {
        Ok(res) => return Ok(res),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string())),
    }
}

fn create_geometry_report(
    surface_mesh: &SurfaceMesh,
    topology: &Topology,
) -> Result<GeometryReport, GenericError> {
    println!("Creating geometry report");
    match GeometryReport::new(surface_mesh, topology) {
        Ok(report) => return Ok(report),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string())),
    }
}

fn get_mesher_params(
    geometry_report: &GeometryReport,
    layer_inputs: LayerInputs,
    max_cells: Option<usize>,
    cores: usize,
    domain_min: Option<[f64; 3]>,
    domain_max: Option<[f64; 3]>,
    min_cells_at_bbox_axis: Option<usize>,
    base_cell_size: Option<f64>,
    refined_cell_size: Option<f64>,
    use_fewer_cells: bool,
) -> Result<MesherParams, GenericError> {
    let domain = domain_min.zip(domain_max).map(|(min, max)| [min, max]);

    let program_inputs = match ProgramInputs::new(
        max_cells,
        cores,
        !use_fewer_cells,
        min_cells_at_bbox_axis,
        base_cell_size,
        refined_cell_size,
        domain,
    ) {
        Ok(value) => value,
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string())),
    };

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
        } => MesherParams::with_automatic_inputs(
            reynolds_number,
            initial_layer_thickness,
            boundary_layer_length,
            None,
            geometry_report,
            &program_inputs,
        )
        .map_err(|e| GenericError::SystemFailureError(e.to_string())),
    }
}
fn send_mesh_results(emisor: &Sender<Message>) {
    let lines = match print_mesh_results() {
        Ok(lines) => lines,
        Err(e) => vec![format!("No se pudo leer el reporte del mallado: {}", e)],
    };

    let _ = send(
        emisor,
        Message::Log("--- Resultados del mallado ---".to_string()),
    );
    for line in lines {
        if send(emisor, Message::Log(line)).is_err() {
            break;
        }
    }
}

fn print_mesh_results() -> io::Result<Vec<String>> {
    let path = Path::new("case_openfoam/snappyHexMesh.log");
    let report = SnappyReport::get_log_information(path)?;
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
