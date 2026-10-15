
use crate::engine::engine_errors::EngineError;

#[derive(Debug, Clone)]
pub struct UserInputs {
    initial_layer_thickness: f64,
    final_layer_thickness: f64,
    expansion_ratio: f64,
    n_layers: usize,
}


impl UserInputs {
    fn new(final_layer_thickness_given: Option<f64>, initial_layer_thickness_given: Option<f64>, n_layers: usize, expansion_ratio: f64) -> Result<UserInputs, EngineError> {
        if !Self::is_a_positive_float(expansion_ratio) {
            return Err(EngineError::NonPositiveFloat("Expansion ratio".into())); 
        } else if final_layer_thickness_given.is_some_and(|value| !Self::is_a_positive_float(value)) {
            return Err(EngineError::NonPositiveFloat("Final layer thickness".into())); 
        } else if initial_layer_thickness_given.is_some_and(|value| !Self::is_a_positive_float(value)) {
            return Err(EngineError::NonPositiveFloat("Initial layer thickness".into())); 
        } else if n_layers < 1 {
            return Err(EngineError::InvalidAmountOfLayers.into());
        } else if expansion_ratio <= 1.0 {
            return Err(EngineError::InvalidExpansionRatio.into());
        }
        
        let (initial_layer_thickness, final_layer_thickness) = match (initial_layer_thickness_given, final_layer_thickness_given) {
            (Some(initial_thickness), _) => (
                initial_thickness, 
                Self::get_final_layer_thickness(initial_thickness, expansion_ratio, n_layers as f64)
            ),
            (None, Some(final_thickness)) => (
                Self::get_initial_layer_thickness(final_thickness, expansion_ratio, n_layers as f64),
                final_thickness
            ),
            (None, None) => return Err(EngineError::InvalidLayerInputs.into()),
        };
        
        
        
        Ok(UserInputs {
            initial_layer_thickness,
            final_layer_thickness,
            n_layers,
            expansion_ratio,
        })
    }
    
    fn get_initial_layer_thickness(final_layer_thickness: f64, expansion_ratio: f64, n_layers: f64) -> f64 {
        final_layer_thickness / (expansion_ratio.powf(n_layers - 1.0))
    }
    
    fn get_final_layer_thickness(initial_layer_thickness: f64, expansion_ratio: f64, n_layers: f64) -> f64 {
        initial_layer_thickness * expansion_ratio.powf(n_layers - 1.0)
    }
    
    fn is_a_positive_float(float: f64) -> bool {
        float.is_finite() && float >= 0.0
    }
    
    pub fn get_values(&self) -> (f64, f64, usize, f64) {
        (self.initial_layer_thickness, self.final_layer_thickness, self.n_layers, self.expansion_ratio)
    }
}