


#[derive(Debug, Clone)]
pub struct LayerParams {
    pub expansion_ratio: f64,
    pub final_layer_thickness: f64,
    pub min_thickness: f64,
    pub feature_angle: f64,
}


impl LayerParams {
    pub fn new(expansion_ratio: f64, final_layer_thickness: f64, initial_layer_thickness: f64) -> LayerParams {
        // Determines the smallest width of a layer (as a fraction of the first layer).
        const MIN_THICKNESS_FRACTION: f64 = 0.1;    
        
        const LAYER_FEATURE_ANGLE: f64 = 130.0;
        
        let min_thickness = MIN_THICKNESS_FRACTION * initial_layer_thickness;
        
        return LayerParams {
                expansion_ratio: expansion_ratio,
                final_layer_thickness: final_layer_thickness,
                min_thickness: min_thickness,
                feature_angle: LAYER_FEATURE_ANGLE,
            };
    }
}
