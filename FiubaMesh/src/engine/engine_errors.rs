use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum EngineError {
    EmptyBoundingBox,
    InvalidTotalThickness(f64),
    SmallDomainMargin,
    NonPositiveFiniteFloat(String),
    NonFiniteFloat(String),
    InvalidAmountOfLayers,
    InvalidExpansionRatio,
    InvalidLayerInputs,
    InvalidFeatureAngle,
    InvalidAmountOfCells,
    InvalidAmountOfCpus,
    InvalidRefinedCellSize,
    InvalidNCellsBetweenLevels,
    InsufficientAmountOfCells,
    InvalidRefinementLevels,
    InvalidCellsAtBboxAxis,
}
 
impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::EmptyBoundingBox => {
                write!(f, "The bounding box of the STL is empty")
            }
            EngineError::InvalidTotalThickness(max_total_thickness_percentage) => {
                write!(f, "The total thickness resulting from the user inputs is too big.\nThe total thickness should not be bigger than {:.0}% of the smallest axis of the bounding box", max_total_thickness_percentage * 100.0)
            }
            EngineError::SmallDomainMargin => {
                write!(f, "The domain margin is too small to place a point outside the geometry")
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
            EngineError::InvalidFeatureAngle => {
                write!(f, "The feature angle must be between 0 and 180 degrees")
            }
            EngineError::InvalidAmountOfCells => {
                write!(f, "The amount of cells must be greater than 1")
            }
            EngineError::InvalidAmountOfCpus => {
                write!(f, "The amount of cpus must be greater than 1")
            }
            EngineError::InvalidCellsAtBboxAxis => {
                write!(f, "The minimum amount of cells at any bounding box axis must be greater than 1")
            }
            EngineError::InvalidRefinedCellSize => {
                write!(f, "It is not possible to mesh with the specified refined cell size, consider increasing the maximum amount of cells allowed")
            }
            EngineError::InvalidNCellsBetweenLevels => {
                write!(f, "The amount of cells between levels must be greater than 1")
            }
            EngineError::InsufficientAmountOfCells => {
                write!(f, "Could not find a configuration for the given cell budget, consider increasing the maximum amount of cells allowed")
            }
            EngineError::InvalidRefinementLevels => {
                write!(f, "The minimum level of the refinement is bigger than the maximum")
            }
        }
    }
}

impl Error for EngineError {}