


#[derive(Debug, Clone)]
pub struct UserInputs {
    initial_layer_thickness: f64,
    final_layer_thickness: f64,
    n_layers: usize,
    expansion_ratio: f64,
}



impl UserInputs {
    fn new(final_layer_thickness_given: Option<f64>, initial_layer_thickness_given: Option<f64>, n_layers: usize, expansion_ratio: f64) -> Option<UserInputs> {
        let final_layer_thickness;
        let initial_layer_thickness;
        
        if n_layers < 1 {
            println!("There must be at least one layer");
            return None;
        } else if expansion_ratio <= 1.0 {
            println!("The expansion ratio must be greater than 1");
            return None;
        }
        
        match final_layer_thickness_given { 
            Some(value) => {
                if value <= 0.0 {
                    println!("The final layer must have a positive thickness");
                    return None;            
                }
                
                final_layer_thickness = value;
                initial_layer_thickness = Self::get_initial_layer_thickness(final_layer_thickness, expansion_ratio, n_layers as f64);
            },
            None => {
                match initial_layer_thickness_given {
                    Some(value) => {
                        if value <= 0.0 {
                            println!("The initial layer must have a positive thickness");
                            return None;            
                        }
                        
                        initial_layer_thickness = value;
                        final_layer_thickness = Self::get_final_layer_thickness(initial_layer_thickness, expansion_ratio, n_layers as f64);
                    },
                    None => return None
                }
            }
        }
        
        
        return Some(UserInputs {
            initial_layer_thickness: initial_layer_thickness,
            final_layer_thickness: final_layer_thickness,
            n_layers: n_layers,
            expansion_ratio: expansion_ratio,
        });
    }
    
    fn get_initial_layer_thickness(final_layer_thickness: f64, expansion_ratio: f64, n_layers: f64) -> f64 {
        return final_layer_thickness / (expansion_ratio.powf(n_layers - 1.0));
    }
    
    fn get_final_layer_thickness(initial_layer_thickness: f64, expansion_ratio: f64, n_layers: f64) -> f64 {
        return initial_layer_thickness * expansion_ratio.powf(n_layers - 1.0);
    }
    
    pub fn get_values(&self) -> (f64, f64, usize, f64) {
        return (self.initial_layer_thickness, self.final_layer_thickness, self.n_layers, self.expansion_ratio);
    }
}