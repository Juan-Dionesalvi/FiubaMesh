
use std::collections::HashMap;
use crate::engine::otsu_threshold::get_otsu_threshold;
use crate::UserInputs;
use crate::engine::domain::Domain;
use crate::engine::castellated_params::CastellatedParams;
use crate::engine::layer_params::LayerParams;
use crate::engine::region_params::RegionParams;
use crate::engine::program_inputs::ProgramInputs;
use crate::engine::engine_errors::EngineError;
use crate::analysis::geometry_report::GeometryReport;
use crate::engine::validators::ValidateFloat;


#[derive(Debug, Clone)]
pub struct MesherParams {
    pub domain: Domain,
    pub included_angle: usize,
    pub castellated: CastellatedParams,
    pub layers: LayerParams,
    pub regions: Vec<RegionParams>,
}

impl MesherParams {
    const MIN_RESOLVE_FEATURE_ANGLE: usize = 20;
    const MAX_RESOLVE_FEATURE_ANGLE: usize = 60;
    
    const HIGH_REFINEMENT_REWARD: f64 = 100.0;
    const BBOX_LOW_RESOLUTION_PUNISHMENT: f64 = 50.0;
    
    pub const MIN_REFINEMENT: usize = 3;
    pub const MAX_REFINEMENT: usize = 7;
    
    pub fn new(user_inputs: &UserInputs, geometry_report: &GeometryReport, program_inputs: &ProgramInputs) -> Result<MesherParams, EngineError> {
        let initial_layer_thickness = user_inputs.get_initial_layer_thickness();
        let final_layer_thickness = user_inputs.get_final_layer_thickness();
        let n_layers = user_inputs.get_n_layers();
        let expansion_ratio = user_inputs.get_expansion_ratio();
        
        let total_thickness = Self::get_total_thickness(expansion_ratio, n_layers, initial_layer_thickness);
    
        let (bbox_min, bbox_max, bbox_length) = Self::get_bbox_values(geometry_report, total_thickness)?;
        
        let (refined_cell_size, n_cells_between_levels) = Self::get_refined_cell_size_and_n_cells_between_levels(final_layer_thickness, total_thickness, n_layers, program_inputs.get_max_global_cells(), geometry_report);
        
        println!("\n\n================");
        println!("refined_cell_size: {}", refined_cell_size);
        println!("n_cells_between_levels: {}", n_cells_between_levels);
        println!("final_layer_thickness: {}", final_layer_thickness);
        println!("Total_thickness = refined_cell_size * {}", total_thickness / refined_cell_size);
        println!("Refined_cell_size = final_layer_thickness * {}", refined_cell_size / final_layer_thickness);
        println!("================\n\n");
        
        let (domain_min, domain_max, n_cells, base_cell_size, max_refinement_level) = Self::build_domain(bbox_min, bbox_max, bbox_length, refined_cell_size, n_layers, geometry_report.get_total_area(), program_inputs.get_max_global_cells(), n_cells_between_levels);
        
        Self::check_cells_per_axis(n_cells)?;
        
        let threshold = get_otsu_threshold(geometry_report).clamp(Self::MIN_RESOLVE_FEATURE_ANGLE, Self::MAX_RESOLVE_FEATURE_ANGLE);
        
        let regions = RegionParams::create_regions_from_geometry_report(final_layer_thickness, total_thickness, base_cell_size, max_refinement_level, n_layers as usize, program_inputs.uses_fewer_cells(), geometry_report)?;
        
        Ok(MesherParams {
            domain: Domain {
                vertices: Self::get_vertices_in_block_mesh_order(domain_min, domain_max),
                n_cells: n_cells,
            },
            
            included_angle: threshold as usize,
            
            castellated: CastellatedParams::new(domain_min, bbox_min, base_cell_size, n_cells_between_levels, program_inputs, threshold, max_refinement_level, Self::get_min_refinement_level(&regions))?,
            
            layers: LayerParams::new(expansion_ratio, final_layer_thickness, initial_layer_thickness, 180 - threshold)?,
            
            regions,
        })
    }
    
