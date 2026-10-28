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
    
    const MIN_TOTAL_THICKNESS_RATIO: f64 = 0.35;
    const MAX_TOTAL_THICKNESS_RATIO: f64 = 3.0;

    // SHOULD THIS BE MORE FLEXIBLE????
    // This probably makes all meshes have min_level = max_level
    const MAX_FINAL_LAYER_THICKNESS_RATIO: f64 = 2.75;
    
    // Indicates how many cells are required to mesh the thinnest parts of the geometry
    const CELLS_TO_RESOLVE_THICKNESS: f64 = 3.0;
    
    // Indicates how many cells are required to mesh the thinnest gaps of the geometry
    const CELLS_TO_RESOLVE_GAPS: f64 = 5.0;
    
    // Indicates how many cells are required to mesh a curvature of 90 degrees
    const CELLS_PER_90_DEGREES: f64 = 4.0;
    
    const FINAL_LAYER_RATIO_AT_REFINED_LEVEL: f64 = 2.0;
    const FINAL_LAYER_RATIO_AT_UNREFINED_LEVEL: f64 = 2.25;
    
    
    pub const CELLS_BETWEEN_LEVELS: f64 = 2.0;
    
    // Creates a new struct with the parameters for the stl regions
    pub fn new(name: String, min_level: usize, max_level: usize, n_layers: usize) -> RegionParams {
        RegionParams { name, min_level, max_level, n_layers }
    }
    
    // Returns a vector with the parameters for each region found in the geometry report, based on the sizes of cells produced by the domain and refinement levels available
    pub fn create_regions_from_geometry_report(final_layer_thickness: f64, total_thickness: f64, base_cell_size: f64, max_refinement_level: usize, n_layers: usize, geometry_report: &GeometryReport) -> Result<Vec<RegionParams>, EngineError> {        
        let final_layer_thickness = final_layer_thickness.ensure_positive_finite("Final layer thickness")?;
        let total_thickness = total_thickness.ensure_positive_finite("Total thickness")?;
        let base_cell_size = base_cell_size.ensure_positive_finite("Base cell size")?;
        
        if n_layers < 1 {
            return Err(EngineError::InvalidAmountOfLayers.into());
        }
        
        let mut region_params = Vec::new();
        
        let refined_cell_sizes = Self::get_cell_size_per_region(final_layer_thickness, total_thickness, geometry_report, true);
        let unrefined_cell_sizes = Self::get_cell_size_per_region(final_layer_thickness, total_thickness, geometry_report, false);
        
        for region_name in geometry_report.get_region_names() {
            println!("Name: {}  ---  Unrefined_cell_size: {}", region_name, unrefined_cell_sizes[&region_name]);
            
            let mut min_level = Self::get_level_for_cell_size(base_cell_size, max_refinement_level, refined_cell_sizes[&region_name]);
            let max_level = Self::get_level_for_cell_size(base_cell_size, max_refinement_level, unrefined_cell_sizes[&region_name]);
            
            // Subtracts the argument to max_level, returning zero in case of an underflow
            let min_bound = max_level.saturating_sub(Self::MAX_SEPARATION_TO_MAX_LEVEL);
            
            min_level = min_level.clamp(min_bound, max_level);
            
            region_params.push(Self::new(region_name.clone(), min_level, max_level, n_layers));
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
        
        let final_layer_default_ratio = if is_refined {
            Self::FINAL_LAYER_RATIO_AT_REFINED_LEVEL
        } else {
            Self::FINAL_LAYER_RATIO_AT_UNREFINED_LEVEL
        };
        
        for region_name in geometry_report.get_region_names() {
            let (mut desired_cell_size, updated) = Self::get_cell_size_from_geometry(geometry_report, &region_name, is_refined);
            
            if !is_refined {
                println!("Name: {} -- Unrefined_cell_size: {}", region_name, desired_cell_size);
            }
            
            if !updated {
                // Default value if no quantiles could be accesed
                cell_size_per_region.insert(region_name, final_layer_thickness * final_layer_default_ratio);
                continue;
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
            (desired_cell_size, updated) = Self::update_cell_size_with_min(desired_cell_size, updated, 90.0 / curvature * Self::CELLS_PER_90_DEGREES);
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
    
    pub fn get_values(&self) -> (&str, usize, usize, usize) {
        (&self.name, self.min_level, self.max_level, self.n_layers)
    }
}
