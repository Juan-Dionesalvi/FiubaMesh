use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum EngineError {
    EmptyBoundingBox,
    InvalidTotalThickness(f64),
    SmallDomainMargin,
    NonPositiveFiniteFloat(String),
    NonFiniteFloat(String),
    ValueSmallerThan(String, String),
    InvalidAmountOfLayers,
    InvalidLayerInputs,
    InvalidFeatureAngle,
    InvalidRefinedCellSize,
    InsufficientAmountOfCells,
    InvalidRefinementLevels,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::EmptyBoundingBox => {
                write!(f, "La bounding box del stl se encuentra vacía")
            }
            EngineError::InvalidTotalThickness(max_total_thickness_percentage) => {
                write!(
                    f,
                    "El espesor total de la pila de capas resulta muy grande.\nEste no debería ser superior al {:.0}% del eje más corto de la bounding box.",
                    max_total_thickness_percentage * 100.0
                )
            }
            EngineError::SmallDomainMargin => {
                write!(
                    f,
                    "El margen entre el dominio y la bounding box es demasiado chico y no permite colocar un punto fuera de la geometría."
                )
            }
            EngineError::NonPositiveFiniteFloat(float_name) => {
                write!(
                    f,
                    "{} debe ser un número de punto flotante positivo.",
                    float_name
                )
            }
            EngineError::NonFiniteFloat(float_name) => {
                write!(
                    f,
                    "{} debe ser un número de punto flotante finito.",
                    float_name
                )
            }
            EngineError::InvalidAmountOfLayers => {
                write!(f, "Debe haber al menos una capa.")
            }
            EngineError::InvalidLayerInputs => {
                write!(
                    f,
                    "Se debe especificar el espesor de la primera o de la última capa."
                )
            }
            EngineError::InvalidFeatureAngle => {
                write!(f, "El feature angle debe estar entre 0 y 180 grados.")
            }
            EngineError::ValueSmallerThan(value_name, minimum_allowed) => {
                write!(f, "El {} debe ser mayor a {}.", value_name, minimum_allowed)
            }
            EngineError::InvalidRefinedCellSize => {
                write!(
                    f,
                    "No es posible alcanzar el tamaño de celda de superficie pedido con el límite actual de celdas, considere incrementarlo."
                )
            }
            EngineError::InsufficientAmountOfCells => {
                write!(
                    f,
                    "No fue posible hallar una configuración compatible con el límite actual de celdas, considere incrementarlo."
                )
            }
            EngineError::InvalidRefinementLevels => {
                write!(
                    f,
                    "El máximo nivel de refinamiento debe ser superior al mínimo."
                )
            }
        }
    }
}

impl Error for EngineError {}
