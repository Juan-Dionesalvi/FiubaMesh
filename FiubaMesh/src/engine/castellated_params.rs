
use crate::engine::program_inputs::ProgramInputs;
use crate::engine::validators::ValidateFinite;
use crate::engine::validators::ValidateFloat;
use crate::engine::engine_errors::EngineError;

#[derive(Debug, Clone)]
pub struct CastellatedParams {
    inside_point: [f64; 3],
    max_local_cells: usize,
    max_global_cells: usize,
    resolve_feature_angle: usize,  
    features_level: usize, 
    refinement_surfaces_min_level: usize,
    refinement_surfaces_max_level: usize,
    n_cells_between_levels: usize,
}


impl CastellatedParams {
    const MAX_RESOLVE_FEATURE_ANGLE: usize = 180;
    
    // Returns a struct with the castellated mesh controls
    // Both the domain and bounding box coordinates have to be finite
    // The base cell size and max amount of cells have to be positive 
    // The resolve feature angle can not go past 180 degrees
    // The level of the features must be in the range specified by the constants at MesherParams
    pub fn new(domain_min: [f64; 3], bbox_min: [f64; 3], base_cell_size: f64, n_cells_between_levels: usize, program_inputs: &ProgramInputs, resolve_feature_angle: usize, features_level: usize, min_level: usize) -> Result<CastellatedParams, EngineError> {
        Self::check_valid_arguments(domain_min, bbox_min, base_cell_size, n_cells_between_levels, resolve_feature_angle, features_level, min_level)?;
        
        let inside_point = match Self::get_inside_point_priv(domain_min, base_cell_size, bbox_min) {
            Some(point) => point,
            None => {
                return Err(EngineError::SmallDomainMargin.into());
            }
        };
        
        Ok(CastellatedParams {
            inside_point,
            max_local_cells: program_inputs.get_max_local_cells(),
            max_global_cells: program_inputs.get_max_global_cells(),
            resolve_feature_angle,
            features_level,
            refinement_surfaces_min_level: min_level,
            refinement_surfaces_max_level: features_level,
            n_cells_between_levels,
        })
    }
    
    // Ensures the arguments for the struct are valid
    fn check_valid_arguments(domain_min: [f64; 3], bbox_min: [f64; 3], base_cell_size: f64, n_cells_between_levels: usize, resolve_feature_angle: usize, features_level: usize, min_level: usize) -> Result<f64, EngineError> {
        base_cell_size.ensure_positive_finite("Base cell size")?;
        
        if min_level > features_level {
            return Err(EngineError::InvalidRefinementLevels.into());
        }
        
        if n_cells_between_levels < 1 {
            return Err(EngineError::InvalidNCellsBetweenLevels.into());
        }
        
        for axis in domain_min {
            axis.ensure_finite("Domain walls")?;
        }
        
        for axis in bbox_min {
            axis.ensure_finite("Bounding box walls")?;
        }
        
        if resolve_feature_angle > Self::MAX_RESOLVE_FEATURE_ANGLE {
            return Err(EngineError::InvalidFeatureAngle.into());
        }
        
        Ok(base_cell_size)
    }
    
