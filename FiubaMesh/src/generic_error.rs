use std::error::Error;
use std::fmt;

use crate::generic_error::GenericError::SystemFailureError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenericError {
    /// Generic error for the user
    SystemFailureError,
}

impl fmt::Display for GenericError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SystemFailureError => {
                write!(f, "Internal error")
            }
        }
    }
}