
use crate::ProgramInputs;
use crate::engine::region_params::RegionParams;
use crate::GeometryReport;
use std::collections::HashMap;
use crate::engine::engine_errors::EngineError;


#[derive(Debug, Clone)]
pub struct DomainParams {
    base_cell_size: f64,
    max_refinement_level: usize,
    n_cells_between_levels: usize,
    domain_min: [f64; 3],
    domain_max: [f64; 3],
    n_cells: [usize; 3],
}

impl DomainParams {    
    const HIGH_REFINEMENT_REWARD: f64 = 100.0;
    const BBOX_LOW_RESOLUTION_PUNISHMENT: f64 = 50.0;
    
    pub const MIN_REFINEMENT: usize = 3;
    pub const MAX_REFINEMENT: usize = 7;
    
    pub fn new(final_layer_thickness: f64, total_thickness: f64, n_layers: usize, max_cells: usize, bbox_max: [f64; 3], bbox_min: [f64; 3], geometry_report: &GeometryReport, program_inputs: &ProgramInputs) -> Result<DomainParams, EngineError> {
        
        let refined_cell_size = Self::calculate_refined_cell_size(final_layer_thickness, total_thickness, n_layers, max_cells, geometry_report, program_inputs)?;
        
        let n_cells_between_levels = Self::calculate_n_cells_between_levels(total_thickness, refined_cell_size);
        
        let (domain_min, domain_max, n_cells, base_cell_size, max_refinement_level) = Self::build_domain(bbox_min, bbox_max, refined_cell_size, n_layers, geometry_report.get_total_area(), max_cells, n_cells_between_levels, program_inputs)?;
        
        println!("\n\n================");
        println!("Base cell size: {}", base_cell_size);
        println!("refined_cell_size: {}", refined_cell_size);
        //println!("n_cells_between_levels: {}", n_cells_between_levels);
        //println!("final_layer_thickness: {}", final_layer_thickness);
        //println!("Total_thickness = refined_cell_size * {}", total_thickness / refined_cell_size);
        //println!("Refined_cell_size = final_layer_thickness * {}", refined_cell_size / final_layer_thickness);
        println!("================\n\n");
        
        Ok(DomainParams {
            base_cell_size,
            max_refinement_level,
            n_cells_between_levels,
            domain_min,
            domain_max,
            n_cells,
        })
    }
    
    fn build_domain(bbox_min: [f64; 3], bbox_max: [f64; 3], refined_cell_size: f64, n_layers: usize, stl_area: f64, max_cells: usize, n_cells_between_levels: usize, program_inputs: &ProgramInputs) -> Result<([f64; 3], [f64; 3], [usize;3], f64, usize), EngineError> {
        let given_domain_min = program_inputs.get_domain_min();
        let given_domain_max = program_inputs.get_domain_max();
        let given_base_cell_size = program_inputs.get_base_cell_size();
        let given_refined_cell_size = program_inputs.get_refined_cell_size();
        
        let mut domain_min: [f64; 3];
        let mut domain_max: [f64; 3];
        let mut n_cells: [usize; 3];
        
        (domain_min, domain_max) = match (given_domain_min, given_domain_max) {
            (Some(min), Some(max)) => (min, max),
            (_, _) => Self::get_domain_points_from_bbox(bbox_min, bbox_max),
        };
        
        match given_base_cell_size {
            Some(base_cell_size) => {
                (domain_min, domain_max, n_cells, _) = Self::get_adjusted_domain_values(domain_min, domain_max, base_cell_size);
                
                let max_refinement_level = Self::calculate_max_refinement_level(base_cell_size, given_refined_cell_size, refined_cell_size);
                
                return Ok((domain_min, domain_max, n_cells, base_cell_size, max_refinement_level));
            }, 
            None => {
                println!("flkfsdjlafkjl");
                return Self::build_domain_from_refined_cell_size(domain_min, domain_max, Self::get_axes_lengths(bbox_min, bbox_max), refined_cell_size, n_layers, stl_area, max_cells, n_cells_between_levels, program_inputs.get_min_cells_at_bbox_axis());
            },
        };
    }
    
