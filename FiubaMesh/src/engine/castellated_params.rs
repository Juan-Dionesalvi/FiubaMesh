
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


#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-8;
    const VALID_DOMAIN_MIN: [f64; 3] = [0.0, 0.0, 0.0];
    const VALID_BBOX_MIN: [f64; 3] = [5.0, 5.0, 5.0];
    const VALID_BASE_CELL_SIZE: f64 = 1.0;
    const VALID_N_CELLS_BETWEEN_LEVELS: usize = 3;
    const VALID_MAX_GLOBAL_CELLS: usize = 1_000_000;
    const VALID_N_CPUS: usize = 4;
    const VALID_FEATURE_ANGLE: usize = 45;
    const VALID_FEATURES_LEVEL: usize = 4;
    const VALID_MIN_REFINEMENT_LEVEL: usize = 3;

    fn create_valid_program_inputs() -> ProgramInputs {
        match ProgramInputs::new(Some(VALID_MAX_GLOBAL_CELLS), VALID_N_CPUS, false, None, None, None, None) {
            Ok(result) => result,
            Err(error) => panic!("Could not create the program inputs needed for the test: {error}"),
        }
    }

    #[test]
    fn castellated_params_gets_successfully_created() {
        let program_inputs = create_valid_program_inputs();

        let castellated_params = match CastellatedParams::new(
            VALID_DOMAIN_MIN,
            VALID_BBOX_MIN,
            VALID_BASE_CELL_SIZE,
            VALID_N_CELLS_BETWEEN_LEVELS,
            &program_inputs,
            VALID_FEATURE_ANGLE,
            VALID_FEATURES_LEVEL,
            VALID_MIN_REFINEMENT_LEVEL) {
            Ok(result) => result,
            Err(error) => panic!("Could not create the castellated params needed for the test: {error}"),
        };
    
        
        let expected_coordinate = 0.0 + (1.0 + 1.0 / 3.0) * 1.0;
        for coordinate in castellated_params.get_inside_point() {
            assert!((coordinate - expected_coordinate).abs() < EPSILON);
        }

        assert_eq!(castellated_params.get_max_local_cells(), program_inputs.get_max_local_cells());
        assert_eq!(castellated_params.get_max_global_cells(), VALID_MAX_GLOBAL_CELLS);
        assert_eq!(castellated_params.get_resolve_feature_angle(), VALID_FEATURE_ANGLE);
        assert_eq!(castellated_params.get_features_level(), VALID_FEATURES_LEVEL);
        assert_eq!(castellated_params.get_refinement_surfaces_max_level(), VALID_FEATURES_LEVEL);
        assert_eq!(castellated_params.get_refinement_surfaces_min_level(), VALID_MIN_REFINEMENT_LEVEL);
        assert_eq!(castellated_params.get_n_cells_between_levels(), VALID_N_CELLS_BETWEEN_LEVELS);
    }

    #[test]
    fn at_least_one_coordinate_of_inside_point_is_less_than_bbox_min() {
        let program_inputs = create_valid_program_inputs();
        let domain_min = [0.0, 0.0, 0.0];
        let base_cell_size = 3.0; // inside_point = [4.0, 4.0, 4.0]
        let bbox_min = [3.0, 5.0, 3.0]; 

        let result = CastellatedParams::new(
            domain_min,
            bbox_min,
            base_cell_size,
            VALID_N_CELLS_BETWEEN_LEVELS,
            &program_inputs,
            VALID_FEATURE_ANGLE,
            VALID_FEATURES_LEVEL,
            VALID_MIN_REFINEMENT_LEVEL,
        );

        assert!(result.is_ok());
    }

    #[test]
    fn can_not_create_with_a_small_domain_margin() {
        let program_inputs = create_valid_program_inputs();
        let domain_min = [0.0, 0.0, 0.0];
        let base_cell_size = 3.0; // inside_point = [4.0, 4.0, 4.0]
        let bbox_min = [4.0, 4.0, 4.0];

        let result = CastellatedParams::new(
            domain_min,
            bbox_min,
            base_cell_size,
            VALID_N_CELLS_BETWEEN_LEVELS,
            &program_inputs,
            VALID_FEATURE_ANGLE,
            VALID_FEATURES_LEVEL,
            VALID_MIN_REFINEMENT_LEVEL,
        );

        assert!(matches!(result, Err(EngineError::SmallDomainMargin)));
    }

    #[test]
    fn can_not_create_with_invalid_base_cell_size() {
        let program_inputs = create_valid_program_inputs();

        for invalid_size in [0.0, -1.5, f64::INFINITY, f64::NAN] {
            let result = CastellatedParams::new(
                VALID_DOMAIN_MIN,
                VALID_BBOX_MIN,
                invalid_size,
                VALID_N_CELLS_BETWEEN_LEVELS,
                &program_inputs,
                VALID_FEATURE_ANGLE,
                VALID_FEATURES_LEVEL,
                VALID_MIN_REFINEMENT_LEVEL,
            );
            assert!(matches!(result, Err(EngineError::NonPositiveFiniteFloat(..))));
        }
    }

    #[test]
    fn can_not_create_with_invalid_domain_min_and_bbox_min() {
        let program_inputs = create_valid_program_inputs();

        let res_domain = CastellatedParams::new(
            [0.0, f64::NAN, 0.0],
            VALID_BBOX_MIN,
            VALID_BASE_CELL_SIZE,
            VALID_N_CELLS_BETWEEN_LEVELS,
            &program_inputs,
            VALID_FEATURE_ANGLE,
            VALID_FEATURES_LEVEL,
            VALID_MIN_REFINEMENT_LEVEL,
        );
        assert!(matches!(res_domain, Err(EngineError::NonFiniteFloat(..))));

        let res_bbox = CastellatedParams::new(
            VALID_DOMAIN_MIN,
            [0.0, 0.0, f64::INFINITY],
            VALID_BASE_CELL_SIZE,
            VALID_N_CELLS_BETWEEN_LEVELS,
            &program_inputs,
            VALID_FEATURE_ANGLE,
            VALID_FEATURES_LEVEL,
            VALID_MIN_REFINEMENT_LEVEL,
        );
        assert!(matches!(res_bbox, Err(EngineError::NonFiniteFloat(..))));
    }

    #[test]
    fn can_not_create_with_invalid_n_cells_between_levels() {
        let program_inputs = create_valid_program_inputs();

        let result = CastellatedParams::new(
            VALID_DOMAIN_MIN,
            VALID_BBOX_MIN,
            VALID_BASE_CELL_SIZE,
            0,
            &program_inputs,
            VALID_FEATURE_ANGLE,
            VALID_FEATURES_LEVEL,
            VALID_MIN_REFINEMENT_LEVEL,
        );

        assert!(matches!(result, Err(EngineError::InvalidNCellsBetweenLevels)));
    }

    #[test]
    fn can_not_create_with_invalid_resolve_feature_angle() {
        let program_inputs = create_valid_program_inputs();

        let valid_boundary = CastellatedParams::new(
            VALID_DOMAIN_MIN,
            VALID_BBOX_MIN,
            VALID_BASE_CELL_SIZE,
            VALID_N_CELLS_BETWEEN_LEVELS,
            &program_inputs,
            180,
            VALID_FEATURES_LEVEL,
            VALID_MIN_REFINEMENT_LEVEL,
        );
        assert!(valid_boundary.is_ok());

        let invalid_angle = CastellatedParams::new(
            VALID_DOMAIN_MIN,
            VALID_BBOX_MIN,
            VALID_BASE_CELL_SIZE,
            VALID_N_CELLS_BETWEEN_LEVELS,
            &program_inputs,
            181,
            VALID_FEATURES_LEVEL,
            VALID_MIN_REFINEMENT_LEVEL,
        );
        assert!(matches!(invalid_angle, Err(EngineError::InvalidFeatureAngle)));
    }

    #[test]
    fn can_not_create_with_invalid_refinement_levels() {
        let program_inputs = create_valid_program_inputs();

        let result = CastellatedParams::new(
            VALID_DOMAIN_MIN,
            VALID_BBOX_MIN,
            VALID_BASE_CELL_SIZE,
            VALID_N_CELLS_BETWEEN_LEVELS,
            &program_inputs,
            VALID_FEATURE_ANGLE,
            3,
            4,
        );

        assert!(matches!(result, Err(EngineError::InvalidRefinementLevels)));
    }
}