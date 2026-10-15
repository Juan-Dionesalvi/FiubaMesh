
use crate::engine::domain::Domain;
use crate::engine::castellated_params::CastellatedParams;
use crate::engine::layer_params::LayerParams;
use crate::engine::region_params::RegionParams;
use crate::engine::user_inputs::UserInputs;
use crate::analysis::geometry_report::GeometryReport;

#[derive(Debug, Clone)]
pub struct MesherParams {
    pub domain: Domain,
    pub included_angle: i64,
    pub castellated: CastellatedParams,
    pub layers: LayerParams,
    pub regions: Vec<RegionParams>,
}

impl MesherParams {
    // Determines the free space between the STL and each face of the domain
    // as a multiple of the longest dimension of the STL.
    const DOMAIN_MARGIN_FACTOR: f64 = 1.0;
            
    // Determines the amount of cells along the longest domain of the STL
    const BASE_N_CELLS: f64 = 50.0;
    
    // The total thickness of the layers should not be larger than 5% of the geometry size.
    const MAX_TOTAL_THICKNESS_RATIO: f64 = 0.05;        

    const MIN_FEATURE_ANGLE: usize = 20;
    const MAX_FEATURE_ANGLE: usize = 60;
        
    const MAX_GLOBAL_CELLS: i64 = 2_000_000;
    
    pub fn new(user_inputs: UserInputs, geometry_report: &GeometryReport) -> Option<MesherParams> {
        let (initial_layer_thickness, final_layer_thickness, n_layers, expansion_ratio) = Self::get_user_inputs_values(&user_inputs)?;
        
        let total_thickness = Self::get_total_thickness(expansion_ratio, n_layers, initial_layer_thickness);
    
        let (bbox_min, bbox_max, max_length) = Self::get_bbox_values(geometry_report, total_thickness)?;
          
        let margin = Self::DOMAIN_MARGIN_FACTOR * max_length;
        
        let (base_cell_size, domain_min, domain_max, n_cells) = Self::build_domain(bbox_min, bbox_max, max_length, margin);
        
        let base_cells: i64 = n_cells.iter().product();
        if base_cells >= Self::MAX_GLOBAL_CELLS {
            println!("The base mesh exceedes the maximum amount of cells allowed");
            return None;
        }
        
        // cambiarle el nombre a algo mas descriptivo
        let threshold = Self::get_otsu_threshold(geometry_report);
        
        let castellated_params = CastellatedParams::new(domain_min, base_cell_size, bbox_min, Self::MAX_GLOBAL_CELLS, threshold)?;
        
        let Ok(region_params) = RegionParams::new(final_layer_thickness, base_cell_size, n_layers as usize, geometry_report)
        else {
            println!("Propagate the error");
            return None;
        };
        
        return Some(MesherParams {
            domain: Domain {
                vertices: Self::get_vertices_in_block_mesh_order(domain_min, domain_max),
                n_cells: n_cells,
            },
            
            included_angle: (180 - threshold) as i64,
            
            castellated: castellated_params,
            
            layers: LayerParams::new(expansion_ratio, final_layer_thickness, initial_layer_thickness),
            
            regions: region_params,
        });
    }
    
    fn get_bin_center_in_degrees(position: usize, bin_width: usize) -> f64 {
        return ((position * bin_width) + (bin_width / 2)) as f64;
    }

    fn get_total_weighted_sum(geometry_report: &GeometryReport) -> f64 {
        let mut total_sum = 0.0;
        let bin_width = geometry_report.get_dihedral_bin();
        
        for position in 0..(180 / bin_width) {
            total_sum += Self::get_bin_center_in_degrees(position, bin_width) * geometry_report.get_dihedral_frequency(position * bin_width);
        }
        
        return total_sum;
    }