    fn calculate_max_refinement_level(base_cell_size: f64, given_refined_cell_size: Option<f64>, refined_cell_size: f64) -> usize {
        let mut max_refinement_level = 0;
        
        match given_refined_cell_size {
            Some(_) => {
                max_refinement_level = (base_cell_size / refined_cell_size).log2().round() as usize;
            },
            None =>  {
                let mut current_cell_size = base_cell_size;
            
                while current_cell_size > refined_cell_size {
                    max_refinement_level += 1;
                    current_cell_size /= 2.0;
                }
            },
        };
        
        max_refinement_level
    }
    
    fn calculate_n_cells_between_levels(total_thickness: f64, refined_cell_size: f64) -> usize {
        (total_thickness / refined_cell_size).ceil() as usize
    }
    
    // Returns the smallest refined cell size for the mesh, based on the geometry of the stl and the amount of cells available
    fn calculate_refined_cell_size(final_layer_thickness: f64, total_thickness: f64, n_layers: usize, max_cells: usize, geometry_report: &GeometryReport, program_inputs: &ProgramInputs) -> Result<f64, EngineError> {
        let refined_cell_size_per_region = RegionParams::get_cell_size_per_region(final_layer_thickness, total_thickness, geometry_report, true);
        
        let min_cell_size_in_regions = Self::get_min_cell_size_in_regions(refined_cell_size_per_region);
        
        let min_cell_size_allowed = Self::get_min_cell_size_allowed(n_layers, max_cells, geometry_report.get_total_area(), total_thickness, min_cell_size_in_regions);
        
        if program_inputs.get_refined_cell_size().is_some_and(|wanted_size| wanted_size < min_cell_size_allowed) {
            return Err(EngineError::InvalidRefinedCellSize.into());
        }
        
        let wanted_refined_cell_size = match program_inputs.get_refined_cell_size() {
            Some(size) => size,
            None => min_cell_size_allowed,
        };
        
        Ok(wanted_refined_cell_size.max(min_cell_size_allowed.max(min_cell_size_in_regions)))
    }
    
