
use std::collections::HashMap;
use crate::engine::domain::Domain;
use crate::engine::castellated_params::CastellatedParams;
use crate::engine::layer_params::LayerParams;
use crate::engine::region_params::RegionParams;
use crate::engine::user_inputs::UserInputs;
use crate::engine::engine_errors::EngineError;
use crate::analysis::geometry_report::GeometryReport;
use crate::analysis::distribution::Distribution;
use crate::analysis::analysis_errors::AnalysisError;
use super::otsu_threshold::get_otsu_threshold;

use std::f64::consts::PI;

#[derive(Debug, Clone)]
pub struct MesherParams {
    pub domain: Domain,
    pub included_angle: usize,
    pub castellated: CastellatedParams,
    pub layers: LayerParams,
    pub regions: Vec<RegionParams>,
}

impl MesherParams {
    // Determines the free space between the STL and each face of the domain
    // as a multiple of the longest dimension of the STL.
    const DOMAIN_MARGIN_FACTOR: f64 = 0.5;
            
    // Determines the amount of cells along the longest domain of the STL
    const BASE_N_CELLS: f64 = 50.0;
    
    // The total thickness of the layers should not be larger than 5% of the geometry size.
    const MAX_TOTAL_THICKNESS_PERCENTAGE: f64 = 0.05;        

    const MIN_RESOLVE_FEATURE_ANGLE: usize = 20;
    const MAX_RESOLVE_FEATURE_ANGLE: usize = 60;
        
    const MAX_GLOBAL_CELLS: usize = 4_000_000;
    
    const STL_AREA: f64 = 0.03524719544;
    const STL_VOLUME: f64 = 0.0009265894;
    const CELLS_BETWEEN_LEVELS: f64 = 2.0;
    
