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
    // Determines the relation between the size of the surface cells and the final layer.
    // A value of k closer to 1 means a smoother transition but more cells.
    const K_SURFACE: f64 = 2.0;
        
    // A level higher than this would produce a mesh that is too big.
    const MAX_ALLOWED_LEVEL: usize = 8;
        
    const MAX_SEPARATION_TO_MAX_LEVEL: usize = 3;
    const MIN_SEPARATION_TO_MAX_LEVEL: usize = 1;
    
    const SMALL_QUANTILE: usize = 5;
    const HIGH_QUANTILE: usize = 95;
    
    const MIN_TOTAL_THICKNESS_RATIO: f64 = 0.35;
    const MAX_TOTAL_THICKNESS_RATIO: f64 = 3.0;
    
    const MAX_FINAL_LAYER_THICKNESS_RATIO: f64 = 2.75;
    
    // Indicates how many cells are required to mesh the thinnest parts of the geometry
    const CELLS_TO_RESOLVE_THICKNESS: f64 = 3.0;
    
    // Indicates how many cells are required to mesh the thinnest gaps of the geometry
    const CELLS_TO_RESOLVE_GAPS: f64 = 5.0;
    
    // Indicates how many cells are required to mesh a curvature of 90 degrees
    const CELLS_PER_90_DEGREES: f64 = 4.0;
    
    const STL_AREA: f64 = 0.03524719544;
    
    
    pub const CELLS_BETWEEN_LEVELS: f64 = 2.0;
    
    pub fn new(name: String, min_level: usize, max_level: usize, n_layers: usize) -> RegionParams {
        RegionParams { name, min_level, max_level, n_layers }
    }
    
    pub fn create_regions_from_geometry_report(final_layer_thickness: f64, base_cell_size: f64, n_layers: usize, geometry_report: &GeometryReport) -> Result<Vec<RegionParams>, EngineError> {        
        let final_layer_thickness = final_layer_thickness.ensure_positive_finite("Final layer thickness")?;
        
        if n_layers < 1 {
            return Err(EngineError::InvalidAmountOfLayers.into());
        }
        
        let mut region_params = Vec::new();
        
        
        
        
        
        
        
        
        
        let wanted_cell_size = Self::K_SURFACE * final_layer_thickness;
        
        for region_name in geometry_report.get_region_names() {
            let small_edge = geometry_report
                .get_edge_length_distribution_in_region(&region_name)
                .unwrap_or_else(|error| {
                    panic!("Could not get the edge length distribution in region: {error}")
                })
                .quantile(Self::PERCENTAGE_OF_EDGES_LEFT_OUT_AT_MAX_LEVEL)
                .unwrap_or_else(|error| panic!("Could not get the quantile edge in region: {error}"));
            
            // Se quiere que el mayor nivel de refinamiento logre adaptarse a las aristas del stl y a su vez tenga una transicion suave con las celdas base
            // Si el tamaño de las celdas base es menor al de las aristas mas cortas del stl, no tiene sentido refinar más porque no va a dar ninguna ventaja geométrica a la hora de mallar
            if small_edge > wanted_cell_size {
                println!("The triangles are bigger than the desired cell size, a further level of refinement would yield no advantages.");
            }
            let target_cell_size = wanted_cell_size.max(small_edge);
            
            let max_level = Self::get_max_level(base_cell_size, target_cell_size, &region_name);
            
            let long_edge = geometry_report
                .get_edge_length_distribution_in_region(&region_name)
                .unwrap_or_else(|error| {
                    panic!("Could not get the edge length distribution in region: {error}")
                })
                .quantile(Self::PERCENTAGE_OF_EDGES_COVERED_AT_MIN_LEVEL)
                .unwrap_or_else(|error| panic!("Could not get the quantile edge in region: {error}"));

            let mut min_level = Self::level_for_size(base_cell_size, long_edge);
            
            // Subtracts the argument to max_level, returning zero in case of an underflow
            let min_bound = max_level.saturating_sub(Self::MAX_SEPARATION_TO_MAX_LEVEL);
            
            min_level = min_level.clamp(min_bound, max_level);
            min_level = min_level.max(0);
            
            region_params.push(Self::new(region_name.clone(), min_level, max_level, n_layers));
        }   
            
        Ok(region_params)
    }
    
    
    
    pub fn get_refined_cell_size(final_layer_thickness: f64, total_thickness: f64, n_layers: usize, geometry_report: &GeometryReport) -> f64 {
        let refined_cell_size_per_region = Self::get_region_cell_sizes(geometry_report, final_layer_thickness, total_thickness);
        
        let min_cell_size_allowed = Self::get_min_cell_size_allowed(n_layers);
        
        min_cell_size_allowed.max(Self::get_min_cell_size_in_regions(refined_cell_size_per_region))   
    }
    
    
    
    fn get_min_cell_size_allowed(n_layers: usize, max_cells: usize) -> f64 {
        (Self::STL_AREA * (Self::CELLS_BETWEEN_LEVELS + n_layers as f64) / (max_cells as f64) * 0.85).sqrt()
    }
        
    fn get_min_cell_size_in_regions(cell_size_per_region: HashMap<String, f64>) -> f64 {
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

    
    
    
    
    fn get_max_level(base_cell_size: f64, target_cell_size: f64, region_name: &str) -> usize {
        let wanted_max_level = Self::level_for_size(base_cell_size, target_cell_size);
        if wanted_max_level > Self::MAX_ALLOWED_LEVEL {
            println!("The layers are too thin for the geometry at region '{}', the required level would be {}.", region_name, wanted_max_level);
            println!("Applying maximum allowed level at region ({}).", Self::MAX_ALLOWED_LEVEL);
        }
        
        wanted_max_level.min(Self::MAX_ALLOWED_LEVEL)
    }
    
    fn level_for_size(base_cell_size: f64, target_size: f64) -> usize {
        (base_cell_size / target_size).log2().ceil().max(0.0) as usize
    }
    
    pub fn get_values(&self) -> (&str, usize, usize, usize) {
        (&self.name, self.min_level, self.max_level, self.n_layers)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Point, Region, SurfaceMesh, Topology, MeshError};
    
    const VALID_MIN_LEVEL: usize = 5;
    const VALID_MAX_LEVEL: usize = 6;
    const VALID_N_LAYERS: usize = 3;
    
    fn create_geometry_report_with_a_square(region_names: &[&str]) -> Result<GeometryReport, MeshError> {
        let mut mesh = SurfaceMesh::new();
        let mut triangle_counter = 0;
        
        for name in region_names {
            let start = triangle_counter;
            
            let point_a = mesh.add_vertex(Point::new(0.0, 0.0, triangle_counter as f64));
            let point_b = mesh.add_vertex(Point::new(1.0, 0.0, triangle_counter as f64));
            let point_c = mesh.add_vertex(Point::new(0.0, 1.0, triangle_counter as f64));
            let point_d = mesh.add_vertex(Point::new(1.0, 1.0, triangle_counter as f64));
            
            mesh.add_triangle([point_a, point_b, point_c])?;
            mesh.add_triangle([point_b, point_d, point_c])?;
            triangle_counter += 2;
            
            mesh.add_region(Region::new(&name.to_string(), start, triangle_counter));
        }
        
        let topology = Topology::new(&mesh);
        match GeometryReport::new(mesh, topology) {
            Ok(report) => Ok(report),
            Err(error) => panic!("Could not create the geometry report: {error}")
        }  
    }
    
    #[test]
    fn region_params_gets_succesfully_created() {
        let name = "region";
        
        let region_params = RegionParams::new(name.to_string(), VALID_MIN_LEVEL, VALID_MAX_LEVEL, VALID_N_LAYERS);
        let (region_name, min_level, max_level, n_layers) = region_params.get_values();
        
        assert_eq!(region_name, name);
        assert_eq!(min_level, VALID_MIN_LEVEL);
        assert_eq!(max_level, VALID_MAX_LEVEL);
        assert_eq!(n_layers, VALID_N_LAYERS);
    }
    
    #[test]
    fn test_create_regions_success() {
        let name_1 = "region1";
        let name_2 = "region2";
        let final_layer_thickness = 0.1;
        let base_cell_size = 2.0;
        
        let geometry_report = match create_geometry_report_with_a_square(&[name_1, name_2]) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report: {error}"),
        };
        
        let regions = match RegionParams::create_regions_from_geometry_report(final_layer_thickness, base_cell_size, VALID_N_LAYERS, &geometry_report) {
            Ok(region_params) => region_params,
            Err(error) => panic!("Could not create the region parameters from the geometry report given: {error}"),
        };

        assert_eq!(regions.len(), 2);

        let (name_region_1, min_level, max_level, n_layers) = regions[0].get_values();
        assert_eq!(name_region_1, name_1);
        assert!(min_level <= max_level);
        assert_eq!(n_layers, n_layers);

        let (name_region_2, _, _, _) = regions[1].get_values();
        assert_eq!(name_region_2, name_2);
    }
    
    #[test]
    fn max_level_can_not_be_absurdly_high() {
        let geometry_report = match create_geometry_report_with_a_square(&["region"]) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report to perform the test: {error}"),
        };

        let final_layer_thickness = 0.005;
        let base_cell_size = 10000.0;

        let regions = match RegionParams::create_regions_from_geometry_report(final_layer_thickness, base_cell_size, VALID_N_LAYERS, &geometry_report) {
            Ok(region_params) => region_params,
            Err(error) => panic!("Could not create the region parameters from the geometry report given: {error}"),
        };
        
        let (_, _, max_level, _) = regions[0].get_values();
        
        assert!(max_level <= RegionParams::MAX_ALLOWED_LEVEL);
    }
    
    #[test]
    fn min_level_must_be_clamped_around_max_level() {
        let geometry_report = match create_geometry_report_with_a_square(&["region"]) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report to perform the test: {error}"),
        };
        
        let regions = match RegionParams::create_regions_from_geometry_report(0.1, 4.0, 3, &geometry_report) {
            Ok(region_params) => region_params,
            Err(error) => panic!("Could not create the region parameters from the geometry report given: {error}"),
        };
        
        let (_, min_level, max_level, _) = regions[0].get_values();

        let min_bound = max_level.saturating_sub(RegionParams::MAX_SEPARATION_TO_MAX_LEVEL);
        let max_bound = max_level.saturating_sub(RegionParams::MIN_SEPARATION_TO_MAX_LEVEL);

        assert!(min_level >= min_bound);
        assert!(min_level <= max_bound);
    }
    
    #[test]
    fn the_amount_of_layers_can_not_be_less_than_one() {
        let geometry_report = match create_geometry_report_with_a_square(&["region"]) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report to perform the test: {error}"),
        };
        
        let result = RegionParams::create_regions_from_geometry_report(0.1, 1.0, 0, &geometry_report);
        
        assert!(matches!(result, Err(EngineError::InvalidAmountOfLayers)));
    }
    
    #[test]
    fn can_not_create_with_invalid_final_layer_thickness() {
        let geometry_report = match create_geometry_report_with_a_square(&["region"]) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report to perform the test: {error}"),
        };
        
        let invalid_values = [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

        for &val in &invalid_values {
            let result = RegionParams::create_regions_from_geometry_report(val, 1.0, 3, &geometry_report);
            assert!(result.is_err(), "Se esperaba error para final_layer_thickness = {val}");
        }
    }
    
    #[test]
    fn can_not_create_with_invalid_base_cell_size() {
        let geometry_report = match create_geometry_report_with_a_square(&["region"]) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report to perform the test: {error}"),
        };
        
        let invalid_values = [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

        for &val in &invalid_values {
            let result = RegionParams::create_regions_from_geometry_report(0.1, val, 3, &geometry_report);
            assert!(result.is_err(), "Se esperaba error para base_cell_size = {val}");
        }
    }
}