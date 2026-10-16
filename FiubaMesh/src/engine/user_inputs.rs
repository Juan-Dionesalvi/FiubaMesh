
use crate::engine::validators::ValidateFloat;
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
        let expansion_ratio = expansion_ratio.ensure_positive_finite("Expansion ratio")?;
        let final_layer_thickness_given = final_layer_thickness_given.ensure_positive_finite("Final layer thickness")?;
        let initial_layer_thickness_given = initial_layer_thickness_given.ensure_positive_finite("Initial layer thickness")?;
        
        if n_layers < 1 {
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
    
    pub fn get_values(&self) -> (f64, f64, usize, f64) {
        (self.initial_layer_thickness, self.final_layer_thickness, self.n_layers, self.expansion_ratio)
    }
}