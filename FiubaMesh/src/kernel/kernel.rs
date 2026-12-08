use crate::kernel::threads::{self, GeometrySlot};

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub struct Kernel {
    case_directory: PathBuf,

    geometry: Arc<Mutex<GeometrySlot>>,
}

impl Kernel {
    pub fn new(case_path: &str) -> Kernel {
        Kernel {
            case_directory: PathBuf::from(case_path),
            geometry: Arc::new(Mutex::new(GeometrySlot::new())),
        }
    }

    pub fn load_stl_file(&self, stl_path: &str) {
        threads::spawn_stl_load(PathBuf::from(stl_path), Arc::clone(&self.geometry));
    }
}