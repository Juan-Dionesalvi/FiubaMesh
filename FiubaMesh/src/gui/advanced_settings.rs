use crate::kernel::kernel::AdvancedParams;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedSettings {
    pub cores: usize,
    pub cores_draft: usize,
    pub max_cores: usize,
    pub max_cells_str: String,
    pub max_cells: Option<usize>,
    pub domain_min_str: [String; 3],
    pub domain_max_str: [String; 3],
    pub domain_min: Option<[f64; 3]>,
    pub domain_max: Option<[f64; 3]>,
    pub high_quality_mesh: bool,
    pub high_quality_mesh_draft: bool,
    pub min_cells_axis_str: String,
    pub min_cells_axis: Option<usize>,
    pub base_cell_size_str: String,
    pub base_cell_size: Option<f64>,
    pub refined_cell_size_str: String,
    pub refined_cell_size: Option<f64>,
    pub tbl_coverage_str: String,
    pub tbl_coverage: Option<f64>,
}

impl Default for AdvancedSettings {
    fn default() -> Self {
        let max_cores = num_cpus::get_physical().max(1);
        Self {
            cores: max_cores,
            cores_draft: max_cores,
            max_cores,
            max_cells_str: String::new(),
            max_cells: None,
            domain_min_str: Default::default(),
            domain_min: None,
            domain_max_str: Default::default(),
            domain_max: None,
            high_quality_mesh: true,
            high_quality_mesh_draft: true,
            min_cells_axis_str: String::new(),
            min_cells_axis: None,
            base_cell_size_str: String::new(),
            base_cell_size: None,
            refined_cell_size_str: String::new(),
            refined_cell_size: None,
            tbl_coverage_str: String::new(),
            tbl_coverage: None,
        }
    }
}

impl AdvancedSettings {
    fn keep_digits(s: &mut String) {
        s.retain(|c| c.is_ascii_digit());
    }

    fn keep_float(s: &mut String) {
        s.retain(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'));
    }

    fn parse_optional_usize(label: &str,input: &str) -> Result<Option<usize>,String> {
        let string = input.trim();
        if string.is_empty() {
            return Ok(None)
        }
        match string.parse::<usize>() {
            Ok(value) if value > 0 => Ok(Some(value)),
            _ => Err(format!("{label}: debe ser un entero mayor a 0"))
        } 
    }

    fn parse_optional_positive_f64(label: &str ,input: &str, max: Option<f64>) -> Result<Option<f64>, String> {
        let string = input.trim();
        if string.is_empty() {
            return Ok(None)
        }

        let value = string.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite()).
            ok_or_else(|| format!("{label}: \"{string}\" no es un número válido."))?;

        if value < 0.0 {
            return Err(format!("{label}: debe ser mayor a 0"));
        }

        if let Some(max) = max && value > max {
            return Err(format!("{label}: no puede ser mayor que {max}."));
        }

        Ok(Some(value))    
    }

    pub fn sanitize(&mut self) {
        Self::keep_digits(&mut self.max_cells_str);
        Self::keep_digits(&mut self.min_cells_axis_str);
        Self::keep_float(&mut self.base_cell_size_str);
        Self::keep_float(&mut self.refined_cell_size_str);
        Self::keep_float(&mut self.tbl_coverage_str);
        for s in self.domain_min_str.iter_mut().chain(self.domain_max_str.iter_mut()) {
            Self::keep_float(s);
        }
    }

    fn try_save(&mut self) -> Result<(), String> {
        
        let max_cells = Self::parse_optional_usize("Máximo de celdas", &self.max_cells_str)?;
        let min_cells_axis = Self::parse_optional_usize("Mínimo celdas por eje", &self.min_cells_axis_str)?;
        let base_cell_size = Self::parse_optional_positive_f64("Tamaño de celda base", &self.base_cell_size_str, None)?;
        let refined_cell_size = Self::parse_optional_positive_f64("Tamaño de celda refinada", &self.refined_cell_size_str, None)?;
        let tbl_coverage = Self::parse_optional_positive_f64("Cobertura de capa turbulenta", &self.tbl_coverage_str,Some(100.0))?;
        let domain = Self::parse_domain(&self.domain_min_str, &self.domain_max_str)?;

        self.cores = self.cores_draft;
        self.high_quality_mesh = self.high_quality_mesh_draft;
        self.max_cells = max_cells;
        self.min_cells_axis = min_cells_axis;
        self.base_cell_size = base_cell_size;
        self.refined_cell_size = refined_cell_size;
        self.tbl_coverage = tbl_coverage;
        self.domain_min = domain.map(|(min, _)| min);
        self.domain_max = domain.map(|(_, max)| max);
        Ok(())
    }

    pub fn save(&mut self) -> Result<(), String>{
        self.try_save()
    }

    fn parse_domain(min: &[String; 3], max: &[String; 3]) -> Result<Option<([f64; 3],[f64; 3])>, String> {

        if min.iter().chain(max.iter()).all(|s| s.trim().is_empty()) {
            return Ok(None);
        }

        let parse = |strs: &[String; 3]| -> Result<[f64; 3], String> {
            let mut out = [0.0; 3];
            for (i, s) in strs.iter().enumerate() {
                out[i] = s
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| {
                        "Completá las seis coordenadas del dominio (o dejalas todas vacías)"
                            .to_string()
                    })?;
            }
            Ok(out)
        };

        let min = parse(min)?;
        let max = parse(max)?;

        if (0..3).any(|i| min[i] >= max[i]) {
            return Err(
                "Cada coordenada del punto mínimo debe ser menor que la del máximo".to_string(),
            );
        }
        Ok(Some((min,max)))
    }
    
    pub fn get_settings(&self) -> AdvancedParams {
        AdvancedParams {        
            tbl_coverage: self.tbl_coverage,
            max_global_cells_given: self.max_cells, 
            n_cpus: self.cores, 
            high_quality_mesh: self.high_quality_mesh, 
            min_cells_at_bbox_axis: self.min_cells_axis, 
            base_cell_size: self.base_cell_size, 
            refined_cell_size: self.refined_cell_size, 
            domain: self.domain_min.zip(self.domain_max).map(|(min, max)| [min, max]),
        }
    }
}
