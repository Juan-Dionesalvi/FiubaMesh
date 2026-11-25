
use crate::engine::engine_errors::EngineError;

#[derive(Debug, Clone)]
pub struct ProgramInputs {
    max_global_cells: usize,
    n_cpus: usize,
    use_fewer_cells: bool,
    min_cells_at_bbox_axis: Option<usize>,
}


impl ProgramInputs {

    const UNBALANCE_MARGIN: f64 = 1.1;
    
    pub fn new(max_global_cells: usize, n_cpus: usize, use_fewer_cells: bool, min_cells_at_bbox_axis: Option<usize>) -> Result<ProgramInputs, EngineError> {
        if max_global_cells < 1 {
            return Err(EngineError::InvalidAmountOfCells.into());
        } else if n_cpus < 1 {
            return Err(EngineError::InvalidAmountOfCpus.into());
        } else if min_cells_at_bbox_axis.is_some_and(|cells| cells < 1) {
            return Err(EngineError::InvalidCellsAtBboxAxis.into());
        }
        
        Ok(ProgramInputs {
            max_global_cells,
            n_cpus,
            use_fewer_cells,
            min_cells_at_bbox_axis,
        })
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
}

