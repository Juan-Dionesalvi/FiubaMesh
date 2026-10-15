use crate::analysis::geometry_report::GeometryReport;
use crate::analysis::analysis_errors::AnalysisError;

#[derive(Debug, Clone)]
pub struct RegionParams {
    pub name: String,
    pub min_level: i64,
    pub max_level: i64,
    pub n_layers: usize,
}


impl RegionParams {
    // Determines the relation between the size of the surface cells and the final layer.
    // A value of k closer to 1 means a smoother transition but more cells.
    const K_SURFACE: f64 = 2.0;
        
    // A level higher than this would produce a mesh that is too big.
    const MAX_ALLOWED_LEVEL: i64 = 8;
        
    const PERCENTAGE_OF_EDGES_LEFT_OUT_AT_MAX_LEVEL: usize = 10;
    const PERCENTAGE_OF_EDGES_COVERED_AT_MIN_LEVEL: usize = 90;
    
    const MAX_SEPARATION_TO_MAX_LEVEL: i64 = 3;
    const MIN_SEPARATION_TO_MAX_LEVEL: i64 = 1;
    
    pub fn new(final_layer_thickness: f64, base_cell_size: f64, n_layers: usize, geometry_report: &GeometryReport) -> Result<Vec<RegionParams>, AnalysisError> {        
        let mut region_params = Vec::new();
        
        let wanted_cell_size = Self::K_SURFACE * final_layer_thickness;
        
        for region_name in geometry_report.get_region_names() {
            let Some(small_edge_result) = geometry_report.get_quantile_edge_in_region(&region_name, Self::PERCENTAGE_OF_EDGES_LEFT_OUT_AT_MAX_LEVEL)
            else { return Err(AnalysisError::NoFiniteDataError.into()); };
            
            let small_edge = small_edge_result?;
            
            // Se quiere que el mayor nivel de refinamiento logre adaptarse a las aristas del stl y a su vez tenga una transicion suave con las celdas base
            // Si el tamaño de las celdas base es menor al de las aristas mas cortas del stl, no tiene sentido refinar más porque no va a dar ninguna ventaja geométrica a la hora de mallar
            if small_edge > wanted_cell_size {
                println!("The triangles are bigger than the desired cell size, a further level of refinement would present no advantages.");
            }
            let target_cell_size = wanted_cell_size.max(small_edge);
            
            let max_level = Self::get_max_level(base_cell_size, target_cell_size, &region_name);
            
            let Some(long_edge_result) = geometry_report.get_quantile_edge_in_region(&region_name, Self::PERCENTAGE_OF_EDGES_COVERED_AT_MIN_LEVEL)
            else { return Err(AnalysisError::NoFiniteDataError.into()); };
            
            let long_edge = long_edge_result?;
            
            let mut min_level = Self::level_for_size(base_cell_size, long_edge);
            min_level = min_level.clamp(max_level - Self::MAX_SEPARATION_TO_MAX_LEVEL, max_level - Self::MIN_SEPARATION_TO_MAX_LEVEL);
            min_level = min_level.max(0);
            
            region_params.push(RegionParams {
                name: region_name.clone(),
                min_level: min_level,
                max_level: max_level,
                n_layers: n_layers,
            });
        }   
            
        return Ok(region_params);
    }
    
    fn get_max_level(base_cell_size: f64, target_cell_size: f64, region_name: &str) -> i64 {
        let wanted_max_level = Self::level_for_size(base_cell_size, target_cell_size);
        if wanted_max_level > Self::MAX_ALLOWED_LEVEL {
            println!("The layers are too thin for the geometry at region '{}', the required level would be {}.", region_name, wanted_max_level);
            println!("Applying maximum allowed level at region ({}).", Self::MAX_ALLOWED_LEVEL);
        }
        
        return wanted_max_level.min(Self::MAX_ALLOWED_LEVEL);
    }
    
    fn level_for_size(base_cell_size: f64, target_size: f64) -> i64 {
        return (base_cell_size / target_size).log2().ceil().max(0.0) as i64;
    }
}