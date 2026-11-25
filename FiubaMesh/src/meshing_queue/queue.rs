use std::path::{Path};
use std::{io, fs};
use crate::gui::threads::Message;
use crate::foam::runner::run_case;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;



fn process_directories(path: &Path, sender: &Sender<Message>, stop: &AtomicBool) -> io::Result<()> {

    for entry in fs::read_dir(path)? {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                eprintln!("Error al leer una entrada de {:?}: {}", path, e);
                continue;
            }
        };

        let entry_path = entry.path();

        let file_type = match entry.file_type() {
            Ok(ft) => ft,
            Err(e) => {
                eprintln!("No se pudo obtener el tipo de {:?}: {}", entry_path, e);
                continue;
            }
        };

        if file_type.is_dir() {
            let entry_path = entry.path();

            if let Err(e) = run_case(&entry_path, sender, stop) {
                eprintln!("La ejecución en la carpeta {:?} falló por el motivo: {}", entry_path, e);
            }
        }
    }
    Ok(())
}

pub fn queue_mesh(path: &Path, sender: &Sender<Message>, stop: &AtomicBool) -> io::Result<()> {
    

    if let Err(e) = process_directories(path, sender, stop) {
        eprintln!("{}: {}", "Algo salio mal, no se pudo leer el directorio: ", e.to_string());
    }

    Ok(())
}