
use crate::engine::validators::ValidateFloat;
use crate::engine::engine_errors::EngineError;

#[derive(Debug, Clone)]
pub struct ProgramInputs {
    max_global_cells: usize,
    n_cpus: usize,
    use_fewer_cells: bool,
    // domain: Domain
}


impl ProgramInputs {
    
    pub fn new(max_global_cells: usize, n_cpus: usize, use_fewer_cells: bool) -> Result<ProgramInputs, EngineError> {
        if max_global_cells < 1 {
            return Err(EngineError::InvalidAmountOfCells.into());
        } else if n_cpus < 1 {
            return Err(EngineError::InvalidAmountOfCpus.into());
        }
        
        Ok(ProgramInputs {
            max_global_cells,
            n_cpus,
            use_fewer_cells,
        })
    }
    
}

