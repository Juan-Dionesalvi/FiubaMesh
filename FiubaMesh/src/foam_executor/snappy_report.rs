use crate::foam_executor::PatchLayers;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Lines};
use std::path::Path;

// Contains the information from the snappy log
#[derive(Debug, Default)]
pub struct SnappyReport {
    finished_ok: Option<bool>,
    illegal_faces: Option<u64>,
    total_time: Option<f64>,
    layers_report: Option<Vec<PatchLayers>>,
}

impl SnappyReport {
    // Parses a row from the layers table and returns a "PatchLayers"
    // Returns None if the line is missing information
    fn parse_layer_row(line: &str) -> Option<PatchLayers> {
        let vec_line: Vec<&str> = line.split_whitespace().collect();
        if vec_line.len() != 5 {
            return None;
        }
        Some(PatchLayers::new(
            vec_line[0].to_string(),
            vec_line[1].parse().ok()?,
            vec_line[2].parse().ok()?,
            vec_line[3].parse().ok()?,
            vec_line[4].parse().ok()?,
        ))
    }

    // Parses the information from the layers table in the log
    // Stores the information in the field 'layers_report'
    fn read_layers_table<R: BufRead>(&mut self, lines: &mut Lines<R>) -> io::Result<()> {
        for line in lines.by_ref() {
            if line?.trim_start().starts_with("---") {
                break;
            }
        }

        let mut rows = Vec::new();
        for line in lines.by_ref() {
            match Self::parse_layer_row(&line?) {
                Some(row) => rows.push(row),
                None => break,
            }
        }

        if !rows.is_empty() {
            self.layers_report = Some(rows);
        }

        Ok(())
    }

    // Parses the total execution time
    // Stores the information in the field 'total_time'
    fn parse_total_time(&mut self, line: &str) {
        if let Some(time) = line.split_whitespace().nth(4).and_then(|s| s.parse().ok()) {
            self.total_time = Some(time);
        }
    }

    // Parses the number of illegal faces
    // Stores the number in the field 'illegal_faces'
    fn parse_illegal_faces(&mut self, line: &str) {
        if let Some(number_of_illegal_faces) =
            line.split_whitespace().nth(1).and_then(|s| s.parse().ok())
        {
            self.illegal_faces = Some(number_of_illegal_faces);
        }
    }

    // Returns true if the line confirms that meshing finished without errors
    fn is_finished_without_errors_line(line: &str) -> bool {
        line.starts_with("Finished meshing without any errors")
    }

    // Returns true if the line is the header of the layers table
    fn is_layer_header(line: &str) -> bool {
        let vec_line: Vec<&str> = line.split_whitespace().collect();
        vec_line.first() == Some(&"patch")
            && vec_line.contains(&"faces")
            && vec_line.contains(&"layers")
    }

    // Returns true if the line reports the total meshing duration
    fn is_total_time_line(line: &str) -> bool {
        line.starts_with("Finished meshing in =")
    }

    // Returns true if the line reports the count of illegal faces
    fn is_illegal_faces_line(line: &str) -> bool {
        line.starts_with("Detected") && line.contains("illegal faces")
    }

    // Classificates a log line and dispatches it to the appropiate parser
    fn handle_line<R: BufRead>(
        &mut self,
        current_line: &str,
        lines: &mut Lines<R>,
    ) -> io::Result<()> {
        let trimmed_line = current_line.trim();

        if Self::is_finished_without_errors_line(trimmed_line) {
            self.finished_ok = Some(true);
        } else if Self::is_total_time_line(trimmed_line) {
            self.parse_total_time(trimmed_line);
        } else if Self::is_illegal_faces_line(trimmed_line) {
            self.parse_illegal_faces(trimmed_line);
        } else if Self::is_layer_header(trimmed_line) {
            self.read_layers_table(lines)?;
        }

        Ok(())
    }

    // Processes a buffer reader line by line and buids a 'SnappyReport'
    pub fn read_snappy_log<R: BufRead>(reader: R) -> io::Result<SnappyReport> {
        let mut snappy_report = SnappyReport::default();
        let mut lines = reader.lines();

        while let Some(line) = lines.next() {
            let line = line?;
            snappy_report.handle_line(&line, &mut lines)?;
        }

        if snappy_report.finished_ok.is_none() {
            snappy_report.finished_ok = Some(false);
        }
        Ok(snappy_report)
    }