    fn get_variance_between_groups(inferior_group_weight: f64, inferior_group_weighted_sum: f64, total_sum: f64, total_weighted_sum: f64) -> f64 {
        let superior_group_weight = total_sum - inferior_group_weight;
        
        let inferior_group_mean = inferior_group_weighted_sum / inferior_group_weight;
        let superior_group_mean = (total_weighted_sum - inferior_group_weighted_sum) / superior_group_weight;
        
        return inferior_group_weight * superior_group_weight * 
                                        (inferior_group_mean - superior_group_mean).powi(2);
    }
    
    fn get_total_sum(geometry_report: &GeometryReport) -> f64 {
        let mut total_sum: f64 = 0.0;
        let dihedral_bin_degrees = geometry_report.get_dihedral_bin();
        
        for position in 0..(180/dihedral_bin_degrees) {
            total_sum += geometry_report.get_dihedral_frequency(position * dihedral_bin_degrees);
        }
        
        return total_sum;
    }

    // Agarra cada bin y se fija cual sería la varianza entre los dos grupos si divide el histograma ahi.
    // Se queda con el bin que produzca la mayor varianza.
    fn get_otsu_threshold(geometry_report: &GeometryReport) -> usize {
        let total_sum: f64 = Self::get_total_sum(&geometry_report);
        let total_weighted_sum = Self::get_total_weighted_sum(&geometry_report);
        
        let mut inferior_group_weight: f64 = 0.0;
        let mut inferior_group_weighted_sum: f64 = 0.0;
        
        let mut max_variance: f64 = 0.0;
        let mut best_bin_position: usize = 0;
        
        let bin_width = geometry_report.get_dihedral_bin();
        
        for position in 0..(180 / bin_width) {
            let frequency = geometry_report.get_dihedral_frequency(position * bin_width);
            
            inferior_group_weight += frequency;
            if inferior_group_weight == 0.0 { continue; }
            
            inferior_group_weighted_sum += Self::get_bin_center_in_degrees(position, bin_width) * frequency;
            
            let variance_between_groups = Self::get_variance_between_groups(inferior_group_weight, inferior_group_weighted_sum, total_sum, total_weighted_sum);
                                            
            if variance_between_groups > max_variance {
                max_variance = variance_between_groups;
                best_bin_position = position;
            }
        }
        
        return ((best_bin_position + 1) * bin_width).clamp(Self::MIN_FEATURE_ANGLE, Self::MAX_FEATURE_ANGLE);
    }

    fn build_domain(bbox_min: [f64; 3], bbox_max: [f64; 3], max_length: f64, margin: f64) -> (f64, [f64; 3], [f64; 3], [i64; 3]) {
        let mut domain_min = [0.0; 3];
        let mut domain_max = [0.0; 3];
        let mut n_cells = [0 as i64; 3];
        
        let base_cell_size = (max_length + 2.0 * margin) / Self::BASE_N_CELLS;
        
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
                n_layers: n_layers as usize,
            },
            RegionParams {
                name: String::from("pala1"),
                min_level: min_level,
                max_level: max_level,
                n_layers: n_layers as usize,
            },
            RegionParams {
                name: String::from("pala2"),
                min_level: min_level,
                max_level: max_level,
                n_layers: n_layers as usize,
            }
        ];
    }

    fn get_bbox_values(geometry_report: &GeometryReport, total_thickness: f64) -> Option<([f64; 3], [f64; 3], f64)> {        
        let bbox_min = [geometry_report.bbox.x_min, geometry_report.bbox.y_min, geometry_report.bbox.z_min];
        let bbox_max = [geometry_report.bbox.x_max, geometry_report.bbox.y_max, geometry_report.bbox.z_max];
        
        let bbox_length = [bbox_max[0] - bbox_min[0],
                            bbox_max[1] - bbox_min[1],
                            bbox_max[2] - bbox_min[2]];
        
        let max_length = bbox_length[0].max(bbox_length[1]).max(bbox_length[2]);
        
        if max_length <= 0.0 {
            println!("The bounding box of the STL is empty");
            return None;
        } else if total_thickness > Self::MAX_TOTAL_THICKNESS_RATIO * max_length {
            println!("The total thickness should not be more than {:.0}% of the STL size", Self::MAX_TOTAL_THICKNESS_RATIO * 100.0);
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
}