use std::error::Error;
use std::fmt;

use crate::analysis::analysis_errors::AnalysisError::{CurvatureAnalysisError, DifferentSizeParametersError, DihedralDegreeAnalysisError, InvalidBinError, NoRegionFoundError, SystemFailureError};
 
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisError {
    /// It is impossible to create a GeometryReport without regions
    NoRegionsError,
    /// It is impossible to make a statistics analisis without data
    NoFiniteDataError,
    /// The quantile `q` must be an integer ranging from 0 to 100 (inclusive).
    InvalidQuantileError { q: usize },
    /// It is impossible to create a histogram with different amount of keys and values
    DifferentSizeParametersError,
    /// It is impossible to create a histrogram with bin width 0
    InvalidBinError,
    /// Lost to much information while analyzing the dihedral degree of the region
    DihedralDegreeAnalysisError,
    /// Region name not found
    NoRegionFoundError { r_name: String },
    /// Generic error for the user
    SystemFailureError,
    /// Lost to much information while analyzing the curvature of the region
    CurvatureAnalysisError,
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnalysisError::NoRegionsError => {
                write!(f, "It is impossible to create a GeometryReport without regions")
            }
            AnalysisError::NoFiniteDataError => {
                write!(f, "It is impossible to make a statistics analisis without data")
            }
            AnalysisError::InvalidQuantileError { q } => {
                write!(f, "Invalid quantile: {} (q must be an integer ranging from 0 to 100)", q)
            }
            DifferentSizeParametersError => {
                write!(f, "It is impossible to create a histogram with different amount of keys and frequencies")
            }
            InvalidBinError => {
                write!(f, "It is impossible to create a histrogram with bin width 0")
            }
            DihedralDegreeAnalysisError => {
                write!(f, "Lost to much information while analyzing the dihedral degree of the region")
            }
            NoRegionFoundError { r_name} => {
                write!(f, "The system was unable to find the region {}", r_name)
            }
            SystemFailureError => {
                write!(f, "Internal error creating the GeometryReport")
            }
            CurvatureAnalysisError => {
                write!(f, "Lost to much information while analyzing the curvature of the region")
            }
        }
    }
}
 
impl Error for AnalysisError {}