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
pub struct MeshOptions {
    pub max_cells: Option<usize>,
    pub cores: usize,
    pub domain: Option<[[f64; 3]; 2]>,
    pub min_cells_at_bbox_axis: Option<usize>,
    pub base_cell_size: Option<f64>,
    pub refined_cell_size: Option<f64>,
    pub high_quality_mesh: bool,
    pub tbl_coverage: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedSettings {
    pub form: AdvancedForm,
    pub max_cores: usize,
    applied: MeshOptions,
    pub has_changes: bool,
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
            applied: MeshOptions {
                max_cells: None,
                cores: max_cores,
                domain: None,
                min_cells_at_bbox_axis: None,
                base_cell_size: None,
                refined_cell_size: None,
                high_quality_mesh: true,
                tbl_coverage: None,
            },
            has_changes: false,
        }
    }
}

impl AdvancedSettings {
    pub fn save(&mut self) -> Result<(), String> {
        self.applied = self.form.parse()?;
        self.has_changes = false;
        Ok(())
    }

    pub fn to_kernel_advanced_params(&self) -> AdvancedParams {
        AdvancedParams {
            tbl_coverage: self.applied.tbl_coverage,
            max_global_cells_given: self.applied.max_cells,
            n_cpus: self.applied.cores,
            high_quality_mesh: self.applied.high_quality_mesh,
            min_cells_at_bbox_axis: self.applied.min_cells_at_bbox_axis,
            base_cell_size: self.applied.base_cell_size,
            refined_cell_size: self.applied.refined_cell_size,
            domain: self.applied.domain,
        }
    }
}

impl AdvancedForm {
    fn parse(&self) -> Result<MeshOptions, String> {
        Ok(MeshOptions {
            max_cells: parse_optional_usize("Máximo de celdas", &self.max_cells)?,
            cores: self.cores,
            domain: parse_domain(&self.domain_min, &self.domain_max)?,
            min_cells_at_bbox_axis: parse_optional_usize(
                "Mínimo celdas por eje",
                &self.min_cells_axis,
            )?,
            base_cell_size: parse_optional_positive_f64(
                "Tamaño de celda base",
                &self.base_cell_size,
                None,
            )?,
            refined_cell_size: parse_optional_positive_f64(
                "Tamaño de celda refinada",
                &self.refined_cell_size,
                None,
            )?,
            high_quality_mesh: self.high_quality_mesh,
            tbl_coverage: parse_optional_positive_f64(
                "Cobertura de capa turbulenta",
                &self.tbl_coverage,
                Some(100.0),
            )?,
        })
    }
}

fn parse_optional_usize(label: &str, input: &str) -> Result<Option<usize>, String> {
    let text = input.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<usize>() {
        Ok(value) if value > 0 => Ok(Some(value)),
        _ => Err(format!("{label}: debe ser un entero mayor a 0")),
    }
}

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
        return Err(format!("{label}: debe ser mayor a 0"));
    }

    if let Some(max) = max
        && value > max
    {
        return Err(format!("{label}: no puede ser mayor que {max}."));
    }

    Ok(Some(value))
}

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
