use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;

use crate::analysis::geometry_report::GeometryReport;
use crate::kernel::GenericError;
use crate::mesh::{SurfaceMesh, StlParser};

pub enum GeometryState {
    Empty,
    Loading,
    Loaded(GeometryReport),
    Failed(GenericError),
}

pub struct GeometrySlot {
    pub generation: u64,

    pub state: GeometryState,
    pub stl_path: Option<PathBuf>,
    pub surface_mesh: Option<SurfaceMesh>,
}

impl GeometrySlot {
    pub fn new() -> Self {
        Self {
            generation: 0,
            state: GeometryState::Empty,
            stl_path: None,
            surface_mesh: None,
        }
    }
}

pub fn spawn_stl_load(path: PathBuf, slot: Arc<Mutex<GeometrySlot>>) {
    let my_generation = {
        let mut s = slot.lock().unwrap();
        s.generation += 1;
        s.state = GeometryState::Loading;
        s.generation
    };

    thread::spawn(move || {
        let result = load_stl_blocking(&path);

        let mut s = slot.lock().unwrap();

        if my_generation != s.generation {
            return;
        }

        match result {
            Ok((surface_mesh, report)) => {
                s.stl_path = Some(path);
                s.surface_mesh = Some(surface_mesh);
                s.state = GeometryState::Loaded(report);
            }
            Err(e) => s.state = GeometryState::Failed(e),
        }
    });
}

fn load_stl_blocking(path: &PathBuf) -> Result<(SurfaceMesh, GeometryReport), GenericError> {
    let (surface_mesh, topology, _load_report) = StlParser::load_stl(path, None)
        .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;

    let report = GeometryReport::new(&surface_mesh, &topology)
        .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;

    Ok((surface_mesh, report))
}