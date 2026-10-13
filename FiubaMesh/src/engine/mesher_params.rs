
use crate::engine::domain::Domain;
use crate::engine::castellated_params::CastellatedParams;
use crate::engine::layer_params::LayerParams;
use crate::engine::region_params::RegionParams;
use crate::engine::geometry_report::GeometryReport;
use crate::engine::region_info::RegionInfo;
use crate::engine::user_inputs::UserInputs;



#[derive(Debug, Clone)]
pub struct MesherParams {
    pub domain: Domain,
    pub included_angle: i64,
    pub castellated: CastellatedParams,
    pub layers: LayerParams,
    pub regions: Vec<RegionParams>,
}

impl MesherParams {
    pub fn new(user_inputs: UserInputs, geometry_report: GeometryReport) -> Option<MesherParams> {
        // Determines the free space between the STL and each face of the domain
        // as a multiple of the longest dimension of the STL.
        const DOMAIN_MARGIN_FACTOR: f64 = 1.0;
        
        const MAX_GLOBAL_CELLS: i64 = 2_000_000;
        
        let Some((initial_layer_thickness, final_layer_thickness, n_layers, expansion_ratio)) = Self::get_user_inputs_values(&user_inputs)
        else { return None; };
        
        let total_thickness = Self::get_total_thickness(expansion_ratio, n_layers, initial_layer_thickness);
    
        let Some((bbox_min, bbox_max, max_length)) = Self::get_domain_values(&geometry_report, total_thickness)
        else { return None; };
        
        let margin = DOMAIN_MARGIN_FACTOR * max_length;
        
        let (base_cell_size, domain_min, domain_max, n_cells) = Self::build_domain(bbox_min, bbox_max, max_length, margin);
        
        let base_cells: i64 = n_cells.iter().product();
        if base_cells >= MAX_GLOBAL_CELLS {
            println!("The base mesh exceedes the maximum amount of cells allowed");
            return None;
        }
        
        // cambiarle el nombre a algo mas descriptivo
        let delta_f = Self::get_otsu_threshold(geometry_report.bin_width, &geometry_report.histogram);
                        
        let Some(castellated_params) = Self::get_castellated_params(domain_min, base_cell_size, bbox_min, MAX_GLOBAL_CELLS, delta_f)
        else { return None; };
        
        let regions = vec![RegionInfo{name: String::from("pepe"), edge_length: 0.2, n_layers: 7}];
        
        return Some(MesherParams {
            domain: Domain {
                vertices: Self::get_vertices_in_block_mesh_order(domain_min, domain_max),
                n_cells: n_cells,
            },
            
            included_angle: (180.0 - delta_f).round() as i64,
            
            castellated: castellated_params,
            
            layers: Self::get_layer_params(expansion_ratio, final_layer_thickness, initial_layer_thickness),
            
            regions: Self::get_region_params(final_layer_thickness, base_cell_size, regions),
        });
    }
    
    fn get_bin_center_in_degrees(position: usize, bin_width: f64) -> f64 {
        return (position as f64 + 0.5) * bin_width;
    }

    fn get_total_weighted_sum(bin_width: f64, histogram: &[f64]) -> f64 {
        let mut total_sum = 0.0;
        for i in 0..histogram.len() {
            total_sum = total_sum + Self::get_bin_center_in_degrees(i, bin_width) * histogram[i];
        }
        
        return total_sum;
    }

    // Agarra cada bin y se fija cual seria la varianza entre los dos grupos si divide el histograma ahi.
    // Se queda con el bin que produzca la mayor varianza.
    fn get_otsu_threshold(bin_width: f64, histogram: &[f64]) -> f64 {
        const MIN_FEATURE_ANGLE: f64 = 20.0;
        const MAX_FEATURE_ANGLE: f64 = 60.0;
        
        let total: f64 = histogram.iter().sum();
        let total_weighted_sum = Self::get_total_weighted_sum(bin_width, histogram);
        
        let mut inferior_group_weight: f64 = 0.0;
        let mut inferior_group_weighted_sum: f64 = 0.0;
        
        let mut max_variance: f64 = 0.0;
        let mut best_bin_index: usize = 0;
        
        for (index, &frequency) in histogram.iter().enumerate() {
            inferior_group_weight += frequency;
            inferior_group_weighted_sum += Self::get_bin_center_in_degrees(index, bin_width) * frequency;
            
            let superior_group_weight = total - inferior_group_weight;
            
            if inferior_group_weight == 0.0 || superior_group_weight == 0.0 {
                continue;
            }
            
            let inferior_group_mean = inferior_group_weighted_sum / inferior_group_weight;
            let superior_group_mean = (total_weighted_sum - inferior_group_weighted_sum) / superior_group_weight;
            
            let variance_between_groups = inferior_group_weight * superior_group_weight * 
                                            (inferior_group_mean - superior_group_mean).powi(2);
                                            
            if variance_between_groups > max_variance {
                max_variance = variance_between_groups;
                best_bin_index = index;
            }
        }
        
        return ((best_bin_index as f64 + 1.0) * bin_width).clamp(MIN_FEATURE_ANGLE, MAX_FEATURE_ANGLE);
    }