    const SMALL_QUANTILE: usize = 7;
    const HIGH_QUANTILE: usize = 93;
    
    
    pub fn new(user_inputs: &UserInputs, geometry_report: &GeometryReport) -> Result<MesherParams, EngineError> {
        let (initial_layer_thickness, final_layer_thickness, n_layers, expansion_ratio) = user_inputs.get_values();
        
        let total_thickness = Self::get_total_thickness(expansion_ratio, n_layers as f64, initial_layer_thickness);
    
        let (bbox_min, bbox_max, bbox_length) = Self::get_bbox_values(geometry_report, total_thickness)?;
        
        println!("bbox_length: ({} {} {})", bbox_length[0], bbox_length[1], bbox_length[2]);
        
        let refined_cell_size = Self::get_refined_cell_size(final_layer_thickness, total_thickness, n_layers, geometry_report);
        
        let (domain_min, domain_max, n_cells, max_refinement) = Self::build_domain(bbox_min, bbox_max, bbox_length, refined_cell_size);
        
        
        
        let refined_cell_size = final_layer_thickness * 2.25;
               
        println!("\nRefined cell size: {}", refined_cell_size);
        println!("Total thickness: {}", total_thickness);
        println!("Min thickness: {}\n", initial_layer_thickness * 0.1);
        
        println!("Altura_celda_refinada = {} * altura_ultima_capa", refined_cell_size / final_layer_thickness);
        println!("Refined_cell_size = {} * total_thickness \n", refined_cell_size / total_thickness);
            
        let margin = Self::DOMAIN_MARGIN_FACTOR * max_length;
        
        for refinement_level in 1..8 {
            println!("\n===========================================================\n");
            
            println!("Refinement level: {}", refinement_level);
            
            let base_cell_size: f64 = refined_cell_size * 2.0_f64.powf(refinement_level as f64);
            
            let mut domain_min = [0.0; 3];
            let mut domain_max = [0.0; 3];
            let mut n_cells: [usize; 3] = [0,0,0];
            let mut valid = true;
            
            for length in bbox_length {
                if (length / base_cell_size) < 20.0  {
                    println!("=== TOO FEW CELLS IN THE BOUNDING BOX: {} ===", (length / base_cell_size) as usize);
                }
            }
            
            for i in 0..3 {
                let center = 0.5 * (bbox_min[i] + bbox_max[i]);
                let wanted_length = (bbox_max[i] - bbox_min[i]) + 2.0 * margin;
                
                // The substraction prevents an extra cell if the division is exact
                // and the floating point gives a result like 60.00000000000001
                n_cells[i] = (wanted_length / base_cell_size - 1e-9).ceil() as usize;
                
                if n_cells[i] <= 6 {
                    valid = false;
                    println!("=== NOT ENOUGH CELLS ===");
                    break;
                }
                
                let length = n_cells[i] as f64 * base_cell_size;
                
                domain_min[i] = center - length / 2.0;
                domain_max[i] = center + length / 2.0;
            }
            
            if !valid {
                continue;
            }
            
            let domain_volume = (domain_max[0] - domain_min[0]) * 
                                (domain_max[1] - domain_min[1]) * 
                                (domain_max[2] - domain_min[2]);
            
            let total_cells1 = (domain_volume - Self::STL_VOLUME) / (base_cell_size.powf(3.0)) 
                            + (Self::CELLS_BETWEEN_LEVELS + n_layers as f64)
                            * (Self::STL_AREA / refined_cell_size.powf(2.0)); 
            
// -------------------------------------------------------------------------------

            let base_cells: usize = n_cells.iter().product();
            let surface_cells = Self::STL_AREA / refined_cell_size.powf(2.0);
            let layer_cells = surface_cells * n_layers as f64;
            let transition_cells = surface_cells * (4.0/3.0) * Self::CELLS_BETWEEN_LEVELS;
            let total_cells = base_cells as f64 + layer_cells + transition_cells;
            
            
            if total_cells1 > Self::MAX_GLOBAL_CELLS as f64 {
                println!("=== TOO MANY CELLS REQUIRED(1): {} ===", total_cells);
            }
            
            if total_cells > Self::MAX_GLOBAL_CELLS as f64 {
                println!("=== TOO MANY CELLS REQUIRED(2): {} ===", total_cells);
            }
            
            println!("Total estimated cells(1): {}", total_cells1);
            println!("Total estimated cells(2): {}\n", total_cells);
            
// -------------------------------------------------------------------------------
            
            let vertices = Self::get_vertices_in_block_mesh_order(domain_min, domain_max);
            println!("Vertices: ");
            for (i, v) in vertices.iter().enumerate() {
                println!("  {}: ({} {} {})", i, v[0], v[1], v[2]);
            }
            
            println!("Cells per axis: ({} {} {})", n_cells[0], n_cells[1], n_cells[2]);
            
            let mut inside_point = [0.0; 3];
            for i in 0..3 {
                inside_point[i] = domain_min[i] + (1.0 + 1.0 / 3.0) * base_cell_size;
            }
            println!("Inside_point: ({} {} {})", inside_point[0], inside_point[1], inside_point[2]);
            
        }
        
        
        
        
        
        
        let base_cell_size = 2.0;
        let n_cells: [usize; 3] = [1,1,2];
        //Self::check_base_cells(n_cells)?;
        
        let threshold = get_otsu_threshold(geometry_report).clamp(Self::MIN_RESOLVE_FEATURE_ANGLE, Self::MAX_RESOLVE_FEATURE_ANGLE);
        
        let castellated_params = CastellatedParams::new(domain_min, base_cell_size, bbox_min, Self::MAX_GLOBAL_CELLS, threshold)?;
        
        let region_params = RegionParams::create_regions_from_geometry_report(final_layer_thickness, base_cell_size, n_layers as usize, geometry_report)?;

        Ok(MesherParams {
            domain: Domain {
                vertices: Self::get_vertices_in_block_mesh_order(domain_min, domain_max),
                n_cells: n_cells,
            },
            
            included_angle: (180 - threshold) as usize,
            
            castellated: castellated_params,
            
            layers: LayerParams::new(expansion_ratio, final_layer_thickness, initial_layer_thickness)?,
            
            regions: region_params,
        })
    }
    
    
    
    
    const MIN_TOTAL_THICKNESS_RATIO: f64 = 0.35;
    const MAX_TOTAL_THICKNESS_RATIO: f64 = 3.0;
    
    const MAX_FINAL_LAYER_THICKNESS_RATIO: f64 = 2.75;
    
    // Indicates how many cells are required to mesh the thinnest parts of the geometry
    const CELLS_TO_RESOLVE_THICKNESS: f64 = 3.0;
    
    // Indicates how many cells are required to mesh the thinnest gaps of the geometry
    const CELLS_TO_RESOLVE_GAPS: f64 = 5.0;
    
