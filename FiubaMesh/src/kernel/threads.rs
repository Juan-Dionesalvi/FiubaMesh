use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use crate::analysis::geometry_report::GeometryReport;
use crate::kernel::GenericError;
use crate::mesh::StlParser;

pub enum GeometryState {
    Empty,
    Loading,
    Loaded(GeometryReport),
    Failed(GenericError),
}

pub fn spawn_stl_load(path: PathBuf, state: Arc<Mutex<GeometryState>>) {
    *state.lock().unwrap() = GeometryState::Loading;

    thread::spawn(move || {
        let result = load_stl_blocking(&path);

        *state.lock().unwrap() = match result {
            Ok(report) => GeometryState::Loaded(report),
            Err(e) => GeometryState::Failed(e),
        };
    });
}

fn load_stl_blocking(path: &PathBuf) -> Result<GeometryReport, GenericError> {
    let (surface_mesh, topology, _load_report) = StlParser::load_stl(path, None)
        .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;

    GeometryReport::new(&surface_mesh, &topology)
        .map_err(|e| GenericError::SystemFailureError(e.to_string()))
}