use std::path::{Path, PathBuf};
use std::{io, fs};
use std::io::Write;

use crate::foam::writer::{CaseDirs, create_case_structure};
use crate::foam::runner::run_case;

fn get_path_from_user_input() -> PathBuf {
    print!("Ingrese la ruta de la carpeta con las subcarpetas de condiguracion: ");
    let _ = io::stdout().flush();

    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();

    PathBuf::from(input.trim())
}

fn is_stl(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map_or(false, |ext| ext.eq_ignore_ascii_case("stl"))
}

fn load_files_in_case_directory(path: &Path, dirs: &CaseDirs) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            let entry_path = entry.path();
            let dest_dir = if is_stl(&entry_path) {
                &dirs.tri_surface
            } else {
                &dirs.system
            };
            let dest_path = dest_dir.join(entry.file_name());

            fs::copy(&entry_path, &dest_path)?;
            println!("Archivo: {:?} -> {:?}", entry_path, dest_path);
        }
    }
    Ok(())
}


fn move_case_directory(src: &Path, dest: &Path) -> io::Result<()> {
    if dest.exists() {
        fs::remove_dir_all(dest)?;
    }
    fs::rename(src, dest)
}

fn process_directories(path: &Path, case_directory: &PathBuf) -> io::Result<()> {
    let case_name = case_directory.file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "La ruta del caso no tiene un nombre válido")
    })?;

    for entry in fs::read_dir(path)? {
        let entry = entry?;

        if entry.file_type()?.is_dir() {
            let entry_path = entry.path();
            println!("Directorio: {:?}", entry_path);

            let dirs = create_case_structure(case_directory)?;
            load_files_in_case_directory(&entry_path, &dirs)?;

            if let Err(e) = run_case(case_directory) {
                println!("La ejecución en la carpeta {:?} falló por el motivo: {}", entry_path, e);
            }

            let final_dir = entry_path.join(case_name);
            move_case_directory(case_directory, &final_dir)?;
            println!("Caso movido a {:?}", final_dir);
        }
    }
    Ok(())
}

pub fn queue_mesh() -> io::Result<()> {
    let path = get_path_from_user_input();
    let case_directory = PathBuf::from("./case_openfoam");

    process_directories(&path, &case_directory)?;

    Ok(())
}