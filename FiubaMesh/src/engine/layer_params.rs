
use crate::engine::validators::ValidateFloat;
use crate::engine::engine_errors::EngineError;

#[derive(Debug, Clone)]
pub struct LayerParams {
    expansion_ratio: f64,
    final_layer_thickness: f64,
    min_thickness: f64,
    feature_angle: f64,
}


impl LayerParams {
    // Determines the smallest width of a layer (as a fraction of the first layer).
    const MIN_THICKNESS_FRACTION: f64 = 0.1;    
            
    const LAYER_FEATURE_ANGLE: f64 = 130.0;

    pub fn new(expansion_ratio: f64, final_layer_thickness: f64, initial_layer_thickness: f64) -> Result<LayerParams, EngineError> {
        let expansion_ratio = expansion_ratio.ensure_positive_finite("Expansion ratio")?;
        let final_layer_thickness = final_layer_thickness.ensure_positive_finite("Final layer thickness")?;
        let initial_layer_thickness = initial_layer_thickness.ensure_positive_finite("Initial layer thickness")?;
        
        let min_thickness = Self::MIN_THICKNESS_FRACTION * initial_layer_thickness;
        
        Ok(LayerParams {
                expansion_ratio,
                final_layer_thickness,
                min_thickness,
                feature_angle: Self::LAYER_FEATURE_ANGLE,
        })
    }

    pub fn get_values(&self) -> (f64, f64, f64, f64) {
        (self.expansion_ratio, self.final_layer_thickness, self.min_thickness, self.feature_angle)
    }
}
