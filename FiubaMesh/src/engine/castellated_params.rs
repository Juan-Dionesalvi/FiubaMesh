
use crate::engine::validators::ValidateFloat;
use crate::engine::engine_errors::EngineError;

#[derive(Debug, Clone)]
pub struct CastellatedParams {
    inside_point: [f64; 3],
    max_local_cells: usize,
    max_global_cells: usize,
    resolve_feature_angle: usize,   
}


impl CastellatedParams {
    pub fn new(domain_min: [f64; 3], base_cell_size: f64, bbox_min: [f64; 3], max_global_cells: usize, resolve_feature_angle: usize) -> Result<CastellatedParams, EngineError> {
        let base_cell_size = base_cell_size.ensure_positive_finite("Base cell size")?;
        
        let inside_point = match Self::get_inside_point(domain_min, base_cell_size, bbox_min) {
            Some(point) => point,
            None => {
                return Err(EngineError::SmallDomainMargin.into());
            }
        };
        
        Ok(CastellatedParams {
            inside_point,
            max_local_cells: max_global_cells,
            max_global_cells,
            resolve_feature_angle,
        })
    }
    
    // Se necesita obtener un punto dentro de la malla, que no coincida con la cara de una celda
    // Se toma el punto de la esquina "inferior" del dominio y se le suma 3/4 del tamaño de la celda base
    // En ese punto es imposible que al refinar quede en la cara de una celda.
    fn get_inside_point(domain_min: [f64; 3], base_cell_size: f64, bbox_min: [f64; 3]) -> Option<[f64; 3]> {
        let mut inside_point = [0.0; 3];
        let mut valid_point = false;
        
        for i in 0..3 {
            inside_point[i] = domain_min[i] + (1.0 + 1.0 / 3.0) * base_cell_size;
            if inside_point[i] < bbox_min[i] {
                valid_point = true;
            }
        }
        
        if valid_point { return Some(inside_point) }
        
        None
    }
    
    fn is_a_positive_float(float: f64) -> bool {
        float.is_finite() && float >= 0.0
    }
    
    pub fn get_values(&self) -> ([f64; 3], usize, usize, usize) {
        (self.inside_point, self.max_local_cells, self.max_global_cells, self.resolve_feature_angle)
    }
}