    // Indicates how many cells are required to mesh a curvature of 90 degrees
    const CELLS_PER_90_DEGREES: f64 = 4.0;
    
    
    fn get_refined_cell_size(final_layer_thickness: f64, total_thickness: f64, n_layers: usize, geometry_report: &GeometryReport) -> f64 {
        let cell_size_per_region = Self::get_region_cell_sizes(geometry_report, final_layer_thickness, total_thickness);
        
        let min_cell_size = Self::get_min_cell_size(cell_size_per_region);
        
        let total_estimated_cells = Self::get_total_estimated_cells(min_cell_size, n_layers);
            
        min_cell_size
    }
    
    fn get_total_estimated_cells(min_cell_size: f64, n_layers: usize) -> f64 {
        let cells_estimate_1 = (Self::CELLS_BETWEEN_LEVELS + n_layers as f64)
                                    * (Self::STL_AREA / min_cell_size.powf(2.0)); 
        
        let surface_cells = Self::STL_AREA / min_cell_size.powf(2.0);    
        
        let cells_estimate_2 = surface_cells * n_layers as f64
                            + surface_cells * (4.0 / 3.0) * Self::CELLS_BETWEEN_LEVELS;
    
        (cells_estimate_1 + cells_estimate_2) / 2.0
    }
        
    fn get_min_cell_size(cell_size_per_region: HashMap<String, f64>) -> f64 {
        let mut min_cell_size: f64 = 0.0;
        
        for (_, cell_size) in cell_size_per_region {
            if min_cell_size == 0.0 { min_cell_size = cell_size; }
            
            min_cell_size = min_cell_size.min(cell_size);
        }
        
        min_cell_size
    }
    
    
    // If it can not get a quantile, it does not use it 
    fn get_region_cell_sizes(geometry_report: &GeometryReport, final_layer_thickness: f64, total_thickness: f64) -> HashMap<String, f64> {
        let mut cell_size_per_region: HashMap<String, f64> = HashMap::new();
        
        for region_name in geometry_report.get_region_names() {
            let (mut desired_cell_size, updated) = Self::get_cell_size_from_geometry(geometry_report, &region_name);
            
            if !updated {
                // Default value if no quantiles could be accesed
                cell_size_per_region.insert(region_name, final_layer_thickness * 2.0);
                continue;
            }
            
            // It should not be smaller than the last layer
            desired_cell_size = desired_cell_size.clamp(final_layer_thickness, final_layer_thickness * Self::MAX_FINAL_LAYER_THICKNESS_RATIO);
        
            // Clamping around this range to ensure that the layers don´t collapse on themselves when extruded
            desired_cell_size = desired_cell_size.clamp(total_thickness * Self::MIN_TOTAL_THICKNESS_RATIO, total_thickness * Self::MAX_TOTAL_THICKNESS_RATIO);
            
            cell_size_per_region.insert(region_name, desired_cell_size);
        }
        
        cell_size_per_region
    }
    
    fn get_cell_size_from_geometry(geometry_report: &GeometryReport, region_name: &str) -> (f64, bool) {
        let mut desired_cell_size: f64 = 0.0;
        let mut updated = false;
        
        if let Some(curvature) = Self::get_quantile(geometry_report.get_curvature_distribution_in_region(&region_name), Self::HIGH_QUANTILE) {
            (desired_cell_size, updated) = Self::update_cell_size_with_min(desired_cell_size, updated, 90.0 / curvature * Self::CELLS_PER_90_DEGREES);
        }
        
        if let Some(thickness) = Self::get_quantile(geometry_report.get_thickness_distribution_in_region(&region_name), Self::SMALL_QUANTILE) {
            (desired_cell_size, updated) = Self::update_cell_size_with_min(desired_cell_size, updated, thickness / Self::CELLS_TO_RESOLVE_THICKNESS);    
        }
        
        if let Some(gap) = Self::get_quantile(geometry_report.get_gap_distribution_in_region(&region_name), Self::SMALL_QUANTILE) {
            (desired_cell_size, updated) = Self::update_cell_size_with_min(desired_cell_size, updated, gap / Self::CELLS_TO_RESOLVE_GAPS);    
        }
        
        if let Some(edge_length) = Self::get_quantile(geometry_report.get_edge_length_distribution_in_region(&region_name), Self::SMALL_QUANTILE) {
            desired_cell_size = desired_cell_size.max(edge_length);
            updated = false;
        }
        
        (desired_cell_size, updated)
    }    
    