    // Calculates a point inside the mesh that does not end up in a cell face at any refinement level nor fits inside the bounding box
    // This is the minimum point at the domain plus the base cell size multiplied by 4/3
    fn get_inside_point_priv(domain_min: [f64; 3], base_cell_size: f64, bbox_min: [f64; 3]) -> Option<[f64; 3]> {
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
    
    
    pub fn get_inside_point(&self) -> [f64; 3] {
        self.inside_point
    }
    
    pub fn get_max_local_cells(&self) -> usize {
        self.max_local_cells
    }
    
    pub fn get_max_global_cells(&self) -> usize {
        self.max_global_cells
    }
    
    pub fn get_resolve_feature_angle(&self) -> usize {
        self.resolve_feature_angle
    }
    
    pub fn get_features_level(&self) -> usize {
        self.features_level
    }
    
    pub fn get_refinement_surfaces_max_level(&self) -> usize {
        self.refinement_surfaces_max_level
    }
    
    pub fn get_refinement_surfaces_min_level(&self) -> usize {
        self.refinement_surfaces_min_level
    }
    
    pub fn get_n_cells_between_levels(&self) -> usize {
        self.n_cells_between_levels
    }
}

/*
#[cfg(test)]
mod tests {
    use super::*;
    
    const EPSILON: f64 = 1e-8;
    const VALID_DOMAIN_MIN: [f64; 3] = [0.0, 0.0, 0.0];
    const VALID_BBOX_MIN: [f64; 3] = [5.0, 5.0, 5.0];
    const VALID_MAX_GLOBAL_CELLS: usize = 1_000_000;
    const VALID_FEATURE_ANGLE: usize = 45;
    const VALID_FEATURES_LEVEL: usize = 4;
    const VALID_MIN_REFINEMENT_LEVEL: usize = 3;
    
    // This way, the inside point will be [4/3, 4/3, 4/3]
    const VALID_BASE_CELL_SIZE: f64 = 1.0;
    
    #[test]
    fn castellated_params_gets_successfully_created() {
        let result = CastellatedParams::new(VALID_DOMAIN_MIN, VALID_BASE_CELL_SIZE, VALID_BBOX_MIN, VALID_MAX_GLOBAL_CELLS, VALID_FEATURE_ANGLE, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL);

        assert!(result.is_ok());

        let castellated_params = result.unwrap();
        
        let inside_point = castellated_params.get_inside_point();
        let max_local_cells = castellated_params.get_max_local_cells();
        let max_global_cells = castellated_params.get_max_global_cells();
        let feature_angle = castellated_params.get_resolve_feature_angle();
        let features_level = castellated_params.get_features_level();
        let refinement_surfaces_max_level = castellated_params.get_refinement_surfaces_max_level();
        let refinement_surfaces_min_level = castellated_params.get_refinement_surfaces_min_level();

        let expected_coordinate = 0.0 + (1.0 + 1.0 / 3.0) * 1.0;
        for coordinate in inside_point {
            assert!((coordinate - expected_coordinate).abs() < EPSILON);
        }

        assert_eq!(max_local_cells, VALID_MAX_GLOBAL_CELLS);
        assert_eq!(max_global_cells, VALID_MAX_GLOBAL_CELLS);
        assert_eq!(feature_angle, VALID_FEATURE_ANGLE);
        assert_eq!(features_level, VALID_FEATURES_LEVEL);
        assert_eq!(refinement_surfaces_max_level, VALID_FEATURES_LEVEL);
        assert_eq!(refinement_surfaces_min_level, VALID_MIN_REFINEMENT_LEVEL);
    }
    
    #[test]
    fn at_least_one_coordinate_of_inside_point_is_greater_than_bbox_min() {
        let domain_min = [0.0, 0.0, 0.0];
        let base_cell_size = 3.0; // Inside point will be [4.0, 4.0, 4.0]
        let bbox_min = [3.0, 5.0, 3.0]; // Coordinate 'y' will meet the condition

        let result = CastellatedParams::new(domain_min, base_cell_size, bbox_min, VALID_MAX_GLOBAL_CELLS, VALID_FEATURE_ANGLE, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL);

        assert!(result.is_ok());
    }
    
    #[test]
    fn small_domain_margin_error() {
        let domain_min = [0.0, 0.0, 0.0];
        let base_cell_size = 3.0; // Inside point will be [4.0, 4.0, 4.0]
        let bbox_min = [4.0, 4.0, 4.0]; // All invalid coordinates

        let result = CastellatedParams::new(domain_min, base_cell_size, bbox_min, VALID_MAX_GLOBAL_CELLS, VALID_FEATURE_ANGLE, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL);

        assert!(matches!(result, Err(EngineError::SmallDomainMargin)));
    }
    
    #[test]
    fn can_not_create_with_invalid_base_cell_size() {
        assert!(CastellatedParams::new(VALID_DOMAIN_MIN, 0.0, VALID_BBOX_MIN, VALID_MAX_GLOBAL_CELLS, VALID_FEATURE_ANGLE, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL).is_err());

        assert!(CastellatedParams::new(VALID_DOMAIN_MIN, -1.5, VALID_BBOX_MIN, VALID_MAX_GLOBAL_CELLS, VALID_FEATURE_ANGLE, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL).is_err());

        assert!(CastellatedParams::new(VALID_DOMAIN_MIN, f64::INFINITY, VALID_BBOX_MIN, VALID_MAX_GLOBAL_CELLS, VALID_FEATURE_ANGLE, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL).is_err());

        assert!(CastellatedParams::new( VALID_DOMAIN_MIN, f64::NAN, VALID_BBOX_MIN, VALID_MAX_GLOBAL_CELLS, VALID_FEATURE_ANGLE, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL).is_err());
    }

    #[test]
    fn can_not_create_with_invalid_domain_min_and_bbox_min() {
        assert!(CastellatedParams::new([0.0, f64::NAN, 0.0], VALID_BASE_CELL_SIZE, VALID_BBOX_MIN, VALID_MAX_GLOBAL_CELLS, VALID_FEATURE_ANGLE, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL).is_err());

        assert!(CastellatedParams::new(VALID_DOMAIN_MIN, VALID_BASE_CELL_SIZE, [0.0, 0.0, f64::INFINITY], VALID_MAX_GLOBAL_CELLS, VALID_FEATURE_ANGLE, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL).is_err());
    } 

    #[test]
    fn can_not_create_with_invalid_amount_of_max_global_cells() {
        let result = CastellatedParams::new(VALID_DOMAIN_MIN, VALID_BASE_CELL_SIZE, VALID_BBOX_MIN, 0, VALID_FEATURE_ANGLE, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL);

        assert!(matches!(result, Err(EngineError::InvalidAmountOfCells)));
    }
    
    #[test]
    fn can_not_create_with_invalid_resolve_feature_angle() {
        let valid_boundary = CastellatedParams::new(VALID_DOMAIN_MIN, VALID_BASE_CELL_SIZE, VALID_BBOX_MIN, VALID_MAX_GLOBAL_CELLS, 180, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL);
        assert!(valid_boundary.is_ok());

        let invalid_angle = CastellatedParams::new(VALID_DOMAIN_MIN, VALID_BASE_CELL_SIZE, VALID_BBOX_MIN, VALID_MAX_GLOBAL_CELLS, 181, VALID_FEATURES_LEVEL, VALID_MIN_REFINEMENT_LEVEL);
        
        assert!(matches!(invalid_angle, Err(EngineError::InvalidFeatureAngle)));
    }
    
    #[test]
    fn can_not_create_with_invalid_refinement_levels() {
        let result = CastellatedParams::new(VALID_DOMAIN_MIN, VALID_BASE_CELL_SIZE, VALID_BBOX_MIN, 0, VALID_FEATURE_ANGLE, 3, 4);

        assert!(matches!(result, Err(EngineError::InvalidRefinementLevels)));        
    }
}
*/