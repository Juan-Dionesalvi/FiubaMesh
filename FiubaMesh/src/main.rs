mod mesher_params;

use crate::mesher_params::RegionParams;
use crate::mesher_params::LayerParams;
use crate::mesher_params::CastellatedParams;
use crate::mesher_params::SurfaceFeaturesParams;
use crate::mesher_params::Domain;
use crate::mesher_params::MesherParams;


fn main() {
    let _mesher_params = MesherParams {
        domain: Domain {
            vertices: [
            [-0.3, -0.81, -0.3],
            [ 0.3, -0.81, -0.3],
            [ 0.3,  0.21, -0.3],
            [-0.3,  0.21, -0.3],
            [-0.3, -0.81,  0.3],
            [ 0.3, -0.81,  0.3],
            [ 0.3,  0.21,  0.3],
            [-0.3,  0.21,  0.3],
            ]
        },
        
        surface_features: SurfaceFeaturesParams {
            included_angle: 150,
        },
        
        castellated: CastellatedParams {
            max_local_cells: 100000,
            max_global_cells: 2000000,
            n_cells_between_levels: 2,
            resolve_feature_angle: 30,
        },
        
        layers: LayerParams {
            expansion_ratio: 1.2,
            final_layer_thickness: 0.15,
            min_thickness: 0.1,
            feature_angle: 100.0,
            max_thickness_to_medial_ratio: 0.5,
        },
        
        regions: vec![
            RegionParams{
                name: String::from("nucleo"),
                min_level: 2,
                max_level: 8,
                n_layers: 10,
            },
            RegionParams {
                name: String::from("pala1"),
                min_level: 2,
                max_level: 8,
                n_layers: 10,
            },
            RegionParams {
                name: String::from("pala2"),
                min_level: 2,
                max_level: 8,
                n_layers: 10,
            }
        ]
    };
    
    
    
}
