use std::collections::HashMap;
use crate::analysis::geometry_report::GeometryReport;
use crate::engine::engine_errors::EngineError;
use crate::engine::validators::ValidateFloat;
use crate::analysis::distribution::Distribution;
use crate::analysis::analysis_errors::AnalysisError;

#[derive(Debug, Clone)]
pub struct RegionParams {
    name: String,
    min_level: usize,
    max_level: usize,
    n_layers: usize,
}


impl RegionParams {
        
    const MAX_SEPARATION_TO_MAX_LEVEL: usize = 3;
    
    const SMALL_QUANTILE: usize = 5;
    const HIGH_QUANTILE: usize = 95;
    
    const MIN_TOTAL_THICKNESS_RATIO: f64 = 0.28;
    const MAX_TOTAL_THICKNESS_RATIO: f64 = 3.5;

    // SHOULD THIS BE MORE FLEXIBLE????
    // This probably makes all meshes have min_level = max_level
    const MAX_FINAL_LAYER_THICKNESS_RATIO: f64 = 2.5;
    
    // Indicates how many cells are required to mesh the thinnest parts of the geometry
    const CELLS_TO_RESOLVE_THICKNESS: f64 = 3.0;
    
    // Indicates how many cells are required to mesh the thinnest gaps of the geometry
    const CELLS_TO_RESOLVE_GAPS: f64 = 5.0;
    
    // Indicates how many cells are required to mesh a curvature of 90 degrees
    const CELLS_PER_90_DEGREES: f64 = 4.0;
    
    pub const CELLS_BETWEEN_LEVELS: f64 = 4.0;
    
    // Creates a new struct with the parameters for the stl regions
    pub fn new(name: String, min_level: usize, max_level: usize, n_layers: usize) -> Result<RegionParams, EngineError> {
        if min_level > max_level {
            return Err(EngineError::InvalidRefinementLevels.into());
        } else if n_layers <= 0 {
            return Err(EngineError::InvalidAmountOfLayers.into());
        }
        
        Ok(RegionParams { name, min_level, max_level, n_layers })
    }
    
    // Returns a vector with the parameters for each region found in the geometry report, based on the sizes of cells produced by the domain and refinement levels available
    pub fn create_regions_from_geometry_report(final_layer_thickness: f64, total_thickness: f64, base_cell_size: f64, max_refinement_level: usize, n_layers: usize, use_fewer_cells: bool, geometry_report: &GeometryReport) -> Result<Vec<RegionParams>, EngineError> {
        let final_layer_thickness = final_layer_thickness.ensure_positive_finite("Final layer thickness")?;
        let total_thickness = total_thickness.ensure_positive_finite("Total thickness")?;
        let base_cell_size = base_cell_size.ensure_positive_finite("Base cell size")?;
        
        if n_layers < 1 {
            return Err(EngineError::InvalidAmountOfLayers.into());
        }
        
        if use_fewer_cells {
            return Self::get_regions_using_fewer_cells(final_layer_thickness, total_thickness, base_cell_size, max_refinement_level, n_layers, geometry_report);
        }
        
        Self::get_regions_with_maximum_quality(final_layer_thickness, total_thickness, base_cell_size, max_refinement_level, n_layers, geometry_report)
    }
    
    fn get_regions_with_maximum_quality(final_layer_thickness: f64, total_thickness: f64, base_cell_size: f64, max_refinement_level: usize, n_layers: usize, geometry_report: &GeometryReport) -> Result<Vec<RegionParams>, EngineError> {
        let mut region_params = Vec::new();
        let refined_cell_sizes = Self::get_cell_size_per_region(final_layer_thickness, total_thickness, geometry_report, true);
        let refinement_level = Self::get_max_refinement_level_in_regions(base_cell_size, max_refinement_level, refined_cell_sizes, geometry_report);
        
        for region_name in geometry_report.get_region_names() { 
            let region = Self::new(region_name.clone(), refinement_level, refinement_level, n_layers)?;
            region_params.push(region);
        }
        
        Ok(region_params)
    }
    
