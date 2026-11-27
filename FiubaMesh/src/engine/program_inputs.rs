
use crate::engine::validators::ValidateFloat;
use crate::engine::engine_errors::EngineError;

#[derive(Debug, Clone)]
pub struct ProgramInputs {
    max_global_cells: usize,
    n_cpus: usize,
    use_fewer_cells: bool,
    min_cells_at_bbox_axis: Option<usize>,
    base_cell_size: Option<f64>,
    refined_cell_size: Option<f64>,
    domain_min: Option<[f64; 3]>,
    domain_max: Option<[f64; 3]>,
}


impl ProgramInputs {
    const UNBALANCE_MARGIN: f64 = 1.1;
    const DEFAULT_MAX_GLOBAL_CELLS: usize = 4_000_000;
    
    pub fn new(max_global_cells_given: Option<usize>, n_cpus: usize, use_fewer_cells: bool, min_cells_at_bbox_axis: Option<usize>, base_cell_size: Option<f64>, refined_cell_size: Option<f64>, domain: Option<[[f64; 3]; 8]>) -> Result<ProgramInputs, EngineError> {    
        refined_cell_size.ensure_positive_finite("Refined cell size")?;
        base_cell_size.ensure_positive_finite("Base cell size")?;
        
        let max_global_cells = match max_global_cells_given {
            Some(global_cells) => global_cells,
            None => Self::DEFAULT_MAX_GLOBAL_CELLS,
        };
        
        if max_global_cells < 1 {
            return Err(EngineError::InvalidAmountOfCells.into());
        } else if n_cpus < 1 {
            return Err(EngineError::InvalidAmountOfCpus.into());
        } else if min_cells_at_bbox_axis.is_some_and(|cells| cells < 1) {
            return Err(EngineError::InvalidCellsAtBboxAxis.into());
        }
        
        let (domain_min, domain_max) = Self::get_domain_values(domain)?;
        
        Ok(ProgramInputs {
            max_global_cells,
            n_cpus,
            use_fewer_cells,
            min_cells_at_bbox_axis,
            base_cell_size,
            refined_cell_size,
            domain_min,
            domain_max,
        })
    }
    
