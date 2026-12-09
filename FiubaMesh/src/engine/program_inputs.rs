use crate::engine::engine_errors::EngineError;
use crate::engine::validators::ValidateFloat;

#[derive(Debug, Clone)]
pub struct ProgramInputs {
    max_global_cells: usize,
    n_cpus: usize,
    high_quality_mesh: bool,
    min_cells_at_bbox_axis: Option<usize>,
    base_cell_size: Option<f64>,
    refined_cell_size: Option<f64>,
    domain_min: Option<[f64; 3]>,
    domain_max: Option<[f64; 3]>,
}

impl ProgramInputs {
    const UNBALANCE_MARGIN: f64 = 1.1;
    const DEFAULT_MAX_GLOBAL_CELLS: usize = 5_000_000;

    // Stores the program inputs and ensures they are valid
    // If any optional parameter is not specified, a default value is assigned to it
    // All integers must be greater than 0
    // The refined cell size and base cell size must be positive finite floats
    // The domain minimum and maximum points must have finite coordinates
    pub fn new(
        max_global_cells_given: Option<usize>,
        n_cpus: usize,
        high_quality_mesh: bool,
        min_cells_at_bbox_axis: Option<usize>,
        base_cell_size: Option<f64>,
        refined_cell_size: Option<f64>,
        domain: Option<[[f64; 3]; 2]>,
    ) -> Result<ProgramInputs, EngineError> {
        refined_cell_size.ensure_positive_finite("El tamaño de celda de superficie")?;
        base_cell_size.ensure_positive_finite("El tamaño de celda base")?;

        let max_global_cells = match max_global_cells_given {
            Some(global_cells) => global_cells,
            None => Self::DEFAULT_MAX_GLOBAL_CELLS,
        };

        if max_global_cells < 1 {
            return Err(EngineError::ValueSmallerThan(
                "límite de celdas".into(),
                "0".into(),
            ));
        } else if n_cpus < 1 {
            return Err(EngineError::ValueSmallerThan(
                "total de cpus".into(),
                "0".into(),
            ));
        } else if min_cells_at_bbox_axis.is_some_and(|cells| cells < 1) {
            return Err(EngineError::ValueSmallerThan(
                "mínimo total de celdas base en cualquier eje de la bounding box".into(),
                "0".into(),
            ));
        }

        let domain = Self::get_domain_values(domain)?;

        let (domain_min, domain_max) = match domain {
            Some(domain) => (Some(domain[0]), Some(domain[1])),
            None => (None, None),
        };

        Ok(ProgramInputs {
            max_global_cells,
            n_cpus,
            high_quality_mesh,
            min_cells_at_bbox_axis,
            base_cell_size,
            refined_cell_size,
            domain_min,
            domain_max,
        })
    }

    // Checks if the domain points are finite and then returns them with the format necessary to initialize the struct
    fn get_domain_values(
        domain: Option<[[f64; 3]; 2]>,
    ) -> Result<Option<[[f64; 3]; 2]>, EngineError> {
        let domain_points = match domain {
            Some(points) => points,
            None => return Ok(None),
        };

        for point in domain_points {
            for coordinate in point {
                if !coordinate.is_finite() {
                    return Err(EngineError::NonFiniteFloat("Los puntos del dominio".into()));
                }
            }
        }

        Ok(domain)
    }

    pub fn is_a_high_quality_mesh(&self) -> bool {
        self.high_quality_mesh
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

    #[test]
    fn program_inputs_uses_default_values_when_options_are_none() {
        let inputs = ProgramInputs::new(None, VALID_N_CPUS, true, None, None, None, None)
            .expect("Could not create the program inputs needed for the test");

        assert_eq!(
            inputs.get_max_global_cells(),
            ProgramInputs::DEFAULT_MAX_GLOBAL_CELLS
        );
        assert!(inputs.get_max_local_cells() <= inputs.get_max_global_cells());
        assert!(inputs.is_a_high_quality_mesh());
        assert_eq!(inputs.get_min_cells_at_bbox_axis(), None);
        assert_eq!(inputs.get_base_cell_size(), None);
        assert_eq!(inputs.get_refined_cell_size(), None);
        assert_eq!(inputs.get_domain_min(), None);
        assert_eq!(inputs.get_domain_max(), None);
    }

    #[test]
    fn program_inputs_stores_explicit_values_and_domain_bounds() {
        let domain = [[-5.0, -2.0, -1.0], [10.0, 8.0, 6.0]];

        let inputs = ProgramInputs::new(
            Some(2_000_000),
            2,
            false,
            Some(15),
            Some(1.0),
            Some(0.125),
            Some(domain),
        )
        .expect("Could not create the program inputs needed for the test");

        assert_eq!(inputs.get_max_global_cells(), 2_000_000);
        assert!(inputs.get_max_local_cells() <= inputs.get_max_global_cells());
        assert!(!inputs.is_a_high_quality_mesh());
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
        assert!(matches!(result, Err(EngineError::ValueSmallerThan(..))));
    }

    #[test]
    fn can_not_create_with_zero_cpus() {
        let result = ProgramInputs::new(None, 0, false, None, None, None, None);
        assert!(matches!(result, Err(EngineError::ValueSmallerThan(..))));
    }

    #[test]
    fn can_not_create_with_zero_min_cells_at_bbox_axis() {
        let result = ProgramInputs::new(None, VALID_N_CPUS, false, Some(0), None, None, None);
        assert!(matches!(result, Err(EngineError::ValueSmallerThan(..))));
    }

    #[test]
    fn can_not_create_with_invalid_cell_sizes() {
        for invalid in [0.0, -1.0, f64::INFINITY, f64::NAN] {
            let res_base =
                ProgramInputs::new(None, VALID_N_CPUS, false, None, Some(invalid), None, None);
            assert!(matches!(
                res_base,
                Err(EngineError::NonPositiveFiniteFloat(..))
            ));

            let res_refined =
                ProgramInputs::new(None, VALID_N_CPUS, false, None, None, Some(invalid), None);
            assert!(matches!(
                res_refined,
                Err(EngineError::NonPositiveFiniteFloat(..))
            ));
        }
    }

    #[test]
    fn can_not_create_with_non_finite_domain_points() {
        let mut domain_nan = [[0.0, 0.0, 0.0], [10.0, 10.0, 10.0]];
        domain_nan[0][1] = f64::NAN;

        let res_nan = ProgramInputs::new(
            None,
            VALID_N_CPUS,
            false,
            None,
            None,
            None,
            Some(domain_nan),
        );
        assert!(matches!(res_nan, Err(EngineError::NonFiniteFloat(..))));

        let mut domain_inf = [[0.0, 0.0, 0.0], [10.0, 10.0, 10.0]];
        domain_inf[1][2] = f64::INFINITY;

        let res_inf = ProgramInputs::new(
            None,
            VALID_N_CPUS,
            false,
            None,
            None,
            None,
            Some(domain_inf),
        );
        assert!(matches!(res_inf, Err(EngineError::NonFiniteFloat(..))));
    }
}
