
use crate::engine::validators::ValidateFinite;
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
    
    const MAX_RESOLVE_FEATURE_ANGLE: usize = 180;
    
    pub fn new(domain_min: [f64; 3], base_cell_size: f64, bbox_min: [f64; 3], max_global_cells: usize, resolve_feature_angle: usize) -> Result<CastellatedParams, EngineError> {
        Self::check_valid_arguments(domain_min, base_cell_size, bbox_min, max_global_cells, resolve_feature_angle)?;
        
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
    
    fn check_valid_arguments(domain_min: [f64; 3], base_cell_size: f64, bbox_min: [f64; 3], max_global_cells: usize, resolve_feature_angle: usize) -> Result<f64, EngineError> {
        base_cell_size.ensure_positive_finite("Base cell size")?;
                
        for axis in domain_min {
            axis.ensure_finite("Domain walls")?;
        }
        
        for axis in bbox_min {
            axis.ensure_finite("Bounding box walls")?;
        }
        
        if max_global_cells <= 0 {
            return Err(EngineError::InvalidAmountOfCells.into());
        }
        
        if resolve_feature_angle > Self::MAX_RESOLVE_FEATURE_ANGLE {
            return Err(EngineError::InvalidResolveFeatureAngle.into());
        }
        
        Ok(base_cell_size)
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


#[cfg(test)]
mod tests {
    use super::*;
    
    const EPSILON: f64 = 1e-8;
    const VALID_DOMAIN_MIN: [f64; 3] = [0.0, 0.0, 0.0];
    const VALID_BBOX_MIN: [f64; 3] = [5.0, 5.0, 5.0];
    const VALID_MAX_GLOBAL_CELLS: usize = 1_000_000;
    const VALID_FEATURE_ANGLE: usize = 45;
    
    // This way, the inside point will be [4/3, 4/3, 4/3]
    const VALID_BASE_CELL_SIZE: f64 = 1.0;
    
    #[test]
    fn castellated_params_gets_created_succesfully() {
        let result = CastellatedParams::new(
            VALID_DOMAIN_MIN,
            VALID_BASE_CELL_SIZE,
            VALID_BBOX_MIN,
            VALID_MAX_GLOBAL_CELLS,
            VALID_FEATURE_ANGLE,
        );

        assert!(result.is_ok());

        let castellated_params = result.unwrap();
        let (inside_point, max_local_cells, max_global_cells, feature_angle) = castellated_params.get_values();

        let expected_coordinate = 0.0 + (1.0 + 1.0 / 3.0) * 1.0;
        for coordinate in inside_point {
            assert!((coordinate - expected_coordinate).abs() < EPSILON);
        }

        assert_eq!(max_local_cells, VALID_MAX_GLOBAL_CELLS);
        assert_eq!(max_global_cells, VALID_MAX_GLOBAL_CELLS);
        assert_eq!(feature_angle, VALID_FEATURE_ANGLE);
    }
    
    #[test]
    fn at_least_one_coordinate_of_inside_point_is_greater_than_bbox_min() {
        let domain_min = [0.0, 0.0, 0.0];
        let base_cell_size = 3.0; // Inside point will be [4.0, 4.0, 4.0]
        let bbox_min = [3.0, 5.0, 3.0]; // Coordinate 'y' will meet the condition

        let result = CastellatedParams::new(
            domain_min,
            base_cell_size,
            bbox_min,
            VALID_MAX_GLOBAL_CELLS,
            VALID_FEATURE_ANGLE,
        );

        assert!(result.is_ok());
    }
    
    #[test]
    fn small_domain_margin_error() {
        let domain_min = [0.0, 0.0, 0.0];
        let base_cell_size = 3.0; // Inside point will be [4.0, 4.0, 4.0]
        let bbox_min = [4.0, 4.0, 4.0]; // All invalid coordinates

        let result = CastellatedParams::new(
            domain_min,
            base_cell_size,
            bbox_min,
            VALID_MAX_GLOBAL_CELLS,
            VALID_FEATURE_ANGLE,
        );

        assert!(matches!(result, Err(EngineError::SmallDomainMargin)));
    }
    
    #[test]
    fn can_not_create_with_invalid_base_cell_size() {
        assert!(CastellatedParams::new(
            VALID_DOMAIN_MIN,
            0.0,
            VALID_BBOX_MIN,
            VALID_MAX_GLOBAL_CELLS,
            VALID_FEATURE_ANGLE
        ).is_err());

        assert!(CastellatedParams::new(
            VALID_DOMAIN_MIN,
            -1.5,
            VALID_BBOX_MIN,
            VALID_MAX_GLOBAL_CELLS,
            VALID_FEATURE_ANGLE
        ).is_err());

        assert!(CastellatedParams::new(
            VALID_DOMAIN_MIN,
            f64::INFINITY,
            VALID_BBOX_MIN,
            VALID_MAX_GLOBAL_CELLS,
            VALID_FEATURE_ANGLE
        ).is_err());

        assert!(CastellatedParams::new(
            VALID_DOMAIN_MIN,
            f64::NAN,
            VALID_BBOX_MIN,
            VALID_MAX_GLOBAL_CELLS,
            VALID_FEATURE_ANGLE
        ).is_err());
    }

    #[test]
    fn can_not_create_with_invalid_domain_min_and_bbox_min() {
        assert!(CastellatedParams::new(
            [0.0, f64::NAN, 0.0],
            VALID_BASE_CELL_SIZE,
            VALID_BBOX_MIN,
            VALID_MAX_GLOBAL_CELLS,
            VALID_FEATURE_ANGLE
        ).is_err());

        assert!(CastellatedParams::new(
            VALID_DOMAIN_MIN,
            VALID_BASE_CELL_SIZE,
            [0.0, 0.0, f64::INFINITY],
            VALID_MAX_GLOBAL_CELLS,
            VALID_FEATURE_ANGLE
        ).is_err());
    } 

    #[test]
    fn can_not_create_with_invalid_amount_of_max_global_cells() {
        let result = CastellatedParams::new(
            VALID_DOMAIN_MIN,
            VALID_BASE_CELL_SIZE,
            VALID_BBOX_MIN,
            0,
            VALID_FEATURE_ANGLE,
        );

        assert!(matches!(result, Err(EngineError::InvalidAmountOfCells)));
    }
    
    #[test]
    fn can_not_create_with_invalid_resolve_feature_angle() {
        let valid_boundary = CastellatedParams::new(
            VALID_DOMAIN_MIN,
            VALID_BASE_CELL_SIZE,
            VALID_BBOX_MIN,
            VALID_MAX_GLOBAL_CELLS,
            180,
        );
        assert!(valid_boundary.is_ok());

        let invalid_angle = CastellatedParams::new(
            VALID_DOMAIN_MIN,
            VALID_BASE_CELL_SIZE,
            VALID_BBOX_MIN,
            VALID_MAX_GLOBAL_CELLS,
            181,
        );
        assert!(matches!(invalid_angle, Err(EngineError::InvalidResolveFeatureAngle)));
    }
}