    fn build_domain(bbox_min: [f64; 3], bbox_max: [f64; 3], max_length: f64, margin: f64
        ) -> (f64, [f64; 3], [f64; 3], [i64; 3]) {
        // Determines the amount of cells along the longest domain of the STL
        const BASE_N_CELLS: f64 = 50.0;
        
        let mut domain_min = [0.0; 3];
        let mut domain_max = [0.0; 3];
        let mut n_cells = [0 as i64; 3];
        
        let base_cell_size = (max_length + 2.0 * margin) / BASE_N_CELLS;
        
        for i in 0..3 {
            let center = 0.5 * (bbox_min[i] + bbox_max[i]);
            let wanted_length = (bbox_max[i] - bbox_min[i]) + 2.0 * margin;
            
            // The substraction prevents an extra cell if the division is exact
            // and the floating point gives a result like 60.00000000000001
            n_cells[i] = (wanted_length / base_cell_size - 1e-9).ceil() as i64;
            
            let length = n_cells[i] as f64 * base_cell_size;
            domain_min[i] = center - length / 2.0;
            domain_max[i] = center + length / 2.0;
        }
        
        return (base_cell_size, domain_min, domain_max, n_cells);
    }

    fn get_vertices_in_block_mesh_order(min: [f64;3], max: [f64; 3]) -> [[f64; 3]; 8] {
        return [
            [min[0], min[1], min[2]],
            [max[0], min[1], min[2]],
            [max[0], max[1], min[2]],
            [min[0], max[1], min[2]],
            [min[0], min[1], max[2]],
            [max[0], min[1], max[2]],
            [max[0], max[1], max[2]],
            [min[0], max[1], max[2]],
        ];
    }

    fn get_inside_point(domain_min: [f64; 3], base_cell_size: f64, bbox_min: [f64; 3]) -> Option<[f64; 3]> {
        let mut inside_point = [0.0; 3];
        let mut valid_point = false;
        
        for i in 0..3 {
            inside_point[i] = domain_min[i] + (1.0 + 1.0 / 3.0) * base_cell_size;
            if inside_point[i] < bbox_min[i] {
                valid_point = true;
            }
        }
        
        if valid_point { return Some(inside_point) }
        else { return None };
    }

    fn get_total_thickness(expansion_ratio: f64, n_layers: f64, initial_layer_thickness: f64) -> f64 {
        if (expansion_ratio - 1.0).abs() < 1e-9 {
            return n_layers * initial_layer_thickness;
        } else {
            return initial_layer_thickness * (expansion_ratio.powf(n_layers) - 1.0) / (expansion_ratio - 1.0);
        }
    }

    fn get_regions(min_level: i64, max_level: i64, n_layers: f64) -> Vec<RegionParams> {
        return vec![
            RegionParams{
                name: String::from("nucleo"),
                min_level: min_level,
                max_level: max_level,
                n_layers: n_layers as i64,
            },
            RegionParams {
                name: String::from("pala1"),
                min_level: min_level,
                max_level: max_level,
                n_layers: n_layers as i64,
            },
            RegionParams {
                name: String::from("pala2"),
                min_level: min_level,
                max_level: max_level,
                n_layers: n_layers as i64,
            }
        ];
    }

    fn get_castellated_params(domain_min: [f64; 3], base_cell_size: f64, bbox_min: [f64; 3], max_global_cells: i64, delta_f: f64) -> Option<CastellatedParams> {
        const DEFAULT_RESOLVE_ANGLE: f64 = 30.0;
        
        let inside_point;
        match Self::get_inside_point(domain_min, base_cell_size, bbox_min) {
            Some(returned_point) => inside_point = returned_point,
            None => {
                println!("The domain margin is too small to place a point outside the geometry");
                return None;
            }
        }
        
        let resolve_feature_angle = delta_f.min(DEFAULT_RESOLVE_ANGLE).round() as i64;
        
        return Some(CastellatedParams {
            inside_point: inside_point,
            max_local_cells: max_global_cells,
            max_global_cells: max_global_cells,
            resolve_feature_angle: resolve_feature_angle,
        });
    }

