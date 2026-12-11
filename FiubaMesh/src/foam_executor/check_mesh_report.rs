use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

// Represents a missing metric in the checkmesh log
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingMetric {
    MaxNonOrthogonality,
    MaxSkewness,
    NegativeVolumeCells,
    OpenFoamVerdict,
}

// Represents the state of the mesh according to the log
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckMeshStatus {
    Accepted,
    Rejected,
    IncompleteLog,
}

// Contains some information from the checkmesh log
#[derive(Debug, Clone, Default)]
pub struct CheckMeshReport {
    pub max_non_orthogonality: Option<f64>,
    pub max_skewness: Option<f64>,
    pub negative_volume_cells: Option<usize>,
    pub failed_checks: Option<usize>,
    pub openfoam_result_is_ok: Option<bool>,
}

impl CheckMeshReport {
    // Extracts the first numeric token appearing right after `marker`
    fn extract_token_after<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
        let (_, rest) = line.split_once(marker)?;
        rest.split_whitespace()
            .next()
            .map(|token| token.trim_end_matches(','))
    }

    // Parses the maximum non-orthogonality value
    fn parse_non_orthogonality(&mut self, line: &str) {
        if let Some(val) = Self::extract_token_after(line, "Mesh non-orthogonality Max:")
            .and_then(|s| s.parse().ok())
        {
            self.max_non_orthogonality = Some(val);
        }
    }

    // Parses the maximum skewness value
    fn parse_skewness(&mut self, line: &str) {
        if let Some(val) =
            Self::extract_token_after(line, "Max skewness =").and_then(|s| s.parse().ok())
        {
            self.max_skewness = Some(val);
        }
    }

    // Parses the number of negative volume cells
    fn parse_negative_volume_cells(&mut self, line: &str) {
        if let Some(count) = Self::extract_token_after(line, "Number of negative volume cells:")
            .and_then(|s| s.parse().ok())
        {
            self.negative_volume_cells = Some(count);
        }
    }

    // Parses the failed mesh checks summary line
    fn parse_failed_checks(&mut self, line: &str) {
        let count = line
            .strip_prefix("Failed ")
            .and_then(|s| {
                s.strip_suffix(" mesh checks.")
                    .or_else(|| s.strip_suffix(" mesh check."))
            })
            .and_then(|num| num.trim().parse::<u64>().ok());

        if let Some(n) = count {
            self.failed_checks = Some(n as usize);
            self.openfoam_result_is_ok = Some(false);
        }
    }

    // Returns true if the line reports mesh non-orthogonality
    fn is_non_orthogonality_line(line: &str) -> bool {
        line.contains("Mesh non-orthogonality Max:")
    }

    // Returns true if the line reports maximum skewness
    fn is_skewness_line(line: &str) -> bool {
        line.contains("Max skewness =")
    }

    // Returns true if cell volumes passed validation without negative cells
    fn is_cell_volumes_ok_line(line: &str) -> bool {
        line.contains("Cell volumes OK.")
    }

    // Returns true if the line reports negative volume cells
    fn is_negative_volume_line(line: &str) -> bool {
        line.contains("Number of negative volume cells:")
    }

    // Returns true if checkMesh reports the number of failed checks
    fn is_failed_checks_line(line: &str) -> bool {
        line.starts_with("Failed ")
            && (line.ends_with(" mesh checks.") || line.ends_with(" mesh check."))
    }

    // Returns true if checkMesh reports the mesh passed all checks
    fn is_mesh_ok_line(line: &str) -> bool {
        line.starts_with("Mesh OK.")
    }

    // Classifies a log line and dispatches it to the appropriate parser
    fn handle_line(&mut self, current_line: &str) {
        let trimmed_line = current_line.trim();
        if trimmed_line.is_empty() {
            return;
        }

        if Self::is_non_orthogonality_line(trimmed_line) {
            self.parse_non_orthogonality(trimmed_line);
        } else if Self::is_skewness_line(trimmed_line) {
            self.parse_skewness(trimmed_line);
        } else if Self::is_cell_volumes_ok_line(trimmed_line) {
            self.negative_volume_cells = Some(0)
        } else if Self::is_negative_volume_line(trimmed_line) {
            self.parse_negative_volume_cells(trimmed_line);
        } else if Self::is_failed_checks_line(trimmed_line) {
            self.parse_failed_checks(trimmed_line);
        } else if Self::is_mesh_ok_line(trimmed_line) {
            self.openfoam_result_is_ok = Some(true);
            self.failed_checks = Some(0);
        }
    }

    // Reads the checkmesh log from a reader and returns a CheckMeshReport
    pub fn read_checkmesh_log<R: BufRead>(reader: R) -> io::Result<CheckMeshReport> {
        let mut report = CheckMeshReport::default();

        for line in reader.lines() {
            let line = line?;
            report.handle_line(&line);
        }

        Ok(report)
    }

    // Reads the checkmesh log from the path and returns a CheckMeshReport
    pub fn get_checkmesh_log_information(path: &Path) -> io::Result<CheckMeshReport> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);

        Self::read_checkmesh_log(reader)
    }

    pub fn determine_status(&self) -> CheckMeshStatus {
        if !self.get_missing_metrics().is_empty() {
            return CheckMeshStatus::IncompleteLog;
        }

        if self.has_missing_metrics() {
            return CheckMeshStatus::IncompleteLog;
        }

        match self.openfoam_result_is_ok {
            Some(true) => CheckMeshStatus::Accepted,
            Some(false) => CheckMeshStatus::Rejected,
            None => CheckMeshStatus::IncompleteLog,
        }
    }

    // Returns a vec with the missing metrics in the log
    pub fn get_missing_metrics(&self) -> Vec<MissingMetric> {
        let mut missing = Vec::new();

        if self.max_non_orthogonality.is_none() {
            missing.push(MissingMetric::MaxNonOrthogonality);
        }
        if self.max_skewness.is_none() {
            missing.push(MissingMetric::MaxSkewness);
        }
        if self.negative_volume_cells.is_none() {
            missing.push(MissingMetric::NegativeVolumeCells);
        }
        if self.openfoam_result_is_ok.is_none() {
            missing.push(MissingMetric::OpenFoamVerdict);
        }

        missing
    }
    
    // Returns true if the report has missing metricss
    pub fn has_missing_metrics(&self) -> bool {
        !self.get_missing_metrics().is_empty()
    }

    // Returns the max non orthogonality in the report
    pub fn get_max_non_orthogonality(&self) -> Option<f64> {
        self.max_non_orthogonality
    }

    // Returns the max skewness in the report
    pub fn get_max_skewness(&self) -> Option<f64> {
        self.max_skewness
    }

    // Returns the negative volume cells in the report
    pub fn get_negative_volume_cells(&self) -> Option<usize> {
        self.negative_volume_cells
    }

    // Returns the number of failed checks
    pub fn get_failed_checks(&self) -> Option<usize> {
        self.failed_checks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_parser_ignores_invalid_lines() -> io::Result<()> {
        let text = "Build : 14-abcdef\nExec  : checkMesh\naaaaaaaaaaaaaaaaaaaaaaa";
        let reader = Cursor::new(text);

        let report = CheckMeshReport::read_checkmesh_log(reader)?;

        assert!(report.get_max_non_orthogonality().is_none());
        assert!(report.get_max_skewness().is_none());
        assert!(report.get_negative_volume_cells().is_none());
        assert!(report.get_failed_checks().is_none());
        Ok(())
    }

    #[test]
    fn test_parse_non_orthogonality() -> io::Result<()> {
        let text = "    Mesh non-orthogonality Max: 65.1234 average: 12.3456";
        let reader = Cursor::new(text);

        let report = CheckMeshReport::read_checkmesh_log(reader)?;

        assert_eq!(report.get_max_non_orthogonality(), Some(65.1234));
        Ok(())
    }

    #[test]
    fn test_parse_skewness_ok() -> io::Result<()> {
        let text_ok = "    Max skewness = 0.45123 OK.";

        let report_ok = CheckMeshReport::read_checkmesh_log(Cursor::new(text_ok))?;

        assert_eq!(report_ok.get_max_skewness(), Some(0.45123));

        Ok(())
    }

    #[test]
    fn test_parse_skewness_failed() -> io::Result<()> {
        let text_fail = " ***Max skewness = 4.5123, 12 highly skew faces detected";

        let report_fail = CheckMeshReport::read_checkmesh_log(Cursor::new(text_fail))?;

        assert_eq!(report_fail.get_max_skewness(), Some(4.5123));
        Ok(())
    }

    #[test]
    fn test_parse_negative_volume_cells_ok() -> io::Result<()> {
        let text_ok = "    Cell volumes OK.";

        let report_ok = CheckMeshReport::read_checkmesh_log(Cursor::new(text_ok))?;

        assert_eq!(report_ok.get_negative_volume_cells(), Some(0));
        Ok(())
    }

    #[test]
    fn test_parse_negative_volume_cells() -> io::Result<()> {
        let text_fail = " ***Number of negative volume cells: 3";

        let report_fail = CheckMeshReport::read_checkmesh_log(Cursor::new(text_fail))?;

        assert_eq!(report_fail.get_negative_volume_cells(), Some(3));
        Ok(())
    }

    #[test]
    fn test_truncated_log_does_not_default_to_zero() -> io::Result<()> {
        let text = "    Mesh non-orthogonality Max: 42.0 average: 10.0\n";
        let report = CheckMeshReport::read_checkmesh_log(Cursor::new(text))?;

        assert_eq!(report.get_max_non_orthogonality(), Some(42.0));
        assert!(report.get_max_skewness().is_none());
        assert!(report.get_negative_volume_cells().is_none());
        assert!(report.get_failed_checks().is_none());
        assert_eq!(report.determine_status(), CheckMeshStatus::IncompleteLog);
        assert_eq!(report.get_missing_metrics().len(), 3);
        Ok(())
    }

    #[test]
    fn test_parse_all_information_accepted() -> io::Result<()> {
        let accepted_log = r#"
            Checking geometry...
                Overall domain bounding box (0 0 0) (1 1 1)
                Mesh non-orthogonality Max: 38.5 average: 8.2
                Max skewness = 0.31 OK.
                Cell volumes OK.
            Mesh OK.
            End
        "#;
        let report = CheckMeshReport::read_checkmesh_log(Cursor::new(accepted_log))?;

        assert_eq!(report.get_max_non_orthogonality(), Some(38.5));
        assert_eq!(report.get_max_skewness(), Some(0.31));
        assert_eq!(report.get_negative_volume_cells(), Some(0));
        assert_eq!(report.get_failed_checks(), Some(0));
        assert_eq!(report.determine_status(), CheckMeshStatus::Accepted);
        Ok(())
    }

    #[test]
    fn test_parse_all_information_rejected() -> io::Result<()> {
        let rejected_log = r#"
            ***Mesh non-orthogonality Max: 78.4 average: 15.1
            ***Max skewness = 5.12, 4 highly skew faces detected
            ***Number of negative volume cells: 2
            Failed 3 mesh checks.
            End
        "#;

        let report = CheckMeshReport::read_checkmesh_log(Cursor::new(rejected_log))?;

        assert_eq!(report.get_max_non_orthogonality(), Some(78.4));
        assert_eq!(report.get_max_skewness(), Some(5.12));
        assert_eq!(report.get_negative_volume_cells(), Some(2));
        assert_eq!(report.get_failed_checks(), Some(3));
        assert_eq!(report.determine_status(), CheckMeshStatus::Rejected);

        Ok(())
    }

    #[test]
    fn test_parse_incomplete_log_and_find_missing_metrics() -> io::Result<()> {
        let text = "    Mesh non-orthogonality Max: 42.0 average: 10.0\n";
        let report = CheckMeshReport::read_checkmesh_log(Cursor::new(text))?;

        let missing_metrics = report.get_missing_metrics();

        assert!(missing_metrics.contains(&MissingMetric::MaxSkewness));
        assert!(missing_metrics.contains(&MissingMetric::NegativeVolumeCells));
        assert!(missing_metrics.contains(&MissingMetric::OpenFoamVerdict));
        assert!(!missing_metrics.contains(&MissingMetric::MaxNonOrthogonality));

        assert_eq!(report.determine_status(), CheckMeshStatus::IncompleteLog);

        Ok(())
    }
}
