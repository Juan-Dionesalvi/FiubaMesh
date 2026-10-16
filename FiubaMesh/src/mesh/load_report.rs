#[derive(Debug, Default, Clone)]
pub struct LoadReport {
    pub degenerate_removed: usize,
    pub orientation_fixed: bool,
    pub welded_with_tolerance: usize,
    pub warnings: Vec<String>,
}

impl LoadReport {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_welded_vertex(&mut self) {
        self.welded_with_tolerance += 1;
    }

    pub fn record_degenerate_triangle(&mut self) {
        self.degenerate_removed += 1;
    }

    pub fn record_orientation_fix(&mut self) {
        self.orientation_fixed = true;
    }

    pub fn add_warning(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

}