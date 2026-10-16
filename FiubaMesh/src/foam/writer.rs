use std::fs;
use std::path::Path;
use crate::engine::mesher_params::MesherParams;
use super::block_mesh_dict::generar_block_mesh_dict;
use super::surface_feat_dict::generar_surface_features_dict;
use super::hex_mesh_dict::generar_snappy_hex_mesh_dict;
use super::mesh_qual_dict::generar_mesh_quality_dict;

pub fn write_case(params: &MesherParams, stl_file: &Path, out_dir: &Path) -> Result<(), std::io::Error> {
    // OpenFOAM exige que los diccionarios estén en una carpeta llamada "system"
    let system_dir = out_dir.join("system");
    fs::create_dir_all(&system_dir)?;

    let stl_filename = stl_file
        .file_name()
        .expect("El path del STL no tiene un nombre de archivo válido")
        .to_str()
        .expect("El nombre del archivo no es UTF-8 válido");

    
    let block_mesh_text = generar_block_mesh_dict(params);
    let surface_features_text = generar_surface_features_dict(params, stl_filename);
    let snappy_text = generar_snappy_hex_mesh_dict(params,stl_filename);
    let mesh_quality_text = generar_mesh_quality_dict();

    
    fs::write(system_dir.join("blockMeshDict"), block_mesh_text)?;
    fs::write(system_dir.join("surfaceFeaturesDict"), surface_features_text)?;
    fs::write(system_dir.join("snappyHexMeshDict"), snappy_text)?;
    fs::write(system_dir.join("meshQualityDict"), mesh_quality_text)?;

    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    
    use crate::engine::mesher_params::MesherParams;
    use crate::engine::castellated_params::CastellatedParams;
    use crate::engine::layer_params::LayerParams;
    use crate::engine::region_params:: RegionParams; 
    use crate::engine::domain::Domain;

    //dummy data
    fn crear_params_de_prueba() -> MesherParams {
        MesherParams {
            domain: Domain { vertices: [[0.0; 3]; 8], n_cells: [10, 10, 10] },
            included_angle: 150,
            castellated: CastellatedParams {
                inside_point: [0.5, 0.5, 0.5],
                max_local_cells: 100000,
                max_global_cells: 2000000,
                resolve_feature_angle: 30,
            },
            layers: LayerParams {
                expansion_ratio: 1.2,
                final_layer_thickness: 0.05,
                min_thickness: 0.01,
                feature_angle: 60.0,
            },
            regions: vec![
                RegionParams {
                    name: String::from("pala1"),
                    min_level: 3,
                    max_level: 4,
                    n_layers: 5,
                }
            ],
        }
    }

    #[test]
    fn test_generar_surface_features_dict_formatea_bien() {
        let params = crear_params_de_prueba();
        let texto = generar_surface_features_dict(&params, "helice.stl");

        assert!(texto.contains("includedAngle       150;"));
        assert!(texto.contains("helice.stl"));
    }

    #[test]
    fn test_write_case_crea_los_archivos_correctamente() {
        let params = crear_params_de_prueba();
        let stl_path = PathBuf::from("ruta/falsa/helice.stl");
        
        
        let out_dir = PathBuf::from("./test_salida_openfoam");
        
        
        let resultado = write_case(&params, &stl_path, &out_dir);
        
        
        assert!(resultado.is_ok());

        let system_dir = out_dir.join("system");
        assert!(system_dir.exists());
        assert!(system_dir.join("blockMeshDict").exists());
        assert!(system_dir.join("surfaceFeaturesDict").exists());
        assert!(system_dir.join("snappyHexMeshDict").exists());
        assert!(system_dir.join("meshQualityDict").exists()); 

        // Limpiamos la carpeta temporal después del test
        fs::remove_dir_all(out_dir).unwrap();
    }
}