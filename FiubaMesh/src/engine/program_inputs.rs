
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
        refined_cell_size.ensure_positive_finite("Refined cell size");
        base_cell_size.ensure_positive_finite("Base cell size");
        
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
                
                if point[axis_index] < domain_min[axis_index] {
                    domain_min[axis_index] = point[axis_index];
                } else if point[axis_index] > domain_max[axis_index] {
                    domain_max[axis_index] = point[axis_index];
                }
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

