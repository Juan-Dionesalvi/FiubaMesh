
use crate::engine::engine_errors::EngineError;

pub trait ValidateFloat<T> {
    fn ensure_positive_finite(self, name: &str) -> Result<T, EngineError>;
}

pub trait ValidateFinite {
    fn ensure_finite(self, name: &str) -> Result<f64, EngineError>;
}


impl ValidateFloat<f64> for f64 {
    
    // It makes sure that the float is positive and finite, resulting in an error in case it is not
    fn ensure_positive_finite(self, name: &str) -> Result<f64, EngineError> {
        if self.is_finite() && self > 0.0 {
            Ok(self)
        } else {
            Err(EngineError::NonPositiveFiniteFloat(name.into()))
        }
    }
}

impl ValidateFloat<Option<f64>> for Option<f64> {
    
    // It makes sure that the float inside the Option is positive and finite, resulting in an error in case it is not
    // Returns the float itself inside an Option if it is valid, and None if it is None
    fn ensure_positive_finite(self, name: &str) -> Result<Option<f64>, EngineError> {
        match self {
            Some(value) => Ok(Some(value.ensure_positive_finite(name)?)),
            None => Ok(None),
        }
    }
}

impl ValidateFinite for f64 {
    
    // It makes sure that the float is finite, resulting in an error in case it is not
    fn ensure_finite(self, name: &str) -> Result<f64, EngineError> {
        if self.is_finite() {
            Ok(self)
        } else {
            Err(EngineError::NonFiniteFloat(name.into()))
        }
    }
}