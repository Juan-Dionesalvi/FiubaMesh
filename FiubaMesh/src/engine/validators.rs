
use crate::engine::engine_errors::EngineError;

pub trait ValidateFloat<T> {
    fn ensure_positive_finite(self, name: &str) -> Result<T, EngineError>;
}

pub trait ValidateFinite {
    fn ensure_finite(self, name: &str) -> Result<f64, EngineError>;
}


impl ValidateFloat<f64> for f64 {
    fn ensure_positive_finite(self, name: &str) -> Result<f64, EngineError> {
        if self.is_finite() && self >= 0.0 {
            Ok(self)
        } else {
            Err(EngineError::NonPositiveFiniteFloat(name.into()))
        }
    }
}

impl ValidateFloat<Option<f64>> for Option<f64> {
    fn ensure_positive_finite(self, name: &str) -> Result<Option<f64>, EngineError> {
        match self {
            Some(value) => Ok(Some(value.ensure_positive_finite(name)?)),
            None => Ok(None),
        }
    }
}

impl ValidateFinite for f64 {
    fn ensure_finite(self, name: &str) -> Result<f64, EngineError> {
        if self.is_finite() {
            Ok(self)
        } else {
            Err(EngineError::NonFiniteFloat(name.into()))
        }
    }
}