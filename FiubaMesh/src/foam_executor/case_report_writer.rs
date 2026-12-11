use std::{
    fmt,
    fs::File,
    io::{self, BufWriter},
    path::Path,
};

use crate::foam_executor::{CheckMeshReport, CheckMeshStatus, MissingMetric, SnappyReport};
use std::io::Write;

// Writes the report information
pub struct CaseReportWriter;

impl CaseReportWriter {
    fn format_option<T: fmt::Display>(value: Option<T>, unit: &str) -> String {
        match value {
            Some(v) if unit.is_empty() => format!("{v}"),
            Some(v) => format!("{v} {unit}"),
            None => "No disponible".to_string(),
        }
    }

    fn write_status<W: Write>(writer: &mut W, checkmesh: &CheckMeshReport) -> io::Result<()> {
        match checkmesh.determine_status() {
            CheckMeshStatus::IncompleteLog => {
                writeln!(
                    writer,
                    "El estado del log es incompleto, no se puede determinar el resultado"
                )?;
            }
            CheckMeshStatus::Accepted => {
                writeln!(
                    writer,
                    "El checkmesh pasó todas las pruebas. La malla es aceptada"
                )?;
            }
            CheckMeshStatus::Rejected => {
                writeln!(writer, "El checkmesh rechaza el mallado.")?;
            }
        }
        Ok(())
    }

    fn write_max_non_ortho<W: Write>(
        writer: &mut W,
        checkmesh: &CheckMeshReport,
    ) -> io::Result<()> {
        writeln!(
            writer,
            "No-ortogonalidad máxima: {}",
            Self::format_option(checkmesh.get_max_non_orthogonality(), "")
        )?;
        Ok(())
    }

    fn write_max_skewness<W: Write>(writer: &mut W, checkmesh: &CheckMeshReport) -> io::Result<()> {
        writeln!(
            writer,
            "Skewness máxima: {}",
            Self::format_option(checkmesh.get_max_skewness(), "")
        )?;
        Ok(())
    }

    fn write_negative_volume_cells<W: Write>(
        writer: &mut W,
        checkmesh: &CheckMeshReport,
    ) -> io::Result<()> {
        writeln!(
            writer,
            "Celdas con volumen negativo: {}",
            Self::format_option(checkmesh.get_negative_volume_cells(), "")
        )?;
        Ok(())
    }

    fn write_failed_controls<W: Write>(
        writer: &mut W,
        checkmesh: &CheckMeshReport,
    ) -> io::Result<()> {
        writeln!(
            writer,
            "Controles fallidos: {}",
            Self::format_option(checkmesh.get_failed_checks(), "")
        )?;
        Ok(())
    }

    fn write_missing_metrics<W: Write>(
        writer: &mut W,
        checkmesh: &CheckMeshReport,
    ) -> io::Result<()> {
        let missing_metrics = checkmesh.get_missing_metrics();

        if missing_metrics.is_empty() {
            writeln!(
                writer,
                "Se encontraron todos los datos buscados en el checkmesh"
            )?;
        } else {
            writeln!(writer, "No se encontraron las siguiente métricas: ")?;
            for metric in &missing_metrics {
                match metric {
                    MissingMetric::MaxNonOrthogonality => {
                        writeln!(writer, " - Máxima no ortogonalidad")?;
                    }
                    MissingMetric::MaxSkewness => {
                        writeln!(writer, " - Máxima oblicuidad")?;
                    }
                    MissingMetric::NegativeVolumeCells => {
                        writeln!(writer, " - Celdas con volumen negativo")?;
                    }
                    MissingMetric::OpenFoamVerdict => {
                        writeln!(writer, " - El resultado determinado por checkmesh")?;
                    }
                }
            }
        }

        Ok(())
    }

    fn write_checkmesh_section<W: Write>(
        writer: &mut W,
        checkmesh: Option<&CheckMeshReport>,
    ) -> io::Result<()> {
        writeln!(writer, "\n=== RESULTADOS DE CHECKMESH ===")?;

        let Some(report) = checkmesh else {
            writeln!(
                writer,
                "Log de checkMesh: No disponible (falló la lectura o el archivo no existe)"
            )?;
            return Ok(());
        };

        Self::write_status(writer, report)?;
        Self::write_max_non_ortho(writer, report)?;
        Self::write_max_skewness(writer, report)?;
        Self::write_negative_volume_cells(writer, report)?;
        Self::write_failed_controls(writer, report)?;
        Self::write_missing_metrics(writer, report)?;
        Ok(())
    }

