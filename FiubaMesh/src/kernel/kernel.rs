use crate::kernel::threads::{self, GeometryState};

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct Kernel {
    case_directory: PathBuf,

    geometry: Arc<Mutex<GeometryState>>,
}

impl Kernel {
    pub fn new(case_path: &str) -> Kernel {
        Kernel {
            case_directory: PathBuf::from(case_path),
            geometry: Arc::new(Mutex::new(GeometryState::Empty)),
        }
    }

    pub fn load_stl_file(&self, stl_path: &str) {
        threads::spawn_stl_load(PathBuf::from(stl_path), Arc::clone(&self.geometry));
    }
}