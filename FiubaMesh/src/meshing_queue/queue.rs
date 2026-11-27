use std::path::{Path, PathBuf};
use std::{io, fs};
use std::io::{Error, Write};

use crate::foam::runner::run_case;

// Returns the user's input in the stdin as PathBuf
// Fails if system was not able to read stdin
fn get_path_from_user_input() -> Result<PathBuf, Error> {
    print!("Ingrese la ruta de la carpeta con las subcarpetas de configuracion: ");
    let _ = io::stdout().flush();

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;

    Ok(PathBuf::from(input.trim()))
}

// Executes the meshing process for every case in every directory
// If the directory is not prepared for executing a meshing process in it, it continues to the next one
fn process_directories(path: &Path) -> io::Result<()> {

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

            if let Err(e) = run_case(&entry_path) {
                eprintln!("La ejecución en la carpeta {:?} falló por el motivo: {}", entry_path, e);
            }
        }
    }
    Ok(())
}

// Controls the flow of a starting a meshing queue
pub fn queue_mesh() -> io::Result<()> {
    let path = match get_path_from_user_input() {
        Ok(path) => path,
        Err(e) => {
            eprintln!("{}: {}", "Algo salio mal, no se pudo leer el stdin: ", e.to_string());
            return Ok(()); //temporal, esta porción de codigo deberia ser eliminada al integrar GUI
        },
    };

    if let Err(e) = process_directories(&path) {
        eprintln!("{}: {}", "Algo salio mal, no se pudo leer el directorio: ", e.to_string());
    }

    Ok(())
}