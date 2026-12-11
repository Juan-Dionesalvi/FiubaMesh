use std::error::Error;
use std::fmt;

use crate::analysis::analysis_errors::AnalysisError::{
    CurvatureError, DifferentSizeParameters, DihedralDegreeError, InvalidBin, NoRegionFound,
    SystemFailure,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisError {
    /// It is impossible to create a GeometryReport without regions
    NoRegions,
    /// It is impossible to make a statistics analisis without data
    NoFiniteData,
    /// The quantile `q` must be an integer ranging from 0 to 100 (inclusive).
    InvalidQuantile { q: usize },
    /// It is impossible to create a histogram with different amount of keys and values
    DifferentSizeParameters,
    /// It is impossible to create a histrogram with bin width 0
    InvalidBin,
    /// Lost to much information while analyzing the dihedral degree of the region
    DihedralDegreeError,
    /// Region name not found
    NoRegionFound { r_name: String },
    /// Generic error for the user
    SystemFailure,
    /// Lost to much information while analyzing the curvature of the region
    CurvatureError,
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnalysisError::NoRegions => {
                write!(
                    f,
                    "It is impossible to create a GeometryReport without regions"
                )
            }
            AnalysisError::NoFiniteData => {
                write!(
                    f,
                    "It is impossible to make a statistics analisis without data"
                )
            }
            AnalysisError::InvalidQuantile { q } => {
                write!(
                    f,
                    "Invalid quantile: {} (q must be an integer ranging from 0 to 100)",
                    q
                )
            }
            DifferentSizeParameters => {
                write!(
                    f,
                    "It is impossible to create a histogram with different amount of keys and frequencies"
                )
            }
            InvalidBin => {
                write!(
                    f,
                    "It is impossible to create a histrogram with bin width 0"
                )
            }
            DihedralDegreeError => {
                write!(
                    f,
                    "Lost to much information while analyzing the dihedral degree of the region"
                )
            }
            NoRegionFound { r_name } => {
                write!(f, "The system was unable to find the region {}", r_name)
            }
            SystemFailure => {
                write!(f, "Internal error creating the GeometryReport")
            }
            CurvatureError => {
                write!(
                    f,
                    "Lost to much information while analyzing the curvature of the region"
                )
            }
        }
    }
}

impl Error for AnalysisError {}