    fn update_cell_size_with_min(mut desired_cell_size: f64, mut updated: bool, value: f64) -> (f64, bool) {
        if updated { 
            desired_cell_size = desired_cell_size.min(value);
        } else {
            desired_cell_size = value;
            updated = true;
        }
        (desired_cell_size, updated)
    }
    
    
    fn get_quantile(distribution_received: Result<&Distribution, AnalysisError>, quantile: usize) -> Option<f64> {
        return match distribution_received {
                Ok(distribution) => {
                    let quantile = match distribution.quantile(quantile) {
                        Ok(result) => Some(result),
                        Err(_) => None,
                    };
                    quantile
                },
                Err(_) => None,
        };
    }
    
    
    
    fn check_base_cells(n_cells: [usize; 3]) -> Result<usize, EngineError> {
        for amount_of_cells in n_cells {
            if amount_of_cells < 1 {
                return Err(EngineError::ZeroCellsRequired.into());
            }
        }
        
        let base_cells: usize = n_cells.iter().product();
        if base_cells >= Self::MAX_GLOBAL_CELLS {
            return Err(EngineError::ExcesiveAmountOfCells.into());
        }
        Ok(base_cells)
    }
    
    fn build_domain(bbox_min: [f64; 3], bbox_max: [f64; 3], bbox_length: [f64; 3], max_length: f64) -> (f64, [f64; 3], [f64; 3], [f64;3]) {
        let margin = Self::DOMAIN_MARGIN_FACTOR * max_length;
        
        let mut domain_min = [0.0; 3];
        let mut domain_max = [0.0; 3];
        
        for i in 0..3 {
            let center = 0.5 * (bbox_min[i] + bbox_max[i]);
            let length = (bbox_max[i] - bbox_min[i]) + 2.0 * margin;
            
            domain_min[i] = center - length / 2.0;
            domain_max[i] = center + length / 2.0;
        }
        
        (domain_min, domain_max)
    }

    fn get_vertices_in_block_mesh_order(min: [f64;3], max: [f64; 3]) -> [[f64; 3]; 8] {
        [
            [min[0], min[1], min[2]],
            [max[0], min[1], min[2]],
            [max[0], max[1], min[2]],
            [min[0], max[1], min[2]],
            [min[0], min[1], max[2]],
            [max[0], min[1], max[2]],
            [max[0], max[1], max[2]],
            [min[0], max[1], max[2]],
        ]
    }

    fn get_total_thickness(expansion_ratio: f64, n_layers: f64, initial_layer_thickness: f64) -> f64 {
        if (expansion_ratio - 1.0).abs() < 1e-9 {
            return n_layers * initial_layer_thickness;
        }
            
        initial_layer_thickness * (expansion_ratio.powf(n_layers) - 1.0) / (expansion_ratio - 1.0)
    }

    fn get_bbox_values(geometry_report: &GeometryReport, total_thickness: f64) -> Result<([f64; 3], [f64; 3], [f64; 3]), EngineError> {        
        let bbox_min = [geometry_report.bbox.x_min, geometry_report.bbox.y_min, geometry_report.bbox.z_min];
        let bbox_max = [geometry_report.bbox.x_max, geometry_report.bbox.y_max, geometry_report.bbox.z_max];
        
        let bbox_length = [bbox_max[0] - bbox_min[0],
                            bbox_max[1] - bbox_min[1],
                            bbox_max[2] - bbox_min[2]];
        
        let max_length = bbox_length[0].max(bbox_length[1]).max(bbox_length[2]);
        
        if bbox_length.iter().any(|&length| length <= 0.0) {
            return Err(EngineError::EmptyBoundingBox.into());
        } else if total_thickness > Self::MAX_TOTAL_THICKNESS_PERCENTAGE * max_length {
            let max_total_thickness_percentage = Self::MAX_TOTAL_THICKNESS_PERCENTAGE;
            return Err(EngineError::InvalidTotalThickness{ max_total_thickness_percentage });
        }
        
        Ok((bbox_min, bbox_max, bbox_length))
    }
}


mod tests {
    use super::*;
    use crate::engine::user_inputs::UserInputs;
    use crate::mesh::{Point, Region, SurfaceMesh, Topology, MeshError};
    
