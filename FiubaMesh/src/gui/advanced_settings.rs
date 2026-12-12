use crate::core::kernel::AdvancedParams;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedForm {
    pub cores: usize,
    pub high_quality_mesh: bool,
    pub max_cells: String,
    pub domain_min: [String; 3],
    pub domain_max: [String; 3],
    pub min_cells_axis: String,
    pub base_cell_size: String,
    pub refined_cell_size: String,
    pub tbl_coverage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedSettings {
    pub form: AdvancedForm,
    pub max_cores: usize,
    pub has_changes: bool,
    
    #[serde(skip, default = "default_applied")]
    applied: AdvancedParams,
}

fn default_applied() -> AdvancedParams {
    AdvancedParams {
        tbl_coverage: None,
        max_global_cells_given: None,
        n_cpus: num_cpus::get_physical().max(1),
        high_quality_mesh: true,
        min_cells_at_bbox_axis: None,
        base_cell_size: None,
        refined_cell_size: None,
        domain: None,
    }
}

impl Default for AdvancedSettings {
    fn default() -> Self {
        let max_cores = num_cpus::get_physical().max(1);
        Self {
            form: AdvancedForm {
                cores: max_cores,
                high_quality_mesh: true,
                max_cells: String::new(),
                domain_min: Default::default(),
                domain_max: Default::default(),
                min_cells_axis: String::new(),
                base_cell_size: String::new(),
                refined_cell_size: String::new(),
                tbl_coverage: String::new(),
            },
            max_cores,
            applied: default_applied(),
            has_changes: false,
        }
    }
}

impl AdvancedSettings {
    
    // Parses the settings and if valid, stores them in the format needed by the kernel.
    pub fn save(&mut self) -> Result<(), String> {
        self.applied = self.form.parse()?;
        self.has_changes = false;
        Ok(())
    }

    // Parses the saved settings and stores them in 'applied'.
    // If there are no valid saved settings, uses the default.
    pub fn restore_after_load(&mut self) {
        if let Ok(parsed) = self.form.parse() {
            self.applied = parsed;
            self.has_changes = false;
        } else {
            *self = Self::default();
        }
    }

    // Returns the advanced settings entered by the user using the kernel´s struct.
    pub fn get_parameters(&self) -> AdvancedParams {
        self.applied.clone()
    }
}

impl AdvancedForm {
    
    // Parses all the parameters and returns them in the AdvancedParams format.
    fn parse(&self) -> Result<AdvancedParams, String> {
        Ok(AdvancedParams {
            max_global_cells_given: parse_optional_usize("el máximo de celdas", &self.max_cells)?,
            n_cpus: self.cores,
            domain: parse_domain(&self.domain_min, &self.domain_max)?,
            min_cells_at_bbox_axis: parse_optional_usize(
                "el mínimo de celdas por eje",
                &self.min_cells_axis,
            )?,
            base_cell_size: parse_optional_positive_f64(
                "el tamaño de celda base",
                &self.base_cell_size,
                None,
            )?,
            refined_cell_size: parse_optional_positive_f64(
                "el tamaño de celda refinada",
                &self.refined_cell_size,
                None,
            )?,
            high_quality_mesh: self.high_quality_mesh,
            tbl_coverage: parse_optional_positive_f64(
                "la cobertura de capa turbulenta",
                &self.tbl_coverage,
                Some(100.0),
            )?,
        })
    }
}

// Ensures that the usize is bigger than cero (in case there is a usize).
fn parse_optional_usize(label: &str, input: &str) -> Result<Option<usize>, String> {
    let text = input.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<usize>() {
        Ok(value) if value > 0 => Ok(Some(value)),
        _ => Err(format!("{label} debe ser un entero mayor a 0.")),
    }
}

// Makes sure the value is valid, bigger than cero and smaller than 'max'.
fn parse_optional_positive_f64(
    label: &str,
    input: &str,
    max: Option<f64>,
) -> Result<Option<f64>, String> {
    let text = input.trim();
    if text.is_empty() {
        return Ok(None);
    }

    let value = text
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("{label}: \"{text}\" no es un número válido."))?;

    if value <= 0.0 {
        return Err(format!("{label} debe ser mayor a 0"));
    }

    if let Some(max) = max
        && value > max
    {
        return Err(format!("{label} no puede ser mayor que {max}."));
    }

    Ok(Some(value))
}

// Ensures every coordinate from the minimum point is smaller than that of the maximum.
// All coordinates must be empty or filled.
fn parse_domain(min: &[String; 3], max: &[String; 3]) -> Result<Option<[[f64; 3]; 2]>, String> {
    if min.iter().chain(max.iter()).all(|s| s.trim().is_empty()) {
        return Ok(None);
    }

    let min = parse_corner(min)?;
    let max = parse_corner(max)?;

    if (0..3).any(|i| min[i] >= max[i]) {
        return Err(
            "Cada coordenada del punto mínimo debe ser menor que la del máximo".to_string(),
        );
    }
    Ok(Some([min, max]))
}

// Parses each axis from a coordinate and makes sure none of them are empty.
fn parse_corner(values: &[String; 3]) -> Result<[f64; 3], String> {
    let mut corner = [0.0; 3];
    for (i, text) in values.iter().enumerate() {
        corner[i] = text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or("Se deben completar todas las coordenadas del dominio (o dejar vacías).")?;
    }
    Ok(corner)
}
