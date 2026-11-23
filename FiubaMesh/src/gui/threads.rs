
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::thread;

use crate::analysis::geometry_report::GeometryReport;
use crate::engine::mesher_params::MesherParams;
use crate::engine::user_inputs::UserInputs;
use crate::foam::runner::run_case;
use crate::foam::writer::write_case;
use crate::generic_error::GenericError;
use crate::mesh::stl_parser::StlParser;
use crate::mesh::{LoadReport, SurfaceMesh, Topology};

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
}

pub fn start_config(
    emisor: Sender<Message>,
    stl_path: PathBuf,
    initial_thick: Option<f64>,
    final_thick: Option<f64>,
    n_layers: usize,
    exp_ratio: f64,
) -> Result<(), String> {
    start_thread("config", move || {
        let prepare = || -> Result<(), String> {
            send(&emisor, Message::Progress("Parseando STL...".to_string()))?;
            let (surface_mesh, topology, _) = parse_stl(&stl_path)
                .map_err(|e| format!("Error en parse_stl: {:?}", e))?;

            send(&emisor, Message::Progress("Calculando parámetros...".to_string()))?;
            let geometry_report = create_geometry_report(&surface_mesh, &topology)
                .map_err(|e| format!("Error en geometry_report: {:?}", e))?;
            let user_inputs = UserInputs::new(final_thick, initial_thick, n_layers, exp_ratio)
                .map_err(|e| format!("Error en UserInputs: {:?}", e))?;
            let mesher_params = get_mesher_params(&user_inputs, &geometry_report)
                .map_err(|e| format!("Error en MesherParams: {:?}", e))?;

            send(&emisor, Message::Progress("Escribiendo el caso de OpenFOAM...".to_string()))?;
            let out_dir = PathBuf::from(CASE_FOLDER);
            write_case(&mesher_params, &stl_path, &out_dir, &surface_mesh)
                .map_err(|e| format!("Error escribiendo el caso: {:?}", e))?;

            print_mesher_params(&mesher_params);

            Ok(())
        };

        let result = match prepare() {
            Ok(()) => Message::CaseReady,
            Err(e) => Message::Error(e),
        };
        send_final(&emisor, result);
    })
}

pub fn start_meshing(emisor: Sender<Message>) -> Result<(), String> {
    start_thread("meshing", move || {
        let out_dir = PathBuf::from(CASE_FOLDER);
        let result = match run_case(&out_dir, &emisor) {
            Ok(_) => Message::MeshingFinished,
            Err(e) => Message::Error(format!("Error ejecutando OpenFOAM: {:?}", e)),
        };
        send_final(&emisor, result);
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
        eprintln!("No se pudo send el resultado final: {}", e);
    }
}

fn parse_stl(path: &Path) -> Result<(SurfaceMesh, Topology, LoadReport), GenericError> {
    println!("Parsing stl");
    match StlParser::load_stl(path, None) {
        Ok(res) => return Ok(res),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string()))
    }
} 

fn create_geometry_report(surface_mesh: &SurfaceMesh, topology: &Topology) -> Result<GeometryReport, GenericError> {
    println!("Creating geometry report");
    match GeometryReport::new(surface_mesh, topology) {
        Ok(report) => return Ok(report),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string()))
    }
}

fn get_mesher_params(user_inputs: &UserInputs, geometry_report: &GeometryReport) -> Result<MesherParams, GenericError> {
    println!("Calculating mesher parameters");
    match MesherParams::new(user_inputs, geometry_report) {
        Ok(mesher_params) => return Ok(mesher_params),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string())),
    }
}

fn print_mesher_params(mesher_params: &MesherParams) {
    println!();
    println!("==================== PARAMETROS DEL MALLADOR ====================");

    // ---------------- Dominio ----------------
    println!();
    println!("--- DOMINIO (blockMeshDict) ---");
    println!("Vertices (en orden de blockMesh):");
    for (i, v) in mesher_params.domain.vertices.iter().enumerate() {
        println!("  {}: ({} {} {})", i, v[0], v[1], v[2]);
    }
    let [nx, ny, nz] = mesher_params.domain.n_cells;
    println!("Celdas base (nx ny nz): ({} {} {})", nx, ny, nz);
    println!("Total de celdas base: {}", nx * ny * nz);

    // ---------------- Castellated ----------------
    let inside_point = mesher_params.castellated.get_inside_point();
    let max_local_cells = mesher_params.castellated.get_max_local_cells();
    let max_global_cells = mesher_params.castellated.get_max_global_cells();
    let resolve_feature_angle = mesher_params.castellated.get_resolve_feature_angle();


    println!();
    println!("--- CASTELLATED MESH (snappyHexMeshDict) ---");
    println!(
        "locationInMesh:      ({} {} {})",
        inside_point[0], inside_point[1], inside_point[2]
    );
    println!("maxLocalCells:       {}", max_local_cells);
    println!("maxGlobalCells:      {}", max_global_cells);
    println!("resolveFeatureAngle: {}", resolve_feature_angle);

    // ---------------- Snap ----------------
    println!();
    println!("--- SNAP ---");
    println!("includedAngle:       {}", mesher_params.included_angle);

    // ---------------- Capas ----------------
    let expansion_ratio = mesher_params.layers.get_expansion_ratio();
    let final_layer_thickness = mesher_params.layers.get_final_layer_thickness();
    let min_thickness = mesher_params.layers.get_min_thickness();
    let layer_feature_angle = mesher_params.layers.get_feature_angle();

    println!();
    println!("--- CAPAS (addLayersControls) ---");
    println!("expansionRatio:      {}", expansion_ratio);
    println!("finalLayerThickness: {}", final_layer_thickness);
    println!("minThickness:        {}", min_thickness);
    println!("featureAngle:        {}", layer_feature_angle);

    // ---------------- Regiones ----------------
    println!();
    println!("--- REGIONES ({} en total) ---", mesher_params.regions.len());
    for region in &mesher_params.regions {
        let name = region.get_name();
        let min_level = region.get_min_level();
        let max_level = region.get_max_level();
        let n_layers = region.get_n_layers();
        
        println!("Region '{}':", name);
        println!("  refinamiento (level):  ({} {})", min_level, max_level);
        println!("  nSurfaceLayers:        {}", n_layers);
    }

    println!();
    println!("==================================================================");
}