    fn get_domain_values(geometry_report: &GeometryReport, total_thickness: f64) -> Option<([f64; 3], [f64; 3], f64)> {
        // The total thickness of the layers should not be larger than 5% of the geometry size.
        const MAX_TOTAL_THICKNESS_RATIO: f64 = 0.05;    
        
        let bbox_min = [geometry_report.min_x, geometry_report.min_y, geometry_report.min_z];
        let bbox_max = [geometry_report.max_x, geometry_report.max_y, geometry_report.max_z];
        
        let bbox_length = [bbox_max[0] - bbox_min[0],
                            bbox_max[1] - bbox_min[1],
                            bbox_max[2] - bbox_min[2]];
        
        let max_length = bbox_length[0].max(bbox_length[1]).max(bbox_length[2]);
        
        if max_length <= 0.0 {
            println!("The bounding box of the STL is empty");
            return None;
        } else if total_thickness > MAX_TOTAL_THICKNESS_RATIO * max_length {
            println!("The total thickness should not be more than {:.0}% of the STL size", MAX_TOTAL_THICKNESS_RATIO * 100.0);
            return None;
        }
        
        return Some((bbox_min, bbox_max, max_length));
    }

    fn get_user_inputs_values(user_inputs: &UserInputs) -> Option<(f64, f64, f64, f64)> {
        let final_layer_thickness = user_inputs.final_layer_thickness;
        let n_layers = user_inputs.n_layers as f64;
        let expansion_ratio = user_inputs.expansion_ratio;
        let initial_layer_thickness = final_layer_thickness / (expansion_ratio.powf(n_layers - 1.0));
        
        
        if user_inputs.n_layers < 1 {
            println!("There must be at least one layer");
            return None;
        } else if final_layer_thickness <= 0.0 {
            println!("The final layer must have a positive thickness");
            return None;
        }
        if expansion_ratio <= 1.0 {
            println!("The expansion ratio must be greater than 1");
            return None;
        }
        
        return Some((initial_layer_thickness, final_layer_thickness, n_layers, expansion_ratio));
    }

    fn get_region_params(final_layer_thickness: f64, base_cell_size: f64, regions: Vec<RegionInfo>) -> Vec<RegionParams> {
        // Determines the relation between the size of the surface cells and the final layer.
        // A value of k closer to 1 means a smoother transition but more cells.
        const K_SURFACE: f64 = 2.0;
        
        // A level higher than this would produce a mesh that is too big.
        const MAX_ALLOWED_LEVEL: i64 = 8;
        
        // Refining past this fraction of the length of an edge adds no geometric detail.
        const EDGE_FLOOR_FACTOR: f64 = 0.75;
        
        let mut region_params = Vec::new();
        
        let wanted_cell_size = K_SURFACE * final_layer_thickness;
        
        for region in regions {
            let edge_floor = EDGE_FLOOR_FACTOR * region.edge_length;
            if edge_floor > wanted_cell_size {
                println!("no estoy seguro de lo que pasa aca y si se deberia evitar  o no");
            }
            let target_cell_size = wanted_cell_size.max(edge_floor);
            
            let mut max_level = (base_cell_size / target_cell_size).log2().ceil().max(0.0) as i64;
            if max_level > MAX_ALLOWED_LEVEL {
                println!("The layers are too thin for the geometry at region '{}', the required level would be {}.", region.name, max_level);
                println!("Applying maximum allowed level at region ({}).", MAX_ALLOWED_LEVEL);
                max_level = MAX_ALLOWED_LEVEL;
            }
            
            region_params.push(RegionParams {
                name: region.name,
                min_level: (max_level - 1).max(0),
                max_level: max_level,
                n_layers: region.n_layers,
            });
        }   
            
        return region_params;
    }


    fn get_layer_params(expansion_ratio: f64, final_layer_thickness: f64, initial_layer_thickness: f64) -> LayerParams {
        // Determines the smallest width of a layer (as a fraction of the first layer).
        const MIN_THICKNESS_FRACTION: f64 = 0.1;    
        
        const LAYER_FEATURE_ANGLE: f64 = 130.0;
        
        let min_thickness = MIN_THICKNESS_FRACTION * initial_layer_thickness;
        
        return LayerParams {
                expansion_ratio: expansion_ratio,
                final_layer_thickness: final_layer_thickness,
                min_thickness: min_thickness,
                feature_angle: LAYER_FEATURE_ANGLE,
            };
    }

}