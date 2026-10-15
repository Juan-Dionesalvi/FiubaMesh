
use crate::engine::engine_errors::EngineError;

#[derive(Debug, Clone)]
pub struct LayerParams {
    pub expansion_ratio: f64,
    pub final_layer_thickness: f64,
    pub min_thickness: f64,
    pub feature_angle: f64,
}


impl LayerParams {
    // Determines the smallest width of a layer (as a fraction of the first layer).
    const MIN_THICKNESS_FRACTION: f64 = 0.1;    
            
    const LAYER_FEATURE_ANGLE: f64 = 130.0;

    pub fn new(expansion_ratio: f64, final_layer_thickness: f64, initial_layer_thickness: f64) -> Result<LayerParams, EngineError> {
        if !Self::is_a_positive_float(expansion_ratio) {
            return Err(EngineError::NonPositiveFloat("Expansion ratio".into())); 
        } else if !Self::is_a_positive_float(final_layer_thickness) {
            return Err(EngineError::NonPositiveFloat("Final layer thickness".into())); 
        } else if !Self::is_a_positive_float(initial_layer_thickness) {
            return Err(EngineError::NonPositiveFloat("Initial layer thickness".into())); 
        }
        
        let min_thickness = Self::MIN_THICKNESS_FRACTION * initial_layer_thickness;
        
        Ok(LayerParams {
                expansion_ratio,
                final_layer_thickness,
                min_thickness,
                feature_angle: Self::LAYER_FEATURE_ANGLE,
        })
    }
    
    fn is_a_positive_float(float: f64) -> bool {
        float.is_finite() && float >= 0.0
    }
}