    fn get_max_refinement_level_in_regions(base_cell_size: f64, max_refinement_level: usize, refined_cell_sizes: HashMap<String, f64>, geometry_report: &GeometryReport) -> usize {
        let mut max_level = 1;
        
        for region_name in geometry_report.get_region_names() { 
            max_level = max_level.max(Self::get_level_for_cell_size(base_cell_size, max_refinement_level, refined_cell_sizes[&region_name]));
        }
        
        max_level
    }
    
    fn get_regions_using_fewer_cells(final_layer_thickness: f64, total_thickness: f64, base_cell_size: f64, max_refinement_level: usize, n_layers: usize, geometry_report: &GeometryReport) -> Result<Vec<RegionParams>, EngineError> {
        let mut region_params = Vec::new();
        
        let refined_cell_sizes = Self::get_cell_size_per_region(final_layer_thickness, total_thickness, geometry_report, true);
        let unrefined_cell_sizes = Self::get_cell_size_per_region(final_layer_thickness, total_thickness, geometry_report, false);
        
        for region_name in geometry_report.get_region_names() { 
            let mut min_level = Self::get_level_for_cell_size(base_cell_size, max_refinement_level, unrefined_cell_sizes[&region_name]);
            let max_level = Self::get_level_for_cell_size(base_cell_size, max_refinement_level, refined_cell_sizes[&region_name]);
            
            // Subtracts the argument to max_level, returning zero in case of an underflow
            let min_bound = max_level.saturating_sub(Self::MAX_SEPARATION_TO_MAX_LEVEL);
            
            min_level = min_level.clamp(min_bound, max_level);
            
            let region = Self::new(region_name.clone(), min_level, max_level, n_layers)?;
            
            region_params.push(region);
        }
        
        Ok(region_params)
    }
    
    fn get_level_for_cell_size(base_cell_size: f64, max_refinement_level: usize, cell_size: f64) -> usize {
        for level in 0..max_refinement_level {
            let cell_size_at_level = base_cell_size / 2.0_f64.powf(level as f64);
            
            if cell_size_at_level < cell_size {
                return level;
            }
        }
        
        max_refinement_level
    }
    
    // Returns a Hash Map with the name of each region and their ideal cell size
    // is_refined = true -> Determines the cell size based on the parts of the region that require a higher refinement
    // is_refined = false -> Determines the cell size based on the parts of the region that require a lower refinement
    pub fn get_cell_size_per_region(final_layer_thickness: f64, total_thickness: f64, geometry_report: &GeometryReport, is_refined: bool) -> HashMap<String, f64> {
        let mut cell_size_per_region: HashMap<String, f64> = HashMap::new();
        
        for region_name in geometry_report.get_region_names() {
            let (mut desired_cell_size, updated) = Self::get_cell_size_from_geometry(geometry_report, &region_name, is_refined);
            
            if !updated || desired_cell_size < final_layer_thickness {
                desired_cell_size = final_layer_thickness;
            }
            
            desired_cell_size = desired_cell_size.clamp(final_layer_thickness, final_layer_thickness * Self::MAX_FINAL_LAYER_THICKNESS_RATIO);
            
            // Clamping around this range to ensure that the layers don´t collapse on themselves when extruded
            desired_cell_size = desired_cell_size.clamp(total_thickness * Self::MIN_TOTAL_THICKNESS_RATIO, total_thickness * Self::MAX_TOTAL_THICKNESS_RATIO);
            
            cell_size_per_region.insert(region_name, desired_cell_size);
        }
        
        cell_size_per_region
    }
    
