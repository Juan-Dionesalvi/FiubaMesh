use std::error::Error;
use std::fmt;

use crate::analysis::analysis_errors::AnalysisError::{DifferentSizeParametersError, InvalidBinError};
 
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisError {
    /// No se puede hacer un análisis estadístico sin datos.
    NoFiniteDataError,
    /// El cuantil `q` debe ser un número entre 0 y 100 (inclusive).
    InvalidQuantileError { q: usize },
    /// No se puede crear un histograma con claves con diferente tamaño de los valores
    DifferentSizeParametersError,
    /// No se puede crear un histograma con bin = 0
    InvalidBinError,
}
 
impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnalysisError::NoFiniteDataError => {
                write!(f, "No se puede hacer una distribución sin datos válidos")
            }
            AnalysisError::InvalidQuantileError { q } => {
                write!(f, "Cuantil inválido: {} (q debe ser un número entre 0 y 100)", q)
            }
            DifferentSizeParametersError => {
                write!(f, "No se puede crear un histograma con diferente cantidad de claves y frecuencias")
            }
            InvalidBinError => {
                write!(f, "No se puede crear un histograma con bin igual a 0")
            }
        }
    }
}
 
impl Error for AnalysisError {}