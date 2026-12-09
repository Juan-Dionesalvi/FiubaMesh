use crate::engine::engine_errors::EngineError;
use crate::engine::validators::ValidateFloat;

#[derive(Debug, Clone)]
pub struct UserInputs {
    initial_layer_thickness: f64,
    final_layer_thickness: f64,
    expansion_ratio: f64,
    n_layers: usize,
}

impl UserInputs {
    // Creates a struct to store the user inputs for the program, having the option to specify either the initial or final layer thickness
    // There must be at least one layer
    // The expansion ratio must be bigger than 1.0
    // The thickness provided must be positive
    pub fn new(
        initial_layer_thickness_given: Option<f64>,
        final_layer_thickness_given: Option<f64>,
        n_layers: usize,
        expansion_ratio: f64,
    ) -> Result<UserInputs, EngineError> {
        let expansion_ratio = expansion_ratio.ensure_positive_finite("El ratio de expansión")?;
        let final_layer_thickness_given =
            final_layer_thickness_given.ensure_positive_finite("La altura de la última capa")?;
        let initial_layer_thickness_given =
            initial_layer_thickness_given.ensure_positive_finite("La altura de la primera capa")?;

        if n_layers < 1 {
            return Err(EngineError::InvalidAmountOfLayers);
        } else if expansion_ratio <= 1.0 {
            return Err(EngineError::ValueSmallerThan(
                "ratio de expansion".into(),
                "1".into(),
            ));
        }

        let (initial_layer_thickness, final_layer_thickness) =
            match (initial_layer_thickness_given, final_layer_thickness_given) {
                (Some(_), Some(_)) => return Err(EngineError::InvalidLayerInputs),
                (None, None) => return Err(EngineError::InvalidLayerInputs),

                (Some(initial_thickness), _) => (
                    initial_thickness,
                    Self::get_final_layer_thickness_priv(
                        initial_thickness,
                        expansion_ratio,
                        n_layers as f64,
                    ),
                ),

                (None, Some(final_thickness)) => (
                    Self::get_initial_layer_thickness_priv(
                        final_thickness,
                        expansion_ratio,
                        n_layers as f64,
                    ),
                    final_thickness,
                ),
            };

        Ok(UserInputs {
            initial_layer_thickness,
            final_layer_thickness,
            n_layers,
            expansion_ratio,
        })
    }

    // Calculates the initial layer thickness based on the parameters given
    fn get_initial_layer_thickness_priv(
        final_layer_thickness: f64,
        expansion_ratio: f64,
        n_layers: f64,
    ) -> f64 {
        final_layer_thickness / (expansion_ratio.powf(n_layers - 1.0))
    }

    // Calculates the final layer thickness based on the parameters given
    fn get_final_layer_thickness_priv(
        initial_layer_thickness: f64,
        expansion_ratio: f64,
        n_layers: f64,
    ) -> f64 {
        initial_layer_thickness * expansion_ratio.powf(n_layers - 1.0)
    }

    pub fn get_initial_layer_thickness(&self) -> f64 {
        self.initial_layer_thickness
    }

    pub fn get_final_layer_thickness(&self) -> f64 {
        self.final_layer_thickness
    }

    pub fn get_n_layers(&self) -> usize {
        self.n_layers
    }

