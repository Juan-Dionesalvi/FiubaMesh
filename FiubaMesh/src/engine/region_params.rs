use crate::analysis::geometry_report::GeometryReport;
use crate::engine::engine_errors::EngineError;
use crate::engine::validators::ValidateFloat;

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
        
    const PERCENTAGE_OF_EDGES_LEFT_OUT_AT_MAX_LEVEL: usize = 10;
    const PERCENTAGE_OF_EDGES_COVERED_AT_MIN_LEVEL: usize = 90;
    
    const MAX_SEPARATION_TO_MAX_LEVEL: usize = 3;
    const MIN_SEPARATION_TO_MAX_LEVEL: usize = 1;
    
    pub fn new(name: String, min_level: usize, max_level: usize, n_layers: usize) -> RegionParams {
        RegionParams { name, min_level, max_level, n_layers }
    }
    
    pub fn create_regions(final_layer_thickness: f64, base_cell_size: f64, n_layers: usize, geometry_report: &GeometryReport) -> Result<Vec<RegionParams>, EngineError> {        
        let final_layer_thickness = final_layer_thickness.ensure_positive_finite("Final layer thickness")?;
        let base_cell_size = base_cell_size.ensure_positive_finite("Base cell size")?;
        
        if n_layers < 1 {
            return Err(EngineError::InvalidAmountOfLayers.into());
        }
        
        let mut region_params = Vec::new();
        
        let wanted_cell_size = Self::K_SURFACE * final_layer_thickness;
        
        for region_name in geometry_report.get_region_names() {
            let Some(Ok(small_edge)) = geometry_report
                                            .get_quantile_edge_in_region(&region_name, Self::PERCENTAGE_OF_EDGES_LEFT_OUT_AT_MAX_LEVEL)
                                            .map(|result| result.inspect_err(|error| eprintln!("{error}")))
            else { 
                return Err(EngineError::CouldNotGetQuantile.into()); 
            };
            
            // Se quiere que el mayor nivel de refinamiento logre adaptarse a las aristas del stl y a su vez tenga una transicion suave con las celdas base
            // Si el tamaño de las celdas base es menor al de las aristas mas cortas del stl, no tiene sentido refinar más porque no va a dar ninguna ventaja geométrica a la hora de mallar
            if small_edge > wanted_cell_size {
                println!("The triangles are bigger than the desired cell size, a further level of refinement would yield no advantages.");
            }
            let target_cell_size = wanted_cell_size.max(small_edge);
            
            let max_level = Self::get_max_level(base_cell_size, target_cell_size, &region_name);
            
            let Some(Ok(long_edge)) = geometry_report
                                    .get_quantile_edge_in_region(&region_name, Self::PERCENTAGE_OF_EDGES_COVERED_AT_MIN_LEVEL)
                                    .map(|result| result.inspect_err(|error| eprintln!("{error}")))
            else { 
                return Err(EngineError::CouldNotGetQuantile.into()); 
            };
            
            let mut min_level = Self::level_for_size(base_cell_size, long_edge);
            min_level = min_level.clamp(max_level - Self::MAX_SEPARATION_TO_MAX_LEVEL, max_level - Self::MIN_SEPARATION_TO_MAX_LEVEL);
            min_level = min_level.max(0);
            
            region_params.push(Self::new(region_name.clone(), min_level, max_level, n_layers));
        }   
            
        Ok(region_params)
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