    fn get_domain_values(domain: Option<[[f64; 3]; 8]>) -> Result<(Option<[f64; 3]>, Option<[f64; 3]>), EngineError> {
        let domain_points = match domain {
            Some(points) => points,
            None => return Ok((None, None)),
        };
        
        let mut domain_min = [f64::INFINITY, f64::INFINITY, f64::INFINITY];
        let mut domain_max = [f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        
        for point in domain_points {
            for axis_index in 0..3 {
                if !point[axis_index].is_finite() {
                    return Err(EngineError::NonFiniteFloat("The domain points".into()));
                }
                
                domain_min[axis_index] = point[axis_index].min(domain_min[axis_index]);
                domain_max[axis_index] = point[axis_index].max(domain_max[axis_index]);
            }
        }
        
        Ok((Some(domain_min), Some(domain_max)))   
    }
    
    pub fn uses_fewer_cells(&self) -> bool {
        self.use_fewer_cells
    }
    
    pub fn get_max_global_cells(&self) -> usize {
        self.max_global_cells
    }
    
    pub fn get_max_local_cells(&self) -> usize {
        ((self.max_global_cells as f64 / self.n_cpus as f64) * Self::UNBALANCE_MARGIN) as usize
    }
    
    pub fn get_min_cells_at_bbox_axis(&self) -> Option<usize> {
        self.min_cells_at_bbox_axis
    }
    
    pub fn get_base_cell_size(&self) -> Option<f64> {
        self.base_cell_size
    }
    
    pub fn get_refined_cell_size(&self) -> Option<f64> {
        self.refined_cell_size
    }
    
    pub fn get_domain_min(&self) -> Option<[f64; 3]> {
        self.domain_min
    }
    
    pub fn get_domain_max(&self) -> Option<[f64; 3]> {
        self.domain_max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-8;
    const VALID_N_CPUS: usize = 4;

    fn create_valid_domain(min: [f64; 3], max: [f64; 3]) -> [[f64; 3]; 8] {
        [
            [min[0], min[1], min[2]],
            [max[0], min[1], min[2]],
            [max[0], max[1], min[2]],
            [min[0], max[1], min[2]],
            [min[0], min[1], max[2]],
            [max[0], min[1], max[2]],
            [max[0], max[1], max[2]],
            [min[0], max[1], max[2]],
        ]
    }

    #[test]
    fn program_inputs_uses_default_values_when_options_are_none() {
        let inputs = match ProgramInputs::new(None, VALID_N_CPUS, false, None, None, None, None) {
            Ok(inputs) => inputs,
            Err(error) => panic!("Could not create the program inputs needed for the test: {error}")
        };

        assert_eq!(inputs.get_max_global_cells(), ProgramInputs::DEFAULT_MAX_GLOBAL_CELLS);
        assert!(inputs.get_max_local_cells() <= inputs.get_max_global_cells());
        assert!(!inputs.uses_fewer_cells());
        assert_eq!(inputs.get_min_cells_at_bbox_axis(), None);
        assert_eq!(inputs.get_base_cell_size(), None);
        assert_eq!(inputs.get_refined_cell_size(), None);
        assert_eq!(inputs.get_domain_min(), None);
        assert_eq!(inputs.get_domain_max(), None);
    }

    #[test]
    fn program_inputs_stores_explicit_values_and_domain_bounds() {
        let domain = create_valid_domain([-5.0, -2.0, -1.0], [10.0, 8.0, 6.0]);

        let inputs = match ProgramInputs::new(Some(2_000_000), 2, true, Some(15), Some(1.0), Some(0.125), Some(domain)) {
            Ok(inputs) => inputs,
            Err(error) => panic!("Could not create the program inputs needed for the test: {error}")
        };
        
        assert_eq!(inputs.get_max_global_cells(), 2_000_000);
        assert!(inputs.get_max_local_cells() <= inputs.get_max_global_cells());
        assert!(inputs.uses_fewer_cells());
        assert_eq!(inputs.get_min_cells_at_bbox_axis(), Some(15));
        
        match inputs.get_base_cell_size() {
            Some(size) => assert!((size - 1.0).abs() < EPSILON),
            None => panic!("Base cell size is None when it should be Some(...)"),
        };
        
        match inputs.get_refined_cell_size() {
            Some(size) => assert!((size - 0.125).abs() < EPSILON),
            None => panic!("Refined cell size is None when it should be Some(...)"),
        };
        
        assert_eq!(inputs.get_domain_min(), Some([-5.0, -2.0, -1.0]));
        assert_eq!(inputs.get_domain_max(), Some([10.0, 8.0, 6.0]));
    }

    #[test]
    fn can_not_create_with_zero_max_global_cells() {
        let result = ProgramInputs::new(Some(0), VALID_N_CPUS, false, None, None, None, None);
        assert!(matches!(result, Err(EngineError::InvalidAmountOfCells)));
    }

    #[test]
    fn can_not_create_with_zero_cpus() {
        let result = ProgramInputs::new(None, 0, false, None, None, None, None);
        assert!(matches!(result, Err(EngineError::InvalidAmountOfCpus)));
    }

    #[test]
    fn can_not_create_with_zero_min_cells_at_bbox_axis() {
        let result = ProgramInputs::new(None, VALID_N_CPUS, false, Some(0), None, None, None);
        assert!(matches!(result, Err(EngineError::InvalidCellsAtBboxAxis)));
    }

    #[test]
    fn can_not_create_with_invalid_cell_sizes() {
        for invalid in [0.0, -1.0, f64::INFINITY, f64::NAN] {
            let res_base = ProgramInputs::new(None, VALID_N_CPUS, false, None, Some(invalid), None, None);
            assert!(matches!(res_base, Err(EngineError::NonPositiveFiniteFloat(..))));

            let res_refined = ProgramInputs::new(None, VALID_N_CPUS, false, None, None, Some(invalid), None);
            assert!(matches!(res_refined, Err(EngineError::NonPositiveFiniteFloat(..))));
        }
    }

    #[test]
    fn can_not_create_with_non_finite_domain_points() {
        let mut domain_nan = create_valid_domain([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        domain_nan[3][1] = f64::NAN;

        let res_nan = ProgramInputs::new(None, VALID_N_CPUS, false, None, None, None, Some(domain_nan));
        assert!(matches!(res_nan, Err(EngineError::NonFiniteFloat(..))));

        let mut domain_inf = create_valid_domain([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        domain_inf[5][2] = f64::INFINITY;

        let res_inf = ProgramInputs::new(None, VALID_N_CPUS, false, None, None, None, Some(domain_inf));
        assert!(matches!(res_inf, Err(EngineError::NonFiniteFloat(..))));
    }
}