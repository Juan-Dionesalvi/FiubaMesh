use std::error::Error;
use std::fmt;
 
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisError {
    /// No se puede hacer un análisis estadístico sin datos.
    EmptyDistribution,
    /// El cuantil `q` debe ser un número entre 0 y 100 (inclusive).
    InvalidQuantile { q: usize },
}
 
impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnalysisError::EmptyDistribution => {
                write!(f, "no se puede hacer un análisis estadístico sin datos")
            }
            AnalysisError::InvalidQuantile { q } => {
                write!(f, "cuantil inválido: {} (q debe ser un número entre 0 y 100)", q)
            }
        }
    }
}
 
impl Error for AnalysisError {}