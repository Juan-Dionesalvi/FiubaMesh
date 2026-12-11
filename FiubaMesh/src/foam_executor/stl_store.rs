use crate::surface_parser::{StlWriter, SurfaceMesh};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

// Stores SurfaceMesh content in a stl in the case_stl_path
// It stores the info in a directory called stl_store
// It creates a hard link to the file in the case_stl directory
pub fn store_stl(mesh: &SurfaceMesh, case_stl: &Path) -> io::Result<()> {
    store_stl_in(mesh, &store_dir()?, case_stl)
}

fn store_stl_in(mesh: &SurfaceMesh, store_dir: &Path, case_stl: &Path) -> io::Result<()> {
    fs::create_dir_all(store_dir)?;

    let temporary_file = write_temporary_file(mesh, store_dir)?;

    let hash = hash_file(&temporary_file)?;

    let stored = store_dir.join(format!("{hash}.stl"));

    if stored.exists() {
        fs::remove_file(&temporary_file)?;
    } else {
        fs::rename(&temporary_file, &stored)?;
        set_readonly_permission(&stored)?;
    }

    link_or_copy_file(&stored, case_stl)?;

    Ok(())
}

fn link_or_copy_file(stored: &Path, destination: &Path) -> io::Result<()> {
    match fs::remove_file(destination) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    if fs::hard_link(stored, destination).is_err() {
        fs::copy(stored, destination)?;
    }

    Ok(())
}

fn set_readonly_permission(stored: &PathBuf) -> io::Result<()> {
    let mut permissions = fs::metadata(stored)?.permissions();

    permissions.set_readonly(true);

    fs::set_permissions(stored, permissions)?;

    Ok(())
}

fn write_temporary_file(mesh: &SurfaceMesh, store_dir: &Path) -> io::Result<PathBuf> {
    let temporary_file = store_dir.join(format!(".tmp-{}.stl", std::process::id()));
    let temporary_file_str = temporary_file
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Ruta no válida para UTF-8"))?;
    StlWriter::create_stl_ascii(mesh, temporary_file_str)
        .map_err(|e| io::Error::other(e.to_string()))?;

    Ok(temporary_file)
}

fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    io::copy(&mut file, &mut hasher)?;
    Ok(hasher.finalize().to_hex().to_string())
}

fn store_dir() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "No se pudo determinar la carpeta del ejecutable",
        )
    })?;
    Ok(dir.join("stl_store"))
}
