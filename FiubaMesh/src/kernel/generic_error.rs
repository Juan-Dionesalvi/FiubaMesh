use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenericError {
    /// Generic error for the user
    SystemFailureError(String),
}

impl fmt::Display for GenericError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GenericError::SystemFailureError(detail) => {
                write!(f, "Error interno del sistema: {}", detail)
            }
        }
    }
}

impl From<String> for GenericError {
    fn from(detail: String) -> Self {
        GenericError::SystemFailureError(detail)
    }
}