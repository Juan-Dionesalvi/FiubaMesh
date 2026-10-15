use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum EngineError {
    EmptyBoundingBox,
    InvalidTotalThickness { max_total_thickness_percentage: f64 },
    ExcesiveAmountOfCells,
    SmallDomainMargin,
    CouldNotGetQuantile,
    NonPositiveFloat(String),
    InvalidAmountOfLayers,
    InvalidExpansionRatio,
    InvalidLayerInputs,
    // InvalidQuantileError { q: usize },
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
            EngineError::NonPositiveFloat(float_name) => {
                write!(f, "{} must be a positive float", float_name)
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
        }
    }
}

//return Err(EngineError::InvalidQuantileError { q }); 
//return Err(EngineError::NoFiniteDataError.into());

impl Error for EngineError {}