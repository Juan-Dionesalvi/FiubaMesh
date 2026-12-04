pub struct AdvancedSettings {
    pub cores: usize,
    pub max_cores: usize,
    pub max_cells_str: String,
    pub max_cells: Option<usize>,
    pub domain_min_str: [String; 3],
    pub domain_max_str: [String; 3],
    pub domain_min: Option<[f64; 3]>,
    pub domain_max: Option<[f64; 3]>,
    pub high_quality_mesh: bool,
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
            max_cores,
            max_cells_str: String::new(),
            max_cells: None,
            domain_min_str: Default::default(),
            domain_min: None,
            domain_max_str: Default::default(),
            domain_max: None,
            high_quality_mesh: true,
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

    fn parse_positive_usize(input: &mut String) -> Option<usize> {
        Self::keep_digits(input);
        input.parse::<usize>().ok().filter(|&v| v > 0)
    }

    fn parse_optional_float(input: &mut String) -> Option<f64> {
        Self::keep_float(input);
        input.parse::<f64>().ok()
    }

    pub fn sync_parameters(&mut self) {
        self.max_cells = Self::parse_positive_usize(&mut self.max_cells_str);
        self.min_cells_axis = Self::parse_positive_usize(&mut self.min_cells_axis_str);
        self.base_cell_size = Self::parse_optional_float(&mut self.base_cell_size_str);
        self.refined_cell_size = Self::parse_optional_float(&mut self.refined_cell_size_str);
        self.tbl_coverage = Self::parse_optional_float(&mut self.tbl_coverage_str);

        for s in self
            .domain_min_str
            .iter_mut()
            .chain(&mut self.domain_max_str)
        {
            Self::keep_float(s);
        }
    }

    pub fn domain_bounds(&mut self) -> Result<(), String> {
        self.domain_min = None;
        self.domain_max = None;
        if self
            .domain_min_str
            .iter()
            .chain(self.domain_max_str.iter())
            .all(|s| s.trim().is_empty())
        {
            return Ok(());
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

        let min = parse(&self.domain_min_str)?;
        let max = parse(&self.domain_max_str)?;
        if (0..3).any(|i| min[i] >= max[i]) {
            return Err(
                "Cada coordenada del punto mínimo debe ser menor que la del máximo".to_string(),
            );
        }
        self.domain_min = Some(min);
        self.domain_max = Some(max);
        Ok(())
    }
}
