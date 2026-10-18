use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum EngineError {
    EmptyBoundingBox,
    InvalidTotalThickness { max_total_thickness_percentage: f64 },
    ExcesiveAmountOfCells,
    SmallDomainMargin,
    CouldNotGetQuantile,
    NonPositiveFiniteFloat(String),
    NonFiniteFloat(String),
    InvalidAmountOfLayers,
    InvalidExpansionRatio,
    InvalidLayerInputs,
    InvalidResolveFeatureAngle,
    InvalidAmountOfCells,
    ZeroCellsRequired,
}
 
impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::EmptyBoundingBox => {
                write!(f, "The bounding box of the STL is empty")
            }
            EngineError::InvalidTotalThickness { max_total_thickness_percentage } => {
                write!(f, "The total thickness resulting from the user inputs is too big.\nThe total thickness should not be more than {:.0}% of the STL size", max_total_thickness_percentage * 100.0)
            }
            EngineError::ExcesiveAmountOfCells => {
                write!(f, "The base mesh exceedes the maximum amount of cells allowed")
            }
            EngineError::SmallDomainMargin => {
                write!(f, "The domain margin is too small to place a point outside the geometry")
            }
            EngineError::CouldNotGetQuantile => {
                write!(f, "An error ocurred when trying to obtain a quantile")
            }
            EngineError::NonPositiveFiniteFloat(float_name) => {
                write!(f, "{} must be a positive finite float", float_name)
            }
            EngineError::NonFiniteFloat(float_name) => {
                write!(f, "{} must be a finite float", float_name)
            }
            EngineError::InvalidAmountOfLayers => {
                write!(f, "There must be at least one layer")
            }
            EngineError::InvalidExpansionRatio => {
                write!(f, "The expansion ratio must be greater than 1")
            }
            EngineError::InvalidLayerInputs => {
                write!(f, "Either the initial or final layer thickness must be specified")
            }
            EngineError::InvalidResolveFeatureAngle => {
                write!(f, "The resolve feature angle must be between 0 and 180 degrees")
            }
            EngineError::InvalidAmountOfCells => {
                write!(f, "The amount of cells must be greater than 1")
            }
            EngineError::ZeroCellsRequired => {
                write!(f, "The given parameters would require a domain without cells")
            }
        }
    }
}

impl Error for EngineError {}