    // Returns the ideal cell size to accommodate either the more complex or simpler parts of the region based on the characteristics provided by the geometry report
    fn get_cell_size_from_geometry(geometry_report: &GeometryReport, region_name: &str, is_refined: bool) -> (f64, bool) {
        let mut desired_cell_size: f64 = 0.0;
        let mut updated = false;
        
        let (thickness_gap_edge_quantile, curvature_quantile) = if is_refined { 
            (Self::SMALL_QUANTILE, Self::HIGH_QUANTILE) 
        } else { 
            (Self::HIGH_QUANTILE, Self::SMALL_QUANTILE) 
        };
        
        if let Some(curvature) = Self::get_quantile(geometry_report.get_curvature_distribution_in_region(&region_name), curvature_quantile) {
            (desired_cell_size, updated) = Self::update_cell_size_with_min(desired_cell_size, updated, 90.0 / (curvature * Self::CELLS_PER_90_DEGREES));
        }
        
        if let Some(thickness) = Self::get_quantile_for_thickness_or_gap(geometry_report.get_thickness_distribution_in_region(&region_name), thickness_gap_edge_quantile) {
            (desired_cell_size, updated) = Self::update_cell_size_with_min(desired_cell_size, updated, thickness / Self::CELLS_TO_RESOLVE_THICKNESS);    
        }
        
        if let Some(gap) = Self::get_quantile_for_thickness_or_gap(geometry_report.get_gap_distribution_in_region(&region_name), thickness_gap_edge_quantile) {
            (desired_cell_size, updated) = Self::update_cell_size_with_min(desired_cell_size, updated, gap / Self::CELLS_TO_RESOLVE_GAPS);    
        }
        
        if let Some(edge_length) = Self::get_quantile(geometry_report.get_edge_length_distribution_in_region(&region_name), thickness_gap_edge_quantile) {
            desired_cell_size = desired_cell_size.max(edge_length);
            updated = true;
        }
        
        (desired_cell_size, updated)
    }    
    
    // Returns the lowest value between 'desired_cell_size' and value
    // If 'updated' is false, it simply returns value and 'updated' as true
    fn update_cell_size_with_min(mut desired_cell_size: f64, mut updated: bool, value: f64) -> (f64, bool) {
        if updated { 
            desired_cell_size = desired_cell_size.min(value);
        } else {
            desired_cell_size = value;
            updated = true;
        }
        (desired_cell_size, updated)
    }
    
    // Returns the quantile wanted from the distribution received, enclosed in an Option
    // If it can not get the quantile, returns None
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
    
    // Same as get_quantile but takes into consideration that the thickness and gap distributions can be None
    fn get_quantile_for_thickness_or_gap(distribution_received: Result<Option<&Distribution>, AnalysisError>, quantile: usize) -> Option<f64> {
        return match distribution_received {
                Ok(distribution) => {
                    let quantile = match distribution?.quantile(quantile) {
                        Ok(result) => Some(result),
                        Err(_) => None,
                    };
                    quantile
                },
                Err(_) => None,
        };
    }
    
    pub fn get_name(&self) -> &str {
        &self.name
    }
    
    pub fn get_min_level(&self) -> usize {
        self.min_level
    }
    
    pub fn get_max_level(&self) -> usize {
        self.max_level
    }
    
    pub fn get_n_layers(&self) -> usize {
        self.n_layers
    }
}

