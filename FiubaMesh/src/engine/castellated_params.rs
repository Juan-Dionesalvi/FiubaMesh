

#[derive(Debug, Clone)]
pub struct CastellatedParams {
    pub inside_point: [f64; 3],
    pub max_local_cells: i64,
    pub max_global_cells: i64,
    pub resolve_feature_angle: i64,   
}


impl CastellatedParams {
    pub fn new(domain_min: [f64; 3], base_cell_size: f64, bbox_min: [f64; 3], max_global_cells: i64, delta_f: usize) -> Option<CastellatedParams> {
        const DEFAULT_RESOLVE_ANGLE: usize = 30;
        
        let inside_point;
        match Self::get_inside_point(domain_min, base_cell_size, bbox_min) {
            Some(returned_point) => inside_point = returned_point,
            None => {
                println!("The domain margin is too small to place a point outside the geometry");
                return None;
            }
        }
        
        let resolve_feature_angle = delta_f.min(DEFAULT_RESOLVE_ANGLE) as i64;
        
        return Some(CastellatedParams {
            inside_point: inside_point,
            max_local_cells: max_global_cells,
            max_global_cells: max_global_cells,
            resolve_feature_angle: resolve_feature_angle,
        });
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
        else { return None };
    }
}