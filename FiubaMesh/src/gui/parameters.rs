use serde::{Deserialize, Serialize};
use std::str::FromStr;

use crate::kernel::kernel::{ManualParams, SemiAutomaticParams};

enum KernelParam {
    ManualParams(ManualParams),
    SemiAutomaticParams(SemiAutomaticParams)
}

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
    pub fn to_kernel_params(&self) -> Result<KernelParam, String> {
        match self.mode {
            ParamMode::Manual => Ok(KernelParam::ManualParams(self.to_kernel_manual_params()?)),
            ParamMode::SemiAutomatic => Ok(KernelParam::SemiAutomaticParams(self.to_kernel_semi_automatic_params()?))
        }
    }

    fn to_kernel_manual_params(&self) -> Result<ManualParams, String> {
        let thickness: f64 = parse("Espesor", &self.thickness_value_str)?;
        let (initial_thickness, final_thickness) = match self.thickness {
            Thickness::Inicial => (Some(thickness), None),
            Thickness::Final => (None, Some(thickness)),
        };

        Ok(ManualParams { 
            initial_layer_thickness: initial_thickness, 
            final_layer_thickness: final_thickness, 
            n_layers:  parse("Número de capas", &self.n_layers_str)?, 
            expansion_ratio: parse("Expansion ratio", &self.expansion_ratio_str)?, 
        })
    } 

    fn to_kernel_semi_automatic_params(&self) -> Result<SemiAutomaticParams, String> {
        Ok(SemiAutomaticParams { 
            initial_layer_thickness: parse("Espesor de primera capa", &self.first_layer_str)?, 
            reynolds_number: parse("Número de Reynolds", &self.reynolds_str)?, 
            characteristic_length: parse("Longitud característica", &self.characteristic_length_str)?, 
        })
    }
}

fn parse<T: FromStr>(label: &str, text: &str) -> Result<T, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("{label}: no puede estar vacío"));
    }
    text.parse()
        .map_err(|_| format!("{label}: \"{text}\" no es un valor válido"))
}

