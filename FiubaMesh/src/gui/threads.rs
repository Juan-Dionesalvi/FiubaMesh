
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

pub const CARPETA_CASO: &str = "./case_openfoam";


pub fn iniciar_preparacion(
    emisor: Sender<String>,
    stl_path: PathBuf,
    initial_thick: Option<f64>,
    final_thick: Option<f64>,
    n_layers: usize,
    exp_ratio: f64,
) {
    thread::spawn(move || {
        let preparar = || -> Result<(), String> {
            emisor.send("Parseando STL...".to_string()).unwrap();
            let (surface_mesh, topology, _) = parse_stl(&stl_path)
                .map_err(|e| format!("Error en parse_stl: {:?}", e))?;

            emisor.send("Calculando parámetros...".to_string()).unwrap();
            let geometry_report = create_geometry_report(&surface_mesh, &topology)
                .map_err(|e| format!("Error en geometry_report: {:?}", e))?;
            let user_inputs = UserInputs::new(final_thick, initial_thick, n_layers, exp_ratio)
                .map_err(|e| format!("Error en UserInputs: {:?}", e))?;
            let mesher_params = get_mesher_params(&user_inputs, &geometry_report)
                .map_err(|e| format!("Error en MesherParams: {:?}", e))?;

            emisor.send("Escribiendo el caso de OpenFOAM...".to_string()).unwrap();
            let out_dir = PathBuf::from(CARPETA_CASO);
            write_case(&mesher_params, &stl_path, &out_dir, &surface_mesh)
                .map_err(|e| format!("Error escribiendo el caso: {:?}", e))?;

            print_mesher_params(&mesher_params);

            Ok(())
        };

        match preparar() {
            Ok(_) => emisor.send("FASE1_LISTA".to_string()).unwrap(),
            Err(e) => emisor.send(format!("ERROR:{}", e)).unwrap(),
        }
    });
}

pub fn iniciar_mallado(emisor: Sender<String>) {
    thread::spawn(move || {
        let out_dir = PathBuf::from(CARPETA_CASO);
        match run_case(&out_dir, &emisor) {
            Ok(_) => emisor.send("DONE:¡Mallado completado exitosamente!".to_string()).unwrap(),
            Err(e) => emisor.send(format!("ERROR:Error ejecutando OpenFOAM: {:?}", e)).unwrap(),
        }
    });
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