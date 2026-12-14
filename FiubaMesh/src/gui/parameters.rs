use serde::{Deserialize, Serialize};
use std::str::FromStr;

use crate::core::kernel::{ManualParams, SemiAutomaticParams};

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
    pub thickness_value_str: String,
    pub expansion_ratio_str: String,
    pub n_layers_str: String,
    pub first_layer_str: String,
    pub reynolds_str: String,
    pub characteristic_length_str: String,
}

impl Default for Parameters {
    fn default() -> Self {
        Self {
            mode: ParamMode::Manual,
            thickness: Thickness::Inicial,
            thickness_value_str: String::new(),
            expansion_ratio_str: String::new(),
            n_layers_str: String::new(),
            first_layer_str: String::new(),
            reynolds_str: String::new(),
            characteristic_length_str: String::new(),
        }
    }
}

impl Parameters {
    // Returns the case manual parameters in the format specified by the kernel.
    pub fn to_kernel_manual_params(&self) -> Result<ManualParams, String> {
        let thickness: f64 = parse("el espesor de capa.", &self.thickness_value_str)?;
        let (initial_thickness, final_thickness) = match self.thickness {
            Thickness::Inicial => (Some(thickness), None),
            Thickness::Final => (None, Some(thickness)),
        };

        Ok(ManualParams {
            initial_layer_thickness: initial_thickness,
            final_layer_thickness: final_thickness,
            n_layers: parse("el número de capas.", &self.n_layers_str)?,
            expansion_ratio: parse("el ratio de expansión.", &self.expansion_ratio_str)?,
        })
    }

    // Returns the case semi-automatic parameters in the format specified by the kernel.
    pub fn to_kernel_semi_automatic_params(&self) -> Result<SemiAutomaticParams, String> {
        Ok(SemiAutomaticParams {
            initial_layer_thickness: parse(
                "el espesor de la primera capa.",
                &self.first_layer_str,
            )?,
            reynolds_number: parse("el número de Reynolds.", &self.reynolds_str)?,
            characteristic_length: parse(
                "la longitud característica.",
                &self.characteristic_length_str,
            )?,
        })
    }
}

// Parses the given parameter, resulting in an error if empty.
fn parse<T: FromStr>(label: &str, text: &str) -> Result<T, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("debe especificar {label}"));
    }
    text.parse()
        .map_err(|_| format!("{label}: \"{text}\" no es un valor válido."))
}
