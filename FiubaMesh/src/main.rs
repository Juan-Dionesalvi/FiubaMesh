mod mesh;
mod analysis;
mod engine;
mod generic_error;
mod foam;
mod meshing_queue;
mod run_report;

use crate::engine::program_inputs::ProgramInputs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::analysis::geometry_report::{GeometryReport};
use crate::engine::mesher_params::MesherParams;
use crate::foam::writer::write_case;
use crate::foam::runner::run_case;
use crate::mesh::stl_parser::{StlParser};
use crate::mesh::{LoadReport, SurfaceMesh, Topology, load_report, orientation_corrector};
use crate::engine::user_inputs::{UserInputs};
use crate::meshing_queue::queue::queue_mesh;
use crate::run_report::SnappyReport;
use generic_error::GenericError;

fn get_path_from_user_input() -> PathBuf {
    print!("Ingrese la ruta del archivo STL del objeto a mallar: ");
    let _ = io::stdout().flush();

    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();

    PathBuf::from(input.trim())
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

fn read_line(mensaje: &str) -> Result<String, GenericError> {
    print!("{}", mensaje);
    io::stdout()
        .flush()
        .map_err(|_| GenericError::SystemFailureError("Error produced while flushin stdout".to_string()))?;

    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|_| GenericError::SystemFailureError("Error produced while reading stdin".to_string()))?;

    Ok(input.trim().to_string())
}

fn read<T: FromStr>(mensaje: &str) -> Result<T, GenericError> {
    read_line(mensaje)?
        .parse::<T>()
        .map_err(|_| GenericError::SystemFailureError("Error produced casting users input".to_string()))
}

pub fn pedir_parametros() -> Result<(Option<f64>, Option<f64>, f64, usize), GenericError> {
    let opcion = read_line("Especificar espesor (1 = espesor inicial, 2 = espesor final): ")?;

    let (initial_layer_thickness, final_layer_thickness) = match opcion.as_str() {
        "1" => (Some(read::<f64>("Espesor inicial: ")?), None),
        "2" => (None, Some(read::<f64>("Espesor final: ")?)),
        _ => return Err(GenericError::SystemFailureError("Invalid option, choose 1 or 2 next time".to_string())),
    };

    let expansion_ratio = read::<f64>("Expansion ratio: ")?;
    let n_layers = read::<usize>("Número de capas: ")?;

    Ok((
        initial_layer_thickness,
        final_layer_thickness,
        expansion_ratio,
        n_layers,
    ))
}

fn get_user_inputs() -> Result<UserInputs, GenericError> {
    let (initial_layer_thickness, final_layer_thickness, expansion_ratio, n_layers) = pedir_parametros()?;
    match UserInputs::new(initial_layer_thickness, final_layer_thickness, n_layers, expansion_ratio) {
        Ok(user_inputs) => return Ok(user_inputs),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string())),
    }
}

fn get_mesher_params(user_inputs: &UserInputs, geometry_report: &GeometryReport) -> Result<MesherParams, GenericError> {
    println!("Calculating mesher parameters");
    
    let program_inputs = match ProgramInputs::new(Some(9_500_000), 4, false, None, None, None, None) {
        Ok(inputs) => inputs,
        Err(error) => return Err(GenericError::SystemFailureError(error.to_string())),
    };
    
    match MesherParams::new(user_inputs, geometry_report, &program_inputs) {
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

fn ask_binary_option(question: &str) -> bool {
    let prompt = format!("{} (y/n): ", question);

    loop {
        let answer = read_line(&prompt).expect("Error leyendo el input del usuario");

        match answer.trim().to_lowercase().as_str() {
            "y" => return true,
            "n" => return false,
            _ => println!("Respuesta inválida. Por favor ingrese 'y' o 'n'."),
        }
    }
}

fn print_mesh_results() -> io::Result<()> {
    let path = Path::new("case_openfoam/snappyHexMesh.log");
    let report =  SnappyReport::get_log_information(path)?;

    if let Some(finished_ok) = report.get_finished_ok() {
        if finished_ok {
            println!("El mallado finalizó exitosamente");
        } else {
            println!("El mallado no finalizó exitosamente");
        }
    }

    if let Some(total_time) = report.get_total_time() {
        println!("El mallado duró: {} segundos", total_time);
    }

    if let Some(illegal_faces) = report.get_illegal_faces() {
        println!("Hubo {} caras ilegales", illegal_faces);
    }

    if let Some(layers_report) = report.get_layers_report() {
        println!("{:<10} {:<8} {:<7} {:<9} {}", "regiones", "caras", "capas", "espesor", "porcentaje del objetivo");
        for patch in layers_report {
            println!("{:<10} {:<8} {:<7} {:<9} {}",
                patch.get_patch_name(),
                patch.get_total_faces(),
                patch.get_total_layers(),
                patch.get_thickness_m(),
                patch.get_thickness_pct()
            )
        }

    }

    Ok(())
}

fn print_load_report_information(load_report: LoadReport){
    let triangles_removed = load_report.degenerate_removed();
    
    let orientation_corrected = load_report.orientation_fixed();

    let vertex_welded = load_report.welded_with_tolerance();

    println!("");

    println!("Se soldaron {} vértices", vertex_welded);

    println!("Se eliminaron {} triángulos durante la soldadura", triangles_removed);

    if orientation_corrected {
        println!("Se corrigió la orientación de algunos triángulos");
    } else {
        println!("No se corrigió la orientación de ningún triángulo");
    }
} 

fn main() -> Result<(), GenericError> {
    if ask_binary_option("¿Desea ejecutar un mallado en cola?") {
        queue_mesh();
    } else {
        let path = get_path_from_user_input();
        
        let (surface_mesh, topology, load_report) = parse_stl(&path)?;
    
        let geometry_report = create_geometry_report(&surface_mesh, &topology)?;
        
        let user_inputs = get_user_inputs()?;
    
        let mesher_params = get_mesher_params(&user_inputs, &geometry_report)?;
    
        print_load_report_information(load_report);
        print_mesher_params(&mesher_params);
    
        let out_dir = PathBuf::from("./case_openfoam");
        write_case(&mesher_params, &path, &out_dir, &surface_mesh)
        .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;
    
        drop(surface_mesh);
        drop(topology);
        drop(geometry_report);
        
        if ask_binary_option("¿Desea ejecutar OpenFOAM para generar la malla?") {
            println!("Iniciando OpenFOAM...");
            run_case(&out_dir)
            .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;
            let _ = print_mesh_results();
        } else {
            println!("Ejecución cancelada. Los archivos de configuración se encuentran en la carpeta 'case_openfoam'.");
        }
    }

    Ok(())
}