    pub fn with_automatic_inputs(reynolds_number: f64, initial_layer_thickness: f64, boundary_layer_length: f64, tbl_coverage: f64, geometry_report: &GeometryReport, program_inputs: &ProgramInputs) -> Result<MesherParams, EngineError> {
        const MAX_EXPANSION_RATIO: f64 = 1.3;
        const MAX_FINAL_LAYER_THICKNESS_PROPORTION: f64 = 4.5;
        
        Self::check_automatic_inputs(reynolds_number, initial_layer_thickness, boundary_layer_length, tbl_coverage)?;
        
        let mut expansion_ratio: f64 = 1.15;
        let mut min_layers_to_cover_tbl: usize = 15;
        
        while expansion_ratio <= MAX_EXPANSION_RATIO {
            let mut n_layers: usize = 1;
            let mut tbl_is_not_covered = true;
            
            while tbl_is_not_covered {
                let final_layer_thickness = initial_layer_thickness * expansion_ratio.powf((n_layers as f64) - 1.0);
                let total_thickness = Self::get_total_thickness(expansion_ratio, n_layers, initial_layer_thickness);
                let turbulent_boundary_layer_to_cover = Self::get_tbl_to_cover(reynolds_number, boundary_layer_length, tbl_coverage);
                
                if total_thickness + (final_layer_thickness * expansion_ratio) >= turbulent_boundary_layer_to_cover {                    
                    min_layers_to_cover_tbl = n_layers;
                    tbl_is_not_covered = false;
                    
                    if total_thickness / final_layer_thickness < MAX_FINAL_LAYER_THICKNESS_PROPORTION {
                        let user_inputs = UserInputs::new(Some(initial_layer_thickness), None, n_layers, expansion_ratio)?;
                        
                        return MesherParams::new(&user_inputs, geometry_report, program_inputs);
                    }
                }
                
                n_layers += 1;
            }
            
            expansion_ratio += 0.05;
        }

        let user_inputs = UserInputs::new(Some(initial_layer_thickness), None, min_layers_to_cover_tbl, MAX_EXPANSION_RATIO)?;
        MesherParams::new(&user_inputs, geometry_report, program_inputs)
    }
    
    fn get_n_cells_between_levels(total_thickness: f64, refined_cell_size: f64) -> usize {
        (total_thickness / refined_cell_size).ceil() as usize
    }
    
    fn check_automatic_inputs(reynolds_number: f64, initial_layer_thickness: f64, boundary_layer_length: f64, tbl_coverage: f64) -> Result<usize, EngineError> {
        reynolds_number.ensure_positive_finite("Reynolds number")?;
        initial_layer_thickness.ensure_positive_finite("Reynolds number")?;
        boundary_layer_length.ensure_positive_finite("Reynolds number")?;
        tbl_coverage.ensure_positive_finite("Reynolds number")?;
        
        Ok(0)
    }
    
    fn get_tbl_to_cover(reynolds_number: f64, boundary_layer_length: f64, tbl_coverage: f64) -> f64 {
        const CORRELATION_COEFICIENT: f64 = 0.382;
        
        let turbulent_boundary_layer = (CORRELATION_COEFICIENT * boundary_layer_length) / (reynolds_number.powf(0.2));
        
        turbulent_boundary_layer * tbl_coverage
    }
    
    fn get_min_refinement_level(regions: &Vec<RegionParams>) -> usize {
        let mut min_level = Self::MAX_REFINEMENT;
        
        for region in regions {
            min_level = min_level.min(region.get_min_level());
        }
        
        min_level
    }
    
    // Returns the smallest refined cell size for the mesh, based on the geometry of the stl and the amount of cells available
    fn get_refined_cell_size_and_n_cells_between_levels(final_layer_thickness: f64, total_thickness: f64, n_layers: usize, max_cells: usize, geometry_report: &GeometryReport) -> (f64, usize) {
        let refined_cell_size_per_region = RegionParams::get_cell_size_per_region(final_layer_thickness, total_thickness, geometry_report, true);
        
        let min_cell_size_in_regions = Self::get_min_cell_size_in_regions(refined_cell_size_per_region);
        
        let min_cell_size_allowed = Self::get_min_cell_size_allowed(n_layers, max_cells, geometry_report.get_total_area(), total_thickness, min_cell_size_in_regions);
        
        println!("min_cell_size_in_regions: {}    ------  min_cell_size_allowed: {} ", min_cell_size_in_regions, min_cell_size_allowed);
        
        let refined_cell_size = min_cell_size_allowed.max(min_cell_size_in_regions);
        
        (refined_cell_size, Self::get_n_cells_between_levels(total_thickness, refined_cell_size))
    }
    
    fn get_partial_cells_estimate(n_layers: usize, stl_area: f64, total_thickness: f64, refined_cell_size: f64) -> f64 {
        let n_cells_between_levels = Self::get_n_cells_between_levels(total_thickness, refined_cell_size);
        
        (n_cells_between_levels as f64 + n_layers as f64) * (stl_area / refined_cell_size.powf(2.0))
    }
    