    /// Opens the log file at the given path and returns the parsed 'SnappyReport'
    pub fn get_log_information(path: &Path) -> io::Result<SnappyReport> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        let snappy_report = Self::read_snappy_log(reader)?;
        Ok(snappy_report)
    }

    // returns true if the snappy hex mesh process finished correctly
    // if there is no information in the log it returns None
    pub fn get_finished_ok(&self) -> Option<bool> {
        self.finished_ok
    }

    // Returns the number of illegal faces
    pub fn get_illegal_faces(&self) -> Option<u64> {
        self.illegal_faces
    }

    // Returns the total time of the process
    pub fn get_total_time(&self) -> Option<f64> {
        self.total_time
    }

    // Returns the information of the layers in each region
    pub fn get_layers_report(&self) -> Option<&Vec<PatchLayers>> {
        self.layers_report.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn test_parser_ignores_invalid_lines() -> io::Result<()> {
        let text = "aaaaaaaaaaaaaaaaaaaaaaa";

        let reader = Cursor::new(text);

        let report = SnappyReport::read_snappy_log(reader)?;

        assert!(report.illegal_faces.is_none());
        assert!(report.total_time.is_none());
        assert!(report.layers_report.is_none());
        Ok(())
    }

    #[test]
    fn test_parse_finishing_without_errors() -> io::Result<()> {
        let text = "Finished meshing without any errors";

        let reader = Cursor::new(text);

        let report = SnappyReport::read_snappy_log(reader)?;

        let finished_ok = report.get_finished_ok();

        assert_eq!(finished_ok, Some(true));
        Ok(())
    }

    #[test]
    fn test_parse_illegal_faces() -> io::Result<()> {
        let text = "Detected 10 illegal faces (concave, zero area or negative cell pyramid volume)";

        let reader = Cursor::new(text);

        let report = SnappyReport::read_snappy_log(reader)?;

        let illegal_faces = report.get_illegal_faces();

        assert_eq!(illegal_faces, Some(10));
        Ok(())
    }

    #[test]
    fn test_parse_total_time() -> io::Result<()> {
        let text = "Finished meshing in = 860.648 s";

        let reader = Cursor::new(text);

        let report = SnappyReport::read_snappy_log(reader)?;
        let total_time = report.get_total_time();
        assert_eq!(total_time, Some(860.648));
        Ok(())
    }

    fn assert_region0_information(patch_report: &PatchLayers) {
        assert_eq!(patch_report.get_patch_name(), "region0");
        assert_eq!(patch_report.get_total_faces(), 357813);
        assert_eq!(patch_report.get_total_layers(), 0.000347);
        assert_eq!(patch_report.get_thickness_m(), 5.02e-08);
        assert_eq!(patch_report.get_thickness_pct(), 0.0103);
    }

    fn assert_region1_information(patch_report: &PatchLayers) {
        assert_eq!(patch_report.get_patch_name(), "region1");
        assert_eq!(patch_report.get_total_faces(), 100000);
        assert_eq!(patch_report.get_total_layers(), 12.3);
        assert_eq!(patch_report.get_thickness_m(), 0.2);
        assert_eq!(patch_report.get_thickness_pct(), 99.2);
    }

    #[test]
    fn test_parse_layers() -> io::Result<()> {
        let text = r#"
            patch   faces    layers   overall thickness
                          [m]       [%]
            -----   -----    ------   ---       ---
            region0 357813   0.000347 5.02e-08  0.0103
            "#;

        let reader = Cursor::new(text);

        let report = SnappyReport::read_snappy_log(reader)?;

        if let Some(patches) = report.get_layers_report() {
            assert_region0_information(&patches[0]);
        } else {
            panic!("Debería haber devuelto un layer report válido");
        }

        Ok(())
    }

    #[test]
    fn test_parse_multiple_region_information() -> io::Result<()> {
        let text = r#"
            patch   faces    layers   overall thickness
                          [m]       [%]
            -----   -----    ------   ---       ---
            region0 357813   0.000347 5.02e-08  0.0103
            region1 100000   12.3     0.2       99.2    
            "#;

        let reader = Cursor::new(text);

        let report = SnappyReport::read_snappy_log(reader)?;

        if let Some(patches) = report.get_layers_report() {
            assert_region0_information(&patches[0]);

            assert_region1_information(&patches[1]);
        } else {
            panic!("Debería haber devuelto un layer report válido");
        }

        Ok(())
    }

    #[test]
    fn test_parse_all_information() -> io::Result<()> {
        let text = r#"
            Detected 0 illegal faces (concave, zero area or negative cell pyramid volume)
            
            patch   faces    layers   overall thickness
                                      [m]       [%]
            -----   -----    ------   ---       ---
            region0 357813   0.000347 5.02e-08  0.0103  
            
            Checking final mesh ...
            Finished meshing without any errors
            Finished meshing in = 860.648 s.
            End
            "#;

        let reader = Cursor::new(text);

        let report = SnappyReport::read_snappy_log(reader)?;

        let total_time = report.get_total_time();
        let illegal_faces = report.get_illegal_faces();
        let finished_ok = report.get_finished_ok();

        assert_eq!(total_time, Some(860.648));
        assert_eq!(illegal_faces, Some(0));
        assert_eq!(finished_ok, Some(true));
        if let Some(patches) = report.get_layers_report() {
            assert_region0_information(&patches[0]);
        } else {
            panic!("Debería haber devuelto un layer report válido");
        }
        Ok(())
    }
}
