#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LoadReport {
    degenerate_removed: usize,
    orientation_fixed: bool,
    welded_with_tolerance: usize,
    warnings: Vec<String>,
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

    pub fn degenerate_removed(&self) -> usize {
        self.degenerate_removed
    }

    pub fn orientation_fixed(&self) -> bool {
        self.orientation_fixed
    }

    pub fn welded_with_tolerance(&self) -> usize {
        self.welded_with_tolerance
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }


}

#[cfg(test)]
mod tests {
    use super::*;
 
    #[test]
    fn test_new_report_is_empty() {
        let report = LoadReport::new();
 
        assert_eq!(report.degenerate_removed(), 0);
        assert!(!report.orientation_fixed());
        assert_eq!(report.welded_with_tolerance(), 0);
        assert!(report.warnings().is_empty());
    }

        #[test]
    fn test_new_is_the_same_as_default() {
        assert_eq!(LoadReport::new(), LoadReport::default());
    }

    #[test]
    fn test_record_welded_vertex_increments_the_counter() {
        let mut report = LoadReport::new();
        report.record_welded_vertex();
        report.record_welded_vertex();
        report.record_welded_vertex();
 
        assert_eq!(report.welded_with_tolerance(), 3);
    }

    #[test]
    fn test_record_degenerate_triangle_increments_the_counter() {
        let mut report = LoadReport::new();
        report.record_degenerate_triangle();
        report.record_degenerate_triangle();
 
        assert_eq!(report.degenerate_removed(), 2);
    }

    #[test]
    fn test_record_orientation_fix_sets_the_flag_and_stays_set() {
        let mut report = LoadReport::new();
        report.record_orientation_fix();
        assert!(report.orientation_fixed());
 
        report.record_orientation_fix();
        assert!(report.orientation_fixed());
    }

    #[test]
    fn test_warnings_keep_their_order_and_accept_str_and_string() {
        let mut report = LoadReport::new();
        report.add_warning("primera");
        report.add_warning(String::from("segunda"));
 
        assert_eq!(
            report.warnings().to_vec(),
            vec!["primera".to_string(), "segunda".to_string()]
        );
    }

    #[test]
    fn test_counters_are_independent() {
        let mut report = LoadReport::new();
        report.record_degenerate_triangle();
 
        assert_eq!(report.degenerate_removed(), 1);
        assert_eq!(report.welded_with_tolerance(), 0);
        assert!(!report.orientation_fixed());
    }
}