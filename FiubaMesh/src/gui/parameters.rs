use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone)]
pub enum Thickness {
    Inicial,
    Final,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Clone, Copy)]
pub enum ParamMode {
    Manual,
    SemiAutomatic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Parameters {
    pub mode: ParamMode,
    pub thickness: Thickness,
    pub thickness_value: f64,
    pub thickness_value_str: String,
    pub expansion_ratio: f64,
    pub expansion_ratio_str: String,
    pub n_layers: usize,
    pub n_layers_str: String,
    pub first_layer: f64,
    pub first_layer_str: String,
    pub reynolds: f64,
    pub reynolds_str: String,
    pub characteristic_length: f64,
    pub characteristic_length_str: String,
}

impl Default for Parameters {
    fn default() -> Self {
        Self {
            mode: ParamMode::Manual,
            thickness: Thickness::Inicial,
            thickness_value: 0.00005,
            thickness_value_str: String::new(),
            expansion_ratio: 1.2,
            expansion_ratio_str: String::new(),
            n_layers: 8,
            n_layers_str: String::new(),
            first_layer: 0.00001,
            first_layer_str: String::new(),
            reynolds: 1.0e6,
            reynolds_str: String::new(),
            characteristic_length: 1.0,
            characteristic_length_str: String::new(),
        }
    }
}
impl Parameters {
    fn keep_digits(s: &mut String) {
        s.retain(|c| c.is_ascii_digit());
    }

    fn keep_float(s: &mut String) {
        s.retain(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'));
    }

    fn keep_decimal(s: &mut String) {
        s.retain(|c| c.is_ascii_digit() || c == '.');
    }

    fn parse_and_update<T: FromStr>(input: &mut String, target: &mut T, filter: fn(&mut String)) {
        filter(input);
        if let Ok(val) = input.parse::<T>() {
            *target = val;
        }
    }

    pub fn sync_manual(&mut self) {
        Self::parse_and_update(
            &mut self.thickness_value_str,
            &mut self.thickness_value,
            Self::keep_decimal,
        );
        Self::parse_and_update(
            &mut self.expansion_ratio_str,
            &mut self.expansion_ratio,
            Self::keep_decimal,
        );
        Self::parse_and_update(
            &mut self.n_layers_str,
            &mut self.n_layers,
            Self::keep_digits,
        );
    }

    pub fn sync_semi_automatic(&mut self) {
        Self::parse_and_update(
            &mut self.first_layer_str,
            &mut self.first_layer,
            Self::keep_decimal,
        );
        Self::parse_and_update(&mut self.reynolds_str, &mut self.reynolds, Self::keep_float);
        Self::parse_and_update(
            &mut self.characteristic_length_str,
            &mut self.characteristic_length,
            Self::keep_decimal,
        );
    }
}
