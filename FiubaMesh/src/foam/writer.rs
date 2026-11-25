use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use crate::engine::mesher_params::MesherParams;
use crate::foam::control_dict::generar_control_dict;
use crate::mesh::SurfaceMesh;
use super::block_mesh_dict::generar_block_mesh_dict;
use super::surface_feat_dict::generar_surface_features_dict;
use super::hex_mesh_dict::generar_snappy_hex_mesh_dict;
use super::mesh_qual_dict::generar_mesh_quality_dict;
use super::decompose_dict::generar_decompose_par_dict;

use crate::mesh::StlWriter;

pub struct CaseDirs {
    pub system: PathBuf,
    pub tri_surface: PathBuf,
}

pub fn create_case_structure(out_dir: &Path) -> io::Result<CaseDirs> {
    let system = out_dir.join("system");
    let tri_surface = out_dir.join("constant").join("triSurface");

    fs::create_dir_all(&system)?;
    fs::create_dir_all(&tri_surface)?;

    Ok(CaseDirs { system, tri_surface })
}

pub fn write_dicts(params: &MesherParams, stl_filename: &str, system_dir: &Path,cores:usize) -> io::Result<()> {
    let block_mesh_text = generar_block_mesh_dict(params);
    let surface_features_text = generar_surface_features_dict(params, stl_filename);
    let snappy_text = generar_snappy_hex_mesh_dict(params, stl_filename);
    let mesh_quality_text = generar_mesh_quality_dict();
    let decompose_text = generar_decompose_par_dict(cores);
    let control_dict_content = generar_control_dict();

    fs::write(system_dir.join("controlDict"), control_dict_content)?;
    fs::write(system_dir.join("blockMeshDict"), block_mesh_text)?;
    fs::write(system_dir.join("surfaceFeaturesDict"), surface_features_text)?;
    fs::write(system_dir.join("snappyHexMeshDict"), snappy_text)?;
    fs::write(system_dir.join("meshQualityDict"), mesh_quality_text)?;
    fs::write(system_dir.join("decomposeParDict"), decompose_text)?;

    Ok(())
}

pub fn write_case(
    params: &MesherParams,
    stl_file: &Path,
    out_dir: &Path,
    mesh: &SurfaceMesh,
    cores:usize
) -> Result<(), io::Error> {

    let stl_os_str = stl_file.file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "La ruta del STL no contiene un archivo válido")
    })?;
    let stl_filename = stl_os_str.to_string_lossy();

    let dirs = create_case_structure(out_dir)?;

    let archivo_destino = dirs.tri_surface.join(stl_os_str);
    let destino_str = archivo_destino.to_str().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "Ruta de archivo no válida para UTF-8")
    })?;

    StlWriter::create_stl_ascii(mesh, destino_str)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

    write_dicts(params, &stl_filename, &dirs.system,cores)?;

    Ok(())
}