    pub fn get_expansion_ratio(&self) -> f64 {
        self.expansion_ratio
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_EXPANSION_RATIO: f64 = 1.2;
    const VALID_N_LAYERS: usize = 5;
    const VALID_INITIAL_THICKNESS: f64 = 0.1;
    const VALID_FINAL_THICKNESS: f64 = 0.27;
    const EPSILON: f64 = 1e-8;

    #[test]
    fn user_inputs_gets_successfully_created_with_initial_thickness() {
        let user_inputs = UserInputs::new(
            Some(VALID_INITIAL_THICKNESS),
            None,
            VALID_N_LAYERS,
            VALID_EXPANSION_RATIO,
        )
        .expect("Could not create the user inputs needed for the test");

        let initial_thickness = user_inputs.get_initial_layer_thickness();
        let final_thickness = user_inputs.get_final_layer_thickness();
        let n_layers = user_inputs.get_n_layers();
        let expansion_ratio = user_inputs.get_expansion_ratio();

        assert_eq!(initial_thickness, VALID_INITIAL_THICKNESS);
        assert_eq!(n_layers, VALID_N_LAYERS);
        assert_eq!(expansion_ratio, VALID_EXPANSION_RATIO);

        let expected_final =
            VALID_INITIAL_THICKNESS * VALID_EXPANSION_RATIO.powf((VALID_N_LAYERS - 1) as f64);
        assert!((final_thickness - expected_final).abs() < EPSILON);
    }

    #[test]
    fn user_inputs_gets_successfully_created_with_final_thickness() {
        let user_inputs = UserInputs::new(
            None,
            Some(VALID_FINAL_THICKNESS),
            VALID_N_LAYERS,
            VALID_EXPANSION_RATIO,
        )
        .expect("Could not create the user inputs needed for the test");

        let initial_thickness = user_inputs.get_initial_layer_thickness();
        let final_thickness = user_inputs.get_final_layer_thickness();
        let n_layers = user_inputs.get_n_layers();
        let expansion_ratio = user_inputs.get_expansion_ratio();

        assert_eq!(final_thickness, VALID_FINAL_THICKNESS);
        assert_eq!(n_layers, VALID_N_LAYERS);
        assert_eq!(expansion_ratio, VALID_EXPANSION_RATIO);

        let expected_initial_thickness =
            VALID_FINAL_THICKNESS / VALID_EXPANSION_RATIO.powf((VALID_N_LAYERS - 1) as f64);
        assert!((initial_thickness - expected_initial_thickness).abs() < EPSILON);
    }

    #[test]
    fn can_create_user_inputs_with_a_single_layer() {
        let user_inputs = UserInputs::new(
            Some(VALID_INITIAL_THICKNESS),
            None,
            1,
            VALID_EXPANSION_RATIO,
        )
        .expect("Could not create the user inputs needed for the test");

        let initial_thickness = user_inputs.get_initial_layer_thickness();
        let final_thickness = user_inputs.get_final_layer_thickness();
        let n_layers = user_inputs.get_n_layers();

        assert_eq!(n_layers, 1);
        assert_eq!(initial_thickness, final_thickness);
    }

    #[test]
    fn can_not_provide_both_initial_and_final_thickness() {
        let result = UserInputs::new(
            Some(VALID_INITIAL_THICKNESS),
            Some(VALID_FINAL_THICKNESS),
            VALID_N_LAYERS,
            VALID_EXPANSION_RATIO,
        );

        assert!(matches!(result, Err(EngineError::InvalidLayerInputs)));
    }

    #[test]
    fn initial_and_final_thickness_can_not_both_be_none() {
        let result = UserInputs::new(None, None, VALID_N_LAYERS, VALID_EXPANSION_RATIO);

        assert!(matches!(result, Err(EngineError::InvalidLayerInputs)));
    }

    #[test]
    fn n_layers_must_be_greater_than_one() {
        let result = UserInputs::new(
            Some(VALID_INITIAL_THICKNESS),
            None,
            0,
            VALID_EXPANSION_RATIO,
        );

        assert!(matches!(result, Err(EngineError::InvalidAmountOfLayers)));
    }

    #[test]
    fn can_not_create_with_invalid_expansion_ratio() {
        let invalid_ratios = [
            1.0,
            0.95,
            0.0,
            -1.2,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];

        for &ratio in &invalid_ratios {
            let result =
                UserInputs::new(Some(VALID_INITIAL_THICKNESS), None, VALID_N_LAYERS, ratio);
            assert!(
                result.is_err(),
                "This expansion ratio was supposed to raise an error: {ratio}"
            );
        }
    }

    #[test]
    fn can_not_create_with_invalid_initial_thickness() {
        let invalid_thicknesses = [0.0, -0.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

        for &thickness in &invalid_thicknesses {
            let result =
                UserInputs::new(Some(thickness), None, VALID_N_LAYERS, VALID_EXPANSION_RATIO);
            assert!(
                result.is_err(),
                "This initial thickness was supposed to raise an error: {thickness}"
            );
        }
    }

    #[test]
    fn can_not_create_with_invalid_final_thickness() {
        let invalid_thicknesses = [0.0, -0.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

        for &thickness in &invalid_thicknesses {
            let result =
                UserInputs::new(None, Some(thickness), VALID_N_LAYERS, VALID_EXPANSION_RATIO);
            assert!(
                result.is_err(),
                "This initial thickness was supposed to raise an error: {thickness}"
            );
        }
    }
}