/*
#[cfg(test)]

mod tests {
    use super::*;
    use crate::mesh::{SurfaceMesh, Topology, Region, Point};
    use crate::analysis::geometry_report::GeometryReport;
    
    const MIN_LEVEL: usize = 1;
    const MAX_LEVEL: usize = 3;
    const N_LAYERS: usize = 5;
    const FINAL_LAYER_THICKNESS: f64 = 0.5;
    const TOTAL_THICKNESS: f64 = 2.0;
    const BASE_CELL_SIZE: f64 = 1.0;
    const MAX_REFINEMENT_LEVEL: usize = 3;
    
    
    fn create_geometry_report_with_unitary_cube() -> GeometryReport {
        let vertices = vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(1.0, 0.0, 0.0),
            Point::new(1.0, 1.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
            Point::new(0.0, 0.0, 1.0),
            Point::new(1.0, 0.0, 1.0),
            Point::new(1.0, 1.0, 1.0),
            Point::new(0.0, 1.0, 1.0),
        ];
        
        let triangles = vec![
            [0, 4, 7], 
            [0, 7, 3],
            [0, 1, 5],
            [0, 5, 4],
            [0, 2, 1],
            [0, 3, 2],
        ];
        
        let mut mesh = SurfaceMesh::new();
        
        for vertex in vertices {
            mesh.add_vertex(vertex);
        }
        
        for triangle in triangles {
            match mesh.add_triangle(triangle) {
                Ok(_) => (),
                Err(error) => panic!("Could not create the mesh to perform the test: {}", error),
            }
        }
        
        mesh.add_region(Region::new(&String::from("region"), 0, 6));
        
        let topology = Topology::new(&mesh);
        
        match GeometryReport::new(&mesh, topology) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report needed for the test: {}", error),
        }
    }
    
    #[test]
    fn region_params_gets_successfully_created() {
        let name = String::from("region");
        
        let params = match RegionParams::new(name.clone(), MIN_LEVEL, MAX_LEVEL, N_LAYERS) {
            Ok(result) => result,
            Err(error) => panic!("Could not create the parameters of a region: {}", error),
        };
        
        assert_eq!(params.get_name(), "region");
        assert_eq!(params.get_min_level(), MIN_LEVEL);
        assert_eq!(params.get_max_level(), MAX_LEVEL);
        assert_eq!(params.get_n_layers(), N_LAYERS);
    }
    
    #[test]
    fn region_params_from_geometry_report_get_successfully_created() {
        let report = create_geometry_report_with_unitary_cube();
        
        let regions = match RegionParams::create_regions_from_geometry_report(FINAL_LAYER_THICKNESS, TOTAL_THICKNESS, BASE_CELL_SIZE, MAX_REFINEMENT_LEVEL, N_LAYERS, &report) {
            Ok(result) => result,
            Err(error) => panic!("Could not create region params from geometry report: {}", error),
        };
        
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].get_name(), "region");
        assert_eq!(regions[0].get_n_layers(), N_LAYERS);
    }
    
    #[test]
    fn cell_sizes_per_region_are_valid_values() {
        let report = create_geometry_report_with_unitary_cube();
        
        let cell_sizes_refined = RegionParams::get_cell_size_per_region(FINAL_LAYER_THICKNESS, TOTAL_THICKNESS, &report, true);
        let cell_sizes_unrefined = RegionParams::get_cell_size_per_region(FINAL_LAYER_THICKNESS, TOTAL_THICKNESS, &report, false);
        
        assert!(cell_sizes_refined.contains_key("region"));
        assert!(cell_sizes_unrefined.contains_key("region"));
        
        assert!(cell_sizes_refined["region"] > 0.0 &&  cell_sizes_unrefined["region"] > 0.0);
    }
    
    
    #[test]
    fn can_not_create_with_invalid_refinement_levels() {
        let name = String::from("region");
        
        let result = RegionParams::new(name.clone(), 5, 4, N_LAYERS);
        assert!(matches!(result, Err(EngineError::InvalidRefinementLevels)));    
    }
    
    #[test]
    fn can_not_create_with_invalid_amount_of_layers() {
        let report = create_geometry_report_with_unitary_cube();
        
        let result = RegionParams::create_regions_from_geometry_report(FINAL_LAYER_THICKNESS, TOTAL_THICKNESS, BASE_CELL_SIZE, MAX_REFINEMENT_LEVEL, 0, &report); 
        assert!(matches!(result, Err(EngineError::InvalidAmountOfLayers)));
    }
    
    #[test]
    fn can_not_create_with_invalid_thickness() {
        let report = create_geometry_report_with_unitary_cube();
        
        let result = RegionParams::create_regions_from_geometry_report(FINAL_LAYER_THICKNESS, -2.0, BASE_CELL_SIZE, MAX_REFINEMENT_LEVEL, N_LAYERS, &report);
        assert!(matches!(result, Err(EngineError::NonPositiveFiniteFloat( .. ))));
        
        let result = RegionParams::create_regions_from_geometry_report(-0.5, TOTAL_THICKNESS, BASE_CELL_SIZE, MAX_REFINEMENT_LEVEL, N_LAYERS, &report);
        assert!(matches!(result, Err(EngineError::NonPositiveFiniteFloat( .. ))));
    }
    
}

*/