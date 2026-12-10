use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenericError {
    /// Generic error for the user
    SystemFailureError(String),
    InvalidConfiguration(String),
    IOError(String),
    InvalidOpenFoamEnviroment(String),
    CommandFailure(String),
    InvalidLog(String),
    InvalidStl(String),
    InvalidTransitionError,
    Busy,
}

impl fmt::Display for GenericError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GenericError::SystemFailureError(detail) => {
                write!(f, "Error interno del sistema: {}", detail)
            }
            GenericError::InvalidConfiguration(detail) => {
                write!(f, "Configuración inválida: {}", detail)
            }
            GenericError::IOError(detail) => {
                write!(f, "Error de entrada/salida: {}", detail)
            }
            GenericError::InvalidOpenFoamEnviroment(detail) => {
                write!(f, "Entorno de openFoam inválido: {}", detail)
            }
            GenericError::CommandFailure(detail) => {
                write!(f, "Comando fallido: {}", detail)
            }
            GenericError::InvalidLog(detail) => {
                write!(f, "Log inválido: {}", detail)
            }
            GenericError::InvalidStl(detail) => {
                write!(f, "Stl inválido/ausente: {}", detail)
            }
            GenericError::InvalidTransitionError => {
                write!(f, "No se puede realizar la operacion mientras otra se esta ejecutando")
            }
            GenericError::Busy => {
                write!(f, "El kernel está ocupado. Espere a que termine la operación actual")
            }
        }
    }
}

impl From<String> for GenericError {
    fn from(detail: String) -> Self {
        GenericError::SystemFailureError(detail)
    }
}