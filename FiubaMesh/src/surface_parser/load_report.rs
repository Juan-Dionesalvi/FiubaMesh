#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LoadReport {
    degenerate_removed: usize,
    orientation_fixed: bool,
    welded_with_tolerance: usize,
}

impl LoadReport {
    pub fn new() -> Self {
        Self::default()
    }

    // records a welded vertex
    pub fn record_welded_vertex(&mut self) {
        self.welded_with_tolerance += 1;
    }

    // records a degenerate triangle
    pub fn record_degenerate_triangle(&mut self) {
        self.degenerate_removed += 1;
    }

    // records if the orientation was fixed
    pub fn record_orientation_fix(&mut self) {
        self.orientation_fixed = true;
    }

    // returns the number of degenerate triangles removed
    pub fn degenerate_removed(&self) -> usize {
        self.degenerate_removed
    }

    // returns true if there was a chenge in the orientation of the surface
    pub fn orientation_fixed(&self) -> bool {
        self.orientation_fixed
    }

    // returns the number of triangles welded with the tolerance used
    pub fn welded_with_tolerance(&self) -> usize {
        self.welded_with_tolerance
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
    fn test_counters_are_independent() {
        let mut report = LoadReport::new();
        report.record_degenerate_triangle();

        assert_eq!(report.degenerate_removed(), 1);
        assert_eq!(report.welded_with_tolerance(), 0);
        assert!(!report.orientation_fixed());
    }
}