    fn get_partial_cells_estimate(n_layers: usize, stl_area: f64, total_thickness: f64, refined_cell_size: f64) -> f64 {
        let n_cells_between_levels = Self::calculate_n_cells_between_levels(total_thickness, refined_cell_size);
        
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

    fn get_axes_lengths(min_coordinates: [f64; 3], max_coordinates: [f64; 3]) -> [f64; 3] {
        [max_coordinates[0] - min_coordinates[0], max_coordinates[1] - min_coordinates[1], max_coordinates[2] - min_coordinates[2]]
    }

    // Produces the characteristics of the domain, based on a particular refined cell size
    // It chooses the best option by rewarding a higher level of refinement, whilst punishing low cell definition at any bounding box axis
    fn build_domain_from_refined_cell_size(domain_min: [f64; 3], domain_max: [f64; 3], bbox_length: [f64; 3], refined_cell_size: f64, n_layers: usize, stl_area: f64, max_cells: usize, n_cells_between_levels: usize, min_cells_at_bbox_axis: Option<usize>) -> Result<([f64; 3], [f64; 3], [usize;3], f64, usize), EngineError> {
        const TOTAL_CELLS_PERCENTAGE: f64 = 0.97;
        
        let mut optimal_score = f64::NEG_INFINITY;
        let mut optimal_n_cells: [usize; 3] = [0, 0, 0];
        let mut optimal_domain_min = [0.0; 3];
        let mut optimal_domain_max = [0.0; 3];
        let mut optimal_base_cell_size = 0.0;
        let mut optimal_refinement_level: usize = Self::MIN_REFINEMENT;
        
        for refinement_level in Self::MIN_REFINEMENT..(Self::MAX_REFINEMENT + 1) {    
            let base_cell_size = refined_cell_size * 2.0_f64.powf(refinement_level as f64);
            
            let score = (refinement_level as f64 * Self::HIGH_REFINEMENT_REWARD) - Self::get_bbox_coverage_punishment(bbox_length, base_cell_size, min_cells_at_bbox_axis);
            
            let (domain_min, domain_max, n_cells, domain_volume) = Self::get_adjusted_domain_values(domain_min, domain_max, base_cell_size);
            
            let total_cells = Self::get_total_cells_estimate(base_cell_size, refined_cell_size, stl_area, domain_volume, n_layers, n_cells_between_levels);
            
            println!("Total_cells: {}   ---  refinement_level: {}   --- score: {}", total_cells, refinement_level, score);
            
            if total_cells > (max_cells as f64) * TOTAL_CELLS_PERCENTAGE {
                if refinement_level == Self::MAX_REFINEMENT {
                    return Err(EngineError::InsufficientAmountOfCells.into());
                }
                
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
        
        Ok((optimal_domain_min, optimal_domain_max, optimal_n_cells, optimal_base_cell_size, optimal_refinement_level))
    }
    
    fn get_domain_points_from_bbox(bbox_min: [f64; 3], bbox_max: [f64; 3]) -> ([f64; 3], [f64; 3]) {
        const DOMAIN_MARGIN_FACTOR: f64 = 0.75;
        
        let bbox_length = Self::get_axes_lengths(bbox_min, bbox_max);
        let max_length = bbox_length[0].max(bbox_length[1].max(bbox_length[2]));
        let margin = DOMAIN_MARGIN_FACTOR * max_length;
        
        let domain_min = [bbox_min[0] - margin, bbox_min[1] - margin, bbox_min[2] - margin];
        
        let domain_max = [bbox_max[0] + margin, bbox_max[1] + margin, bbox_max[2] + margin];
        
        (domain_min, domain_max)
        
    }
    
    // Returns the domain produced by the bounding box and base cell size provided
    fn get_adjusted_domain_values(given_domain_min: [f64; 3], given_domain_max: [f64; 3], base_cell_size: f64) -> ([f64; 3], [f64; 3], [usize; 3], f64) {
        const AXIS_AMOUNT: usize = 3;
        
        let mut domain_min = [0.0; 3];
        let mut domain_max = [0.0; 3];
        let mut n_cells: [usize; 3] = [0, 0, 0];
        
        for axis_index in 0..AXIS_AMOUNT {
                let center = 0.5 * (given_domain_min[axis_index] + given_domain_max[axis_index]);
                let wanted_length = (given_domain_max[axis_index] - given_domain_min[axis_index]);
                
                // The substraction prevents an extra cell if the division is exact
                // and the floating point gives a result like 60.00000000000001
                n_cells[axis_index] = (wanted_length / base_cell_size - 1e-9).ceil() as usize;
                
                let length = n_cells[axis_index] as f64 * base_cell_size;
                
                domain_min[axis_index] = center - length / 2.0;
                domain_max[axis_index] = center + length / 2.0;
        }
        
        let domain_volume = (domain_max[0] - domain_min[0]) * (domain_max[1] - domain_min[1]) * (domain_max[2] - domain_min[2]);
        
        (domain_min, domain_max, n_cells, domain_volume)
    }
    
    // Returns the punishment for low resolution at any bounding box axis
    fn get_bbox_coverage_punishment(bbox_length: [f64; 3], base_cell_size: f64, min_cells_at_bbox_axis: Option<usize>) -> f64 {    
        let min_cells_at_bbox_axis = match min_cells_at_bbox_axis {
            Some(cells) => cells as f64,
            None => 20.0,
        };
        
        
        let mut punishment: f64 = 0.0;
        
        for length in bbox_length {
            if (length / base_cell_size) < min_cells_at_bbox_axis  {
                punishment += (min_cells_at_bbox_axis - (length / base_cell_size)) * Self::BBOX_LOW_RESOLUTION_PUNISHMENT;
            }
        }
        
        punishment
    }

    pub fn get_base_cell_size(&self) -> f64 {
        self.base_cell_size
    }
    
    pub fn get_max_refinement_level(&self) -> usize {
        self.max_refinement_level
    }
    
    pub fn get_n_cells_between_levels(&self) -> usize {
        self.n_cells_between_levels
    }
    
    pub fn get_domain_min(&self) -> [f64; 3] {
        self.domain_min
    }
    
    pub fn get_domain_max(&self) -> [f64; 3] {
        self.domain_max
    }
    
    pub fn get_n_cells(&self) -> [usize; 3] {
        self.n_cells
    }

   
}
