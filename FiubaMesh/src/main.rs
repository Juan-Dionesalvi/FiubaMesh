mod mesh;
mod analysis;
mod engine;
mod generic_error;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::analysis::geometry_report::{self, GeometryReport};
use crate::engine::mesher_params::MesherParams;
use crate::mesh::stl_parser::{StlParser};
use crate::mesh::{LoadReport, SurfaceMesh, Topology};
use crate::engine::user_inputs::{self, UserInputs};
use generic_error::GenericError;

fn get_path_from_user_input() -> PathBuf {
    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();

    PathBuf::from(input.trim())
}

fn parse_stl(path: &Path) -> Result<(SurfaceMesh, Topology, LoadReport), GenericError> {
    match StlParser::load_stl(path, None) {
        Ok(res) => return Ok(res),
        Err(_) => return Err(GenericError::SystemFailureError)
    }
} 

fn create_geometry_report(surface_mesh: SurfaceMesh, topology: Topology) -> Result<GeometryReport, GenericError> {
    match GeometryReport::new(surface_mesh, topology) {
        Ok(report) => return Ok(report),
        Err(_) => return Err(GenericError::SystemFailureError)
    }
}

fn leer_linea(mensaje: &str) -> Result<String, GenericError> {
    print!("{}", mensaje);
    io::stdout()
        .flush()
        .map_err(|_| GenericError::SystemFailureError)?;

    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|_| GenericError::SystemFailureError)?;

    Ok(input.trim().to_string())
}

fn leer<T: FromStr>(mensaje: &str) -> Result<T, GenericError> {
    leer_linea(mensaje)?
        .parse::<T>()
        .map_err(|_| GenericError::SystemFailureError)
}

pub fn pedir_parametros() -> Result<(Option<f64>, Option<f64>, f64, usize), GenericError> {
    let opcion = leer_linea("Especificar espesor (1 = espesor inicial, 2 = espesor final): ")?;

    let (initial_layer_thickness, final_layer_thickness) = match opcion.as_str() {
        "1" => (Some(leer::<f64>("Espesor inicial: ")?), None),
        "2" => (None, Some(leer::<f64>("Espesor final: ")?)),
        _ => return Err(GenericError::SystemFailureError),
    };

    let expansion_ratio = leer::<f64>("Expansion ratio: ")?;
    let n_layers = leer::<usize>("Número de capas: ")?;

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
        Err(_) => return Err(GenericError::SystemFailureError),
    }
}

fn get_mesher_params(user_inputs: &UserInputs, geometry_report: &GeometryReport) -> Result<MesherParams, GenericError> {
    match MesherParams::new(user_inputs, geometry_report) {
        Ok(mesher_params) => return Ok(mesher_params),
        Err(_) => return Err(GenericError::SystemFailureError),
    }
}

fn main() -> Result<(), GenericError> {
    let path = get_path_from_user_input();
    
    let (surface_mesh, topology, load_report) = parse_stl(&path)?;

    let geometry_report = create_geometry_report(surface_mesh, topology)?;
    
    let user_inputs = get_user_inputs()?;

    let mesher_params = get_mesher_params(&user_inputs, &geometry_report)?;

    Ok(())
}