    const VALID_INITIAL_THICKNESS: f64 = 0.001;
    const VALID_N_LAYERS: usize = 3;
    const VALID_EXPANSION_RATIO: f64 = 1.2;
        
    fn create_geometry_report(min: [f64; 3], max: [f64; 3]) -> Result<GeometryReport, MeshError> {
        let mut mesh = SurfaceMesh::new();
        
        let point_a = mesh.add_vertex(Point::new(min[0], min[1], min[2]));
        let point_b = mesh.add_vertex(Point::new(max[0], min[1], min[2]));
        let point_c = mesh.add_vertex(Point::new(min[0], max[1], max[2]));
        let point_d = mesh.add_vertex(Point::new(max[0], max[1], max[2]));
        
        mesh.add_triangle([point_a, point_b, point_c])?;
        mesh.add_triangle([point_b, point_a, point_d])?;
        
        mesh.add_region(Region::new(&"region".to_string(), 0, 2));
        
        let topology = Topology::new(&mesh);
        match GeometryReport::new(mesh, topology) {
            Ok(report) => Ok(report),
            Err(error) => panic!("Could not create the geometry report: {error}")
        }  
    }
    
    fn create_geometry_report_with_empty_bounding_box() -> Result<GeometryReport, MeshError> {
        let mut mesh = SurfaceMesh::new();
        
        let point_a = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let point_b = mesh.add_vertex(Point::new(0.0, 0.0, 1.0));
        let point_c = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        let point_d = mesh.add_vertex(Point::new(0.0, 1.0, 1.0));
        
        mesh.add_triangle([point_a, point_b, point_c])?;
        mesh.add_triangle([point_b, point_a, point_d])?;
        
        mesh.add_region(Region::new(&"region".to_string(), 0, 2));
        
        let topology = Topology::new(&mesh);
        match GeometryReport::new(mesh, topology) {
            Ok(report) => Ok(report),
            Err(error) => panic!("Could not create the geometry report: {error}")
        }
    }
    
    #[test]
    fn mesher_params_get_succesfully_created() {
        let user_inputs = match UserInputs::new(Some(VALID_INITIAL_THICKNESS), None, VALID_N_LAYERS, VALID_EXPANSION_RATIO) {
            Ok(inputs) => inputs,
            Err(error) => panic!("Could not create the user inputs needed for the test: {error}")
        };
        
        let geometry_report = match create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report needed for the test: {error}"),
        };
        
        let mesher_params = match MesherParams::new(&user_inputs, &geometry_report) {
            Ok(params) => params,
            Err(error) => panic!("An error occurred when creating the struct mesher_params: {error}"),
        };
        
        assert_eq!(mesher_params.domain.vertices.len(), 8);
        
        assert!(mesher_params.included_angle >= (180 - MesherParams::MAX_RESOLVE_FEATURE_ANGLE));
        assert!(mesher_params.included_angle <= (180 - MesherParams::MIN_RESOLVE_FEATURE_ANGLE));

        assert!(mesher_params.domain.n_cells[0] > 0);
        assert!(mesher_params.domain.n_cells[1] > 0);
        assert!(mesher_params.domain.n_cells[2] > 0);
    }
    
    #[test]
    fn can_not_create_with_an_empty_bounding_box() {
        let user_inputs = match UserInputs::new(Some(VALID_INITIAL_THICKNESS), None, VALID_N_LAYERS, VALID_EXPANSION_RATIO) {
            Ok(inputs) => inputs,
            Err(error) => panic!("Could not create the user inputs needed for the test: {error}"),
        };

        let geometry_report = match create_geometry_report_with_empty_bounding_box() {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report needed for the test: {error}"),
        };

        let result = MesherParams::new(&user_inputs, &geometry_report);
        assert!(matches!(result, Err(EngineError::EmptyBoundingBox)));
    }
    
    #[test]
    fn can_not_create_with_invalid_total_thickness() {
        let user_inputs = match UserInputs::new(Some(0.2), None, 10, 1.5) {
            Ok(inputs) => inputs,
            Err(error) => panic!("Could not create the user inputs needed for the test: {error}"),
        };

        let geometry_report = match create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report needed for the test: {error}"),
        };

        let result = MesherParams::new(&user_inputs, &geometry_report);
        assert!(matches!(result, Err(EngineError::InvalidTotalThickness { .. })));
    }      
}