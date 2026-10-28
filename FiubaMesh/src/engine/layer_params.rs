
use crate::engine::validators::ValidateFloat;
use crate::engine::engine_errors::EngineError;

#[derive(Debug, Clone)]
pub struct LayerParams {
    expansion_ratio: f64,
    final_layer_thickness: f64,
    min_thickness: f64,
    feature_angle: usize,
}


impl LayerParams {
    // Determines the smallest width of a layer (as a fraction of the first layer).
    const MIN_THICKNESS_FRACTION: f64 = 0.1;    
            
    const MAX_FEATURE_ANGLE: usize = 180;

    // Returns a struct with the parameters for the addLayersControls dictionary
    // The expansion ratio must be higher than 1.0
    // The thicknesses must be positive
    // The feature angle can not go past 180 degrees
    pub fn new(expansion_ratio: f64, final_layer_thickness: f64, initial_layer_thickness: f64, feature_angle: usize) -> Result<LayerParams, EngineError> {
        let expansion_ratio = expansion_ratio.ensure_positive_finite("Expansion ratio")?;
        let final_layer_thickness = final_layer_thickness.ensure_positive_finite("Final layer thickness")?;
        let initial_layer_thickness = initial_layer_thickness.ensure_positive_finite("Initial layer thickness")?;
       
        if expansion_ratio <= 1.0 {
            return Err(EngineError::InvalidExpansionRatio.into());
        } else if feature_angle > Self::MAX_FEATURE_ANGLE {
            return Err(EngineError::InvalidFeatureAngle.into());
        }
        
        let min_thickness = Self::MIN_THICKNESS_FRACTION * initial_layer_thickness;
        
        Ok(LayerParams {
                expansion_ratio,
                final_layer_thickness,
                min_thickness,
                feature_angle,
        })
    }

    pub fn get_values(&self) -> (f64, f64, f64, usize) {
        (self.expansion_ratio, self.final_layer_thickness, self.min_thickness, self.feature_angle)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::validators::ValidateFloat;
    
    #[test]
    fn layer_params_gets_succesfully_created() {
        let expansion_ratio = 1.2;
        let final_layer_thickness = 5.0;
        let initial_layer_thickness = 0.5;
        let feature_angle = 130;

        let result = LayerParams::new(expansion_ratio, final_layer_thickness, initial_layer_thickness, feature_angle);
        assert!(result.is_ok());

        let layer_params = result.unwrap();
        let (expansion, final_thickness, min_thickness, angle) = layer_params.get_values();

        assert_eq!(expansion, 1.2);
        assert_eq!(final_thickness, 5.0);
        assert_eq!(angle, 130);
        
        assert!(min_thickness.ensure_positive_finite("").is_ok());
    }
    
    #[test]
    fn can_not_create_with_invalid_expansion_ratio() {
        assert!(LayerParams::new(-1.0, 5.0, 0.5, 130).is_err());
        assert!(LayerParams::new(0.0, 5.0, 0.5, 130).is_err());
        assert!(LayerParams::new(f64::NAN, 5.0, 0.5, 130).is_err());
        assert!(LayerParams::new(f64::INFINITY, 5.0, 0.5, 130).is_err());
        assert!(LayerParams::new(f64::NEG_INFINITY, 5.0, 0.5, 130).is_err());
    }
    
    #[test]
    fn can_not_create_with_invalid_final_layer_thickness() {
        assert!(LayerParams::new(1.2, -5.0, 0.5, 130).is_err());
        assert!(LayerParams::new(1.2, 0.0, 0.5, 130).is_err());
        assert!(LayerParams::new(1.2, f64::NAN, 0.5, 130).is_err());
        assert!(LayerParams::new(1.2, f64::INFINITY, 0.5, 130).is_err());
        assert!(LayerParams::new(1.2, f64::NEG_INFINITY, 0.5, 130).is_err());
    }
    
    #[test]
    fn can_not_create_with_invalid_initial_layer_thickness() {
        assert!(LayerParams::new(1.2, 5.0, -0.5, 130).is_err());
        assert!(LayerParams::new(1.2, 5.0, 0.0, 130).is_err());
        assert!(LayerParams::new(1.2, 5.0, f64::NAN, 130).is_err());
        assert!(LayerParams::new(1.2, 5.0, f64::INFINITY, 130).is_err());
        assert!(LayerParams::new(1.2, 5.0, f64::NEG_INFINITY, 130).is_err());
    }
    
    #[test]
    fn can_not_create_with_invalid_feature_angle() {
        assert!(LayerParams::new(1.2, 5.0, 0.5, 181).is_err());
    }
}