    // Returns the minimum size the surface cell of the mesh can have based on the cell budget
    // Leaves 10% of the cell budget to the domain cells
    fn get_min_cell_size_allowed(n_layers: usize, max_cells: usize, stl_area: f64, total_thickness: f64, min_cell_size_in_regions: f64) -> f64 {
        const SURFACE_CELLS_PERCENTAGE: f64 = 0.85;
        
        let mut min_refined_cell_size: f64 = min_cell_size_in_regions;
        let mut max_refined_cell_size: f64 = min_refined_cell_size * 2.0;

        let adjusted_max_cells = (max_cells as f64) * SURFACE_CELLS_PERCENTAGE;
        
        while Self::get_partial_cells_estimate(n_layers, stl_area, total_thickness, max_refined_cell_size) > adjusted_max_cells {
            max_refined_cell_size *= 2.0;
        }
        
        for _ in 0..60 {
            let center = 0.5 * (min_refined_cell_size + max_refined_cell_size);
            
            if Self::get_partial_cells_estimate(n_layers, stl_area, total_thickness, center) > adjusted_max_cells {
                min_refined_cell_size = center;
            } else {
                max_refined_cell_size = center;
            }
        }
        
        max_refined_cell_size
    }
    
    // Returns the smallest refined cell size across all regions
    fn get_min_cell_size_in_regions(cell_size_per_region: HashMap<String, f64>) -> f64 {
        let mut min_cell_size: f64 = 0.0;
        
        for (_, cell_size) in cell_size_per_region {
            if min_cell_size == 0.0 { min_cell_size = cell_size; }
            
            min_cell_size = min_cell_size.min(cell_size);
        }
        
        min_cell_size
    }

    fn get_refinement_cells(refined_cell_size: f64, base_cell_size: f64, stl_area: f64, n_cells_between_levels: usize) -> f64 {
        let mut current_cell_size = refined_cell_size;
        let mut refinement_cells = 0.0;
        
        while current_cell_size < base_cell_size * 0.99 {
            let faces_at_level = stl_area / current_cell_size.powi(2);
            
            refinement_cells += (n_cells_between_levels as f64) * faces_at_level;
            current_cell_size *= 2.0;
        }
        
        refinement_cells
    }

    fn get_total_cells_estimate(base_cell_size: f64, refined_cell_size: f64, stl_area: f64, domain_volume: f64, n_layers: usize, n_cells_between_levels: usize) -> f64 {
        let aproximate_layer_coverage = 0.92;
        
        let base_cells = domain_volume / base_cell_size.powi(3);
        let surface_faces = stl_area / refined_cell_size.powi(2);
        
        let refinement_cells = Self::get_refinement_cells(refined_cell_size, base_cell_size, stl_area, n_cells_between_levels);
        let layer_cells = (n_layers as f64) * aproximate_layer_coverage * surface_faces;
        
        base_cells + layer_cells + refinement_cells
    }

    // Produces the characteristics of the domain, based on a particular refined cell size
    // It chooses the best option by rewarding a higher level of refinement, whilst punishing low cell definition at any bounding box axis
    fn build_domain(bbox_min: [f64; 3], bbox_max: [f64; 3], bbox_length: [f64; 3], refined_cell_size: f64, n_layers: usize, stl_area: f64, max_cells: usize, n_cells_between_levels: usize) -> ([f64; 3], [f64; 3], [usize;3], f64, usize) {
        const TOTAL_CELLS_PERCENTAGE: f64 = 0.97;
        
        let mut optimal_score = f64::NEG_INFINITY;
        let mut optimal_n_cells: [usize; 3] = [0, 0, 0];
        let mut optimal_domain_min = [0.0; 3];
        let mut optimal_domain_max = [0.0; 3];
        let mut optimal_base_cell_size = 0.0;
        let mut optimal_refinement_level: usize = Self::MIN_REFINEMENT;
        
        for refinement_level in Self::MIN_REFINEMENT..(Self::MAX_REFINEMENT + 1) {    
            
            let base_cell_size: f64 = refined_cell_size * 2.0_f64.powf(refinement_level as f64);
            
            let mut score: f64 = refinement_level as f64 * Self::HIGH_REFINEMENT_REWARD;
            
            score -= Self::get_bbox_coverage_punishment(bbox_length, base_cell_size);
            
            let (domain_min, domain_max, n_cells) = Self::get_domain_values(bbox_min, bbox_max, bbox_length, base_cell_size);
            
            let domain_volume = (domain_max[0] - domain_min[0]) * (domain_max[1] - domain_min[1]) * (domain_max[2] - domain_min[2]);
            
            let total_cells = Self::get_total_cells_estimate(base_cell_size, refined_cell_size, stl_area, domain_volume, n_layers, n_cells_between_levels);
            
            println!("Total_cells: {}   ---  refinement_level: {}   --- score: {}", total_cells, refinement_level, score);
            
            if total_cells > (max_cells as f64) * TOTAL_CELLS_PERCENTAGE {
                continue;
            }
            
            if score > optimal_score {
                optimal_score = score;
                optimal_n_cells = n_cells;
                optimal_domain_min = domain_min;
                optimal_domain_max = domain_max;
                optimal_base_cell_size = base_cell_size;
                optimal_refinement_level = refinement_level;
            }
        }
        
        (optimal_domain_min, optimal_domain_max, optimal_n_cells, optimal_base_cell_size, optimal_refinement_level)
    }
    