    fn format_finished_ok(status: Option<bool>) -> &'static str {
        match status {
            Some(true) => "Sí",
            Some(false) => "No",
            None => "No disponible",
        }
    }

    fn write_snappy_report_finished_ok<W: Write>(
        writer: &mut W,
        snappy: &SnappyReport,
    ) -> io::Result<()> {
        let finished_str = Self::format_finished_ok(snappy.get_finished_ok());

        writeln!(writer, "Finalizó sin errores: {finished_str}")?;
        Ok(())
    }

    fn write_illegal_faces<W: Write>(writer: &mut W, snappy: &SnappyReport) -> io::Result<()> {
        writeln!(
            writer,
            "Caras ilegales detectadas: {}",
            Self::format_option(snappy.get_illegal_faces(), "")
        )?;
        Ok(())
    }

    fn write_total_time<W: Write>(writer: &mut W, snappy: &SnappyReport) -> io::Result<()> {
        writeln!(
            writer,
            "Tiempo total de mallado: {}",
            Self::format_option(snappy.get_total_time(), "s")
        )?;
        Ok(())
    }

    fn write_layer_summary<W: Write>(writer: &mut W, snappy: &SnappyReport) -> io::Result<()> {
        writeln!(writer, "\n=== RESUMEN DE CAPAS ===")?;
        match snappy.get_layers_report() {
            Some(patches) if !patches.is_empty() => {
                for patch in patches {
                    writeln!(
                        writer,
                        "  - Patch: {} | Caras: {} | Capas: {} | Espesor: {} m ({}%)",
                        patch.get_patch_name(),
                        patch.get_total_faces(),
                        patch.get_total_layers(),
                        patch.get_thickness_m(),
                        patch.get_thickness_pct(),
                    )?;
                }
            }
            _ => writeln!(writer, "No disponible")?,
        }
        Ok(())
    }

    fn write_snappy_section<W: Write>(
        writer: &mut W,
        snappy: Option<&SnappyReport>,
    ) -> io::Result<()> {
        writeln!(writer, "=== RESULTADOS DE SNAPPYHEXMESH ===")?;

        let Some(report) = snappy else {
            writeln!(
                writer,
                "Log de snappyHexMesh: No disponible (falló la lectura o el archivo no existe)"
            )?;
            return Ok(());
        };

        Self::write_snappy_report_finished_ok(writer, report)?;
        Self::write_illegal_faces(writer, report)?;
        Self::write_total_time(writer, report)?;
        Self::write_layer_summary(writer, report)?;
        Ok(())
    }

    fn write_header<W: Write>(writer: &mut W) -> io::Result<()> {
        writeln!(writer, "==================================================")?;
        writeln!(writer, "    REPORTE DE DIAGNÓSTICO DE MALLA - FIUBAMESH")?;
        writeln!(writer, "==================================================")?;

        Ok(())
    }

    fn write_directory_path<W: Write>(writer: &mut W, case_dir: &Path) -> io::Result<()> {
        writeln!(
            writer,
            "La malla se encuentra en la carpeta: {:?}",
            case_dir
        )?;
        Ok(())
    }

    fn write_footer<W: Write>(writer: &mut W) -> io::Result<()> {
        writeln!(writer, "==================================================")?;
        Ok(())
    }

    // Writes the information of the SnappyReport and CheckMeshReport in a the writer
    pub fn report_content<W: Write>(
        case_dir: &Path,
        writer: &mut W,
        snappy: Option<&SnappyReport>,
        checkmesh: Option<&CheckMeshReport>,
    ) -> io::Result<()> {
        Self::write_header(writer)?;
        Self::write_directory_path(writer, case_dir)?;
        Self::write_snappy_section(writer, snappy)?;
        Self::write_checkmesh_section(writer, checkmesh)?;
        Self::write_footer(writer)?;
        Ok(())
    }

    // Writes the information of the SnappyReport and CheckMeshReport in a new file in the case_dir
    pub fn write_to_case_dir(
        case_dir: &Path,
        snappy: Option<&SnappyReport>,
        checkmesh: Option<&CheckMeshReport>,
    ) -> io::Result<()> {
        let report_path = case_dir.join("reporte_malla.txt");
        let file = File::create(&report_path)?;
        let mut writer = BufWriter::new(file);
        Self::report_content(case_dir, &mut writer, snappy, checkmesh)?;
        writer.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Cursor, path::PathBuf};

    fn render_to_string(
        snappy: Option<&SnappyReport>,
        checkmesh: Option<&CheckMeshReport>,
    ) -> io::Result<String> {
        let mut buffer = Vec::new();
        let case_dir = "carpeta_de_prueba";
        CaseReportWriter::report_content(Path::new(case_dir), &mut buffer, snappy, checkmesh)?;
        Ok(String::from_utf8(buffer).expect("El reporte debe ser UTF-8 válido"))
    }

    #[test]
    fn test_both_reports_none() -> io::Result<()> {
        let output = render_to_string(None, None)?;

        assert!(output.contains("REPORTE DE DIAGNÓSTICO DE MALLA - FIUBAMESH"));
        assert!(output.contains(
            "Log de snappyHexMesh: No disponible (falló la lectura o el archivo no existe)"
        ));
        assert!(
            output.contains(
                "Log de checkMesh: No disponible (falló la lectura o el archivo no existe)"
            )
        );
        Ok(())
    }

    #[test]
    fn test_full_valid_reports_accepted_mesh() -> io::Result<()> {
        let snappy_log = r#"
            Detected 0 illegal faces (concave, zero area or negative cell pyramid volume)
            patch   faces    layers   overall thickness
                                      [m]       [%]
            -----   -----    ------   ---       ---
            wall    12000    3        0.0015    98.5

            Finished meshing without any errors
            Finished meshing in = 45.2 s.
        "#;
        let checkmesh_log = r#"
            Mesh non-orthogonality Max: 38.5 average: 8.2
            Max skewness = 0.31 OK.
            Cell volumes OK.
            Mesh OK.
        "#;

        let snappy = SnappyReport::read_snappy_log(Cursor::new(snappy_log))?;
        let checkmesh = CheckMeshReport::read_checkmesh_log(Cursor::new(checkmesh_log))?;

        let output = render_to_string(Some(&snappy), Some(&checkmesh))?;

        assert!(output.contains(r#"La malla se encuentra en la carpeta: "carpeta_de_prueba""#));
        assert!(output.contains("Finalizó sin errores: Sí"));
        assert!(output.contains("Caras ilegales detectadas: 0"));
        assert!(output.contains("Tiempo total de mallado: 45.2 s"));
        assert!(
            output.contains("Patch: wall | Caras: 12000 | Capas: 3 | Espesor: 0.0015 m (98.5%)")
        );

        assert!(output.contains("El checkmesh pasó todas las pruebas. La malla es aceptada"));
        assert!(output.contains("No-ortogonalidad máxima: 38.5"));
        assert!(output.contains("Skewness máxima: 0.31"));
        assert!(output.contains("Celdas con volumen negativo: 0"));
        assert!(output.contains("Controles fallidos: 0"));
        assert!(output.contains("Se encontraron todos los datos buscados en el checkmesh"));
        Ok(())
    }

    #[test]
    fn test_rejected_mesh_report() -> io::Result<()> {
        let checkmesh_log = r#"
            ***Mesh non-orthogonality Max: 79.4 average: 16.0
            ***Max skewness = 4.85, 10 highly skew faces detected
            ***Number of negative volume cells: 2
            Failed 3 mesh checks.
        "#;

        let checkmesh = CheckMeshReport::read_checkmesh_log(Cursor::new(checkmesh_log))?;
        let output = render_to_string(None, Some(&checkmesh))?;

        assert!(output.contains("El checkmesh rechaza el mallado."));
        assert!(output.contains("No-ortogonalidad máxima: 79.4"));
        assert!(output.contains("Skewness máxima: 4.85"));
        assert!(output.contains("Celdas con volumen negativo: 2"));
        assert!(output.contains("Controles fallidos: 3"));
        assert!(output.contains("Se encontraron todos los datos buscados en el checkmesh"));
        Ok(())
    }

    #[test]
    fn test_incomplete_and_truncated_logs_show_missing_metrics() -> io::Result<()> {
        let snappy_log =
            "Detected 5 illegal faces (concave, zero area or negative cell pyramid volume)\n";
        let checkmesh_log = "Mesh non-orthogonality Max: 52.1 average: 11.4\n";

        let snappy = SnappyReport::read_snappy_log(Cursor::new(snappy_log))?;
        let checkmesh = CheckMeshReport::read_checkmesh_log(Cursor::new(checkmesh_log))?;

        let output = render_to_string(Some(&snappy), Some(&checkmesh))?;

        assert!(output.contains("Finalizó sin errores: No"));
        assert!(output.contains("Caras ilegales detectadas: 5"));
        assert!(output.contains("Tiempo total de mallado: No disponible"));
        assert!(output.contains("=== RESUMEN DE CAPAS ===\nNo disponible"));

        assert!(
            output.contains("El estado del log es incompleto, no se puede determinar el resultado")
        );
        assert!(output.contains("No-ortogonalidad máxima: 52.1"));
        assert!(output.contains("Skewness máxima: No disponible"));
        assert!(output.contains("Celdas con volumen negativo: No disponible"));
        assert!(output.contains("Controles fallidos: No disponible"));
        assert!(output.contains(" - Máxima oblicuidad"));
        assert!(output.contains(" - Celdas con volumen negativo"));
        assert!(output.contains(" - El resultado determinado por checkmesh"));
        assert!(!output.contains(" - Máxima no ortogonalidad"));
        Ok(())
    }

    #[test]
    fn test_write_to_case_dir_propagates_io_error() {
        let invalid_dir = Path::new("/ruta/inexistente/fiubamesh_test_error");
        let result = CaseReportWriter::write_to_case_dir(invalid_dir, None, None);

        assert!(result.is_err());
    }

    struct TempCaseDir(PathBuf);

    impl TempCaseDir {
        fn new(name: &str) -> io::Result<Self> {
            let path = std::env::temp_dir().join(name);
            fs::create_dir_all(&path)?;
            Ok(Self(path))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempCaseDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_integration_read_logs_and_write_report_accepted() -> io::Result<()> {
        let temp_dir = TempCaseDir::new("accepted")?;
        let case_dir = temp_dir.path();

        let snappy_log_path = case_dir.join("log.snappyHexMesh");
        let checkmesh_log_path = case_dir.join("log.checkMesh");

        let snappy_content = r#"
            Detected 0 illegal faces (concave, zero area or negative cell pyramid volume)

            patch   faces    layers   overall thickness
                                      [m]       [%]
            -----   -----    ------   ---       ---
            wall    12000    3        0.0015    98.5
            inlet   5000     2.5      0.002     95.0

            Finished meshing without any errors
            Finished meshing in = 45.2 s.
        "#;

        let checkmesh_content = r#"
            Checking geometry...
                Mesh non-orthogonality Max: 38.5 average: 8.2
                Max skewness = 0.31 OK.
                Cell volumes OK.
            Mesh OK.
            End
        "#;

        fs::write(&snappy_log_path, snappy_content)?;
        fs::write(&checkmesh_log_path, checkmesh_content)?;

        let snappy_report = SnappyReport::get_log_information(&snappy_log_path)?;
        let checkmesh_report = CheckMeshReport::get_checkmesh_log_information(&checkmesh_log_path)?;

        assert_eq!(snappy_report.get_finished_ok(), Some(true));
        assert_eq!(
            checkmesh_report.determine_status(),
            CheckMeshStatus::Accepted
        );

        CaseReportWriter::write_to_case_dir(
            case_dir,
            Some(&snappy_report),
            Some(&checkmesh_report),
        )?;

        let report_path = case_dir.join("reporte_malla.txt");
        assert!(report_path.exists());

        let report_content = fs::read_to_string(&report_path)?;

        assert!(report_content.contains("REPORTE DE DIAGNÓSTICO DE MALLA - FIUBAMESH"));
        assert!(report_content.contains(&format!(
            "La malla se encuentra en la carpeta: {:?}",
            case_dir
        )));

        assert!(report_content.contains("Finalizó sin errores: Sí"));
        assert!(report_content.contains("Caras ilegales detectadas: 0"));
        assert!(report_content.contains("Tiempo total de mallado: 45.2 s"));
        assert!(
            report_content
                .contains("Patch: wall | Caras: 12000 | Capas: 3 | Espesor: 0.0015 m (98.5%)")
        );
        assert!(
            report_content
                .contains("Patch: inlet | Caras: 5000 | Capas: 2.5 | Espesor: 0.002 m (95%)")
        );
        assert!(
            report_content.contains("El checkmesh pasó todas las pruebas. La malla es aceptada")
        );
        assert!(report_content.contains("No-ortogonalidad máxima: 38.5"));
        assert!(report_content.contains("Skewness máxima: 0.31"));
        assert!(report_content.contains("Celdas con volumen negativo: 0"));
        assert!(report_content.contains("Controles fallidos: 0"));
        assert!(report_content.contains("Se encontraron todos los datos buscados en el checkmesh"));

        Ok(())
    }
}
