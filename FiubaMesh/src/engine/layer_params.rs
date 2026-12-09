use crate::engine::engine_errors::EngineError;
use crate::engine::validators::ValidateFloat;

#[derive(Debug, Clone)]
pub struct LayerParams {
    expansion_ratio: f64,
    final_layer_thickness: f64,
    min_thickness: f64,
    feature_angle: usize,
    slip_feature_angle: usize,
}

impl LayerParams {
    // Determines the smallest width of a layer (as a fraction of the first layer).
    const MIN_THICKNESS_FRACTION: f64 = 0.1;

    const MAX_FEATURE_ANGLE: usize = 180;

    // Returns a struct with the parameters for the addLayersControls dictionary
    // The expansion ratio must be higher than 1.0
    // The thicknesses must be positive
    // The feature angle can not go past 180 degrees
    pub fn new(
        expansion_ratio: f64,
        final_layer_thickness: f64,
        initial_layer_thickness: f64,
        feature_angle: usize,
    ) -> Result<LayerParams, EngineError> {
        let expansion_ratio = expansion_ratio.ensure_positive_finite("El ratio de expansión")?;
        let final_layer_thickness =
            final_layer_thickness.ensure_positive_finite("La altura de la última capa")?;
        let initial_layer_thickness =
            initial_layer_thickness.ensure_positive_finite("La altura de la primera capa")?;

        if expansion_ratio <= 1.0 {
            return Err(EngineError::ValueSmallerThan(
                "ratio de expansión".into(),
                "1".into(),
            ));
        } else if feature_angle > Self::MAX_FEATURE_ANGLE {
            return Err(EngineError::InvalidFeatureAngle);
        }

        let min_thickness = Self::MIN_THICKNESS_FRACTION * initial_layer_thickness;

        Ok(LayerParams {
            expansion_ratio,
            final_layer_thickness,
            min_thickness,
            feature_angle,
            slip_feature_angle: feature_angle / 2,
        })
    }

    pub fn get_expansion_ratio(&self) -> f64 {
        self.expansion_ratio
    }

    pub fn get_final_layer_thickness(&self) -> f64 {
        self.final_layer_thickness
    }

    pub fn get_min_thickness(&self) -> f64 {
        self.min_thickness
    }

    pub fn get_feature_angle(&self) -> usize {
        self.feature_angle
    }

    pub fn get_slip_feature_angle(&self) -> usize {
        self.slip_feature_angle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::validators::ValidateFloat;

    const EXPANSION_RATIO: f64 = 1.2;
    const FINAL_LAYER_THICKNESS: f64 = 5.0;
    const INITIAL_LAYER_THICKNESS: f64 = 0.5;
    const FEATURE_ANGLE: usize = 130;

    #[test]
    fn layer_params_gets_successfully_created() {
        let layer_params = LayerParams::new(
            EXPANSION_RATIO,
            FINAL_LAYER_THICKNESS,
            INITIAL_LAYER_THICKNESS,
            FEATURE_ANGLE,
        )
        .expect("Could not create the layer params needed for the test");

        let expansion = layer_params.get_expansion_ratio();
        let final_thickness = layer_params.get_final_layer_thickness();
        let min_thickness = layer_params.get_min_thickness();
        let feature_angle = layer_params.get_feature_angle();
        let slip_feature_angle = layer_params.get_slip_feature_angle();

        assert_eq!(expansion, EXPANSION_RATIO);
        assert_eq!(final_thickness, FINAL_LAYER_THICKNESS);
        assert_eq!(feature_angle, FEATURE_ANGLE);
        assert_eq!(slip_feature_angle, FEATURE_ANGLE / 2);

        assert!(min_thickness.ensure_positive_finite("").is_ok());
    }

    #[test]
    fn can_not_create_with_invalid_expansion_ratio() {
        assert!(
            LayerParams::new(
                -1.0,
                FINAL_LAYER_THICKNESS,
                INITIAL_LAYER_THICKNESS,
                FEATURE_ANGLE
            )
            .is_err()
        );
        assert!(
            LayerParams::new(
                0.0,
                FINAL_LAYER_THICKNESS,
                INITIAL_LAYER_THICKNESS,
                FEATURE_ANGLE
            )
            .is_err()
        );
        assert!(
            LayerParams::new(
                f64::NAN,
                FINAL_LAYER_THICKNESS,
                INITIAL_LAYER_THICKNESS,
                FEATURE_ANGLE
            )
            .is_err()
        );
        assert!(
            LayerParams::new(
                f64::INFINITY,
                FINAL_LAYER_THICKNESS,
                INITIAL_LAYER_THICKNESS,
                FEATURE_ANGLE
            )
            .is_err()
        );
        assert!(
            LayerParams::new(
                f64::NEG_INFINITY,
                FINAL_LAYER_THICKNESS,
                INITIAL_LAYER_THICKNESS,
                FEATURE_ANGLE
            )
            .is_err()
        );
    }

    #[test]
    fn can_not_create_with_invalid_final_layer_thickness() {
        assert!(
            LayerParams::new(
                EXPANSION_RATIO,
                -5.0,
                INITIAL_LAYER_THICKNESS,
                FEATURE_ANGLE
            )
            .is_err()
        );
        assert!(
            LayerParams::new(EXPANSION_RATIO, 0.0, INITIAL_LAYER_THICKNESS, FEATURE_ANGLE).is_err()
        );
        assert!(
            LayerParams::new(
                EXPANSION_RATIO,
                f64::NAN,
                INITIAL_LAYER_THICKNESS,
                FEATURE_ANGLE
            )
            .is_err()
        );
        assert!(
            LayerParams::new(
                EXPANSION_RATIO,
                f64::INFINITY,
                INITIAL_LAYER_THICKNESS,
                FEATURE_ANGLE
            )
            .is_err()
        );
        assert!(
            LayerParams::new(
                EXPANSION_RATIO,
                f64::NEG_INFINITY,
                INITIAL_LAYER_THICKNESS,
                FEATURE_ANGLE
            )
            .is_err()
        );
    }

    #[test]
    fn can_not_create_with_invalid_initial_layer_thickness() {
        assert!(
            LayerParams::new(EXPANSION_RATIO, FINAL_LAYER_THICKNESS, -0.5, FEATURE_ANGLE).is_err()
        );
        assert!(
            LayerParams::new(EXPANSION_RATIO, FINAL_LAYER_THICKNESS, 0.0, FEATURE_ANGLE).is_err()
        );
        assert!(
            LayerParams::new(
                EXPANSION_RATIO,
                FINAL_LAYER_THICKNESS,
                f64::NAN,
                FEATURE_ANGLE
            )
            .is_err()
        );
        assert!(
            LayerParams::new(
                EXPANSION_RATIO,
                FINAL_LAYER_THICKNESS,
                f64::INFINITY,
                FEATURE_ANGLE
            )
            .is_err()
        );
        assert!(
            LayerParams::new(
                EXPANSION_RATIO,
                FINAL_LAYER_THICKNESS,
                f64::NEG_INFINITY,
                FEATURE_ANGLE
            )
            .is_err()
        );
    }

    #[test]
    fn can_not_create_with_invalid_feature_angle() {
        assert!(
            LayerParams::new(
                EXPANSION_RATIO,
                FINAL_LAYER_THICKNESS,
                INITIAL_LAYER_THICKNESS,
                181
            )
            .is_err()
        );
    }
}
