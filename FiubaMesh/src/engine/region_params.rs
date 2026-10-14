use crate::engine::region_info::RegionInfo;
use crate::analysis::analysis_errors::AnalysisError;

#[derive(Debug, Clone)]
pub struct RegionParams {
    pub name: String,
    pub min_level: i64,
    pub max_level: i64,
    pub n_layers: i64,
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
    
    pub fn new(final_layer_thickness: f64, base_cell_size: f64, regions: Vec<RegionInfo>) -> Result<Vec<RegionParams>, AnalysisError> {        
        let mut region_params = Vec::new();
        
        let wanted_cell_size = Self::K_SURFACE * final_layer_thickness;
        
        for mut region in regions {
            let small_edge = region.edge_length.quantile(Self::PERCENTAGE_OF_EDGES_LEFT_OUT_AT_MAX_LEVEL)?;
            if small_edge > wanted_cell_size {
                println!("The triangles are bigger than the desired cell size, a higher level of refinement will be applied.");
            }
            let target_cell_size = wanted_cell_size.max(small_edge);
            
            let max_level = Self::get_max_level(base_cell_size, target_cell_size, &region);
            
            let long_edge = region.edge_length.quantile(Self::PERCENTAGE_OF_EDGES_COVERED_AT_MIN_LEVEL)?;
            let mut min_level = Self::level_for_size(base_cell_size, long_edge);
            min_level = min_level.clamp(max_level - Self::MAX_SEPARATION_TO_MAX_LEVEL, max_level - Self::MIN_SEPARATION_TO_MAX_LEVEL);
            min_level = min_level.max(0);
            
            region_params.push(RegionParams {
                name: region.name,
                min_level: min_level,
                max_level: max_level,
                n_layers: region.n_layers,
            });
        }   
            
        return Ok(region_params);
    }
    
    fn get_max_level(base_cell_size: f64, target_cell_size: f64, region: &RegionInfo) -> i64 {
        let wanted_max_level = Self::level_for_size(base_cell_size, target_cell_size);
        if wanted_max_level > Self::MAX_ALLOWED_LEVEL {
            println!("The layers are too thin for the geometry at region '{}', the required level would be {}.", region.name, wanted_max_level);
            println!("Applying maximum allowed level at region ({}).", Self::MAX_ALLOWED_LEVEL);
        }
        
        return wanted_max_level.min(Self::MAX_ALLOWED_LEVEL);
    }
    
    fn level_for_size(base_cell_size: f64, target_size: f64) -> i64 {
        return (base_cell_size / target_size).log2().ceil().max(0.0) as i64;
    }
}