    // Returns the domain produced by the bounding box and base cell size provided
    fn get_domain_values(bbox_min: [f64; 3], bbox_max: [f64; 3], bbox_length: [f64; 3], base_cell_size: f64) -> ([f64; 3], [f64; 3], [usize; 3]) {
        const DOMAIN_MARGIN_FACTOR: f64 = 0.75;
        
        let mut domain_min = [0.0; 3];
        let mut domain_max = [0.0; 3];
        let mut n_cells: [usize; 3] = [0, 0, 0];
        
        let max_length = bbox_length[0].max(bbox_length[1].max(bbox_length[2]));
        let margin = DOMAIN_MARGIN_FACTOR * max_length;
        
        for i in 0..3 {
                let center = 0.5 * (bbox_min[i] + bbox_max[i]);
                let wanted_length = (bbox_max[i] - bbox_min[i]) + 2.0 * margin;
                
                // The substraction prevents an extra cell if the division is exact
                // and the floating point gives a result like 60.00000000000001
                n_cells[i] = (wanted_length / base_cell_size - 1e-9).ceil() as usize;
                
                let length = n_cells[i] as f64 * base_cell_size;
                
                domain_min[i] = center - length / 2.0;
                domain_max[i] = center + length / 2.0;
        }
        
        (domain_min, domain_max, n_cells)
    }
    
    // Returns the punishment for low resolution at any bounding box axis
    fn get_bbox_coverage_punishment(bbox_length: [f64; 3], base_cell_size: f64) -> f64 {    
        const MIN_CELLS_AT_BBOX_AXIS: f64 = 20.0;
        
        let mut punishment: f64 = 0.0;
        
        for length in bbox_length {
            if (length / base_cell_size) < MIN_CELLS_AT_BBOX_AXIS  {
                punishment += (MIN_CELLS_AT_BBOX_AXIS - (length / base_cell_size)) * Self::BBOX_LOW_RESOLUTION_PUNISHMENT;
            }
        }
        
        punishment
    }
    
    // Ensures a valid amount of base cells
    fn check_cells_per_axis(n_cells: [usize; 3]) -> Result<usize, EngineError> {
        for amount_of_cells in n_cells {
            if amount_of_cells < 1 {
                return Err(EngineError::ZeroCellsRequired.into());
            }
        }
        
        Ok(0)
    }
    
    // Returns the vertices of the domain in the order required by the blockMesh dictionary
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

    // Returns the sum of the thicknesses of all layers
    fn get_total_thickness(expansion_ratio: f64, n_layers: usize, initial_layer_thickness: f64) -> f64 {
        let mut total_thickness: f64 = 0.0;
            
        for layers in 0..n_layers {
            total_thickness += initial_layer_thickness * expansion_ratio.powf(layers as f64);
        }
        
        total_thickness
    }

    // Returns the bounding box minimum and maximum coordinates and the length of each axis
    // It produces an error if the resulting bounding box is empty at any axis
    // It produces an error if the total thickness of the layers is bigger than MAX_TOTAL_THICKNESS_PERCENTAGE of the smallest axis of the bounding box
    fn get_bbox_values(geometry_report: &GeometryReport, total_thickness: f64) -> Result<([f64; 3], [f64; 3], [f64; 3]), EngineError> {        
        const MAX_TOTAL_THICKNESS_PERCENTAGE: f64 = 0.1; 
        
        let bbox_min = [geometry_report.bbox.x_min, geometry_report.bbox.y_min, geometry_report.bbox.z_min];
        let bbox_max = [geometry_report.bbox.x_max, geometry_report.bbox.y_max, geometry_report.bbox.z_max];
        
        let bbox_length = [bbox_max[0] - bbox_min[0],
                            bbox_max[1] - bbox_min[1],
                            bbox_max[2] - bbox_min[2]];
        
        let min_length = bbox_length[0].min(bbox_length[1]).min(bbox_length[2]);
        
        if bbox_length.iter().any(|&length| length <= 0.0) {
            return Err(EngineError::EmptyBoundingBox.into());
        } else if total_thickness > MAX_TOTAL_THICKNESS_PERCENTAGE * min_length {
            return Err(EngineError::InvalidTotalThickness((MAX_TOTAL_THICKNESS_PERCENTAGE).into()));
        }
        
        Ok((bbox_min, bbox_max, bbox_length))
    }
}

/*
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
        match GeometryReport::new(&mesh, topology) {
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
        match GeometryReport::new(&mesh, topology) {
            Ok(report) => Ok(report),
            Err(error) => panic!("Could not create the geometry report: {error}")
        }
    }
    
    #[test]
    fn mesher_params_get_successfully_created() {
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

*/