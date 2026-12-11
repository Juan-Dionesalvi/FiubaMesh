use crate::surface_parser::{
    LoadReport, MeshError, OrientationCorrector, Point, RawStl, SurfaceMesh, Topology, Welder,
};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Esta estructura es utilizada para parsear el archivo.
/// No tiene atributos.
pub struct StlParser;

impl StlParser {
    /// Strips the leading keyword from the line if present, returning the remainder.
    fn strip_keyword<'a>(line: &'a str, key_word: &str) -> Option<&'a str> {
        let head = line.get(..key_word.len())?;
        if head.eq_ignore_ascii_case(key_word) {
            let rest = &line[key_word.len()..];

            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                Some(rest)
            } else {
                None
            }
        } else {
            None
        }
    }

    /// Parses three whitespace-separated coordinates and returns a 'Point'
    /// if all values are valid finite numbers.
    fn parse_finite_coords(rest_of_line: &str) -> Option<Point> {
        let mut parts = rest_of_line.split_whitespace();
        let x: f64 = parts.next()?.parse().ok()?;
        let y: f64 = parts.next()?.parse().ok()?;
        let z: f64 = parts.next()?.parse().ok()?;
        if x.is_finite() && y.is_finite() && z.is_finite() {
            Some(Point::new(x, y, z))
        } else {
            None
        }
    }

    /// Handles the start of an STL region
    fn read_region_start(
        raw: &mut RawStl,
        rest_of_line: &str,
        region_name: &mut String,
        start_triangle: &mut usize,
    ) {
        *region_name = rest_of_line.trim().to_string();
        *start_triangle = raw.points.len() / 3;
    }

    /// Handles the end of an STL region
    /// stores the region in 'RawStl'
    fn read_region_end(
        raw: &mut RawStl,
        region_name: &str,
        start_triangle: usize,
    ) -> Result<(), MeshError> {
        if !raw.points.len().is_multiple_of(3) {
            return Err(MeshError::ParseError(
                "La cantidad de vertices en una region no es múltiplo de 3".to_string(),
            ));
        }
        let number_of_triangles = raw.points.len() / 3 - start_triangle;
        let region_name = if region_name.is_empty() {
            format!("region{}", raw.regions.len())
        } else {
            region_name.to_string()
        };
        raw.regions.push((region_name, number_of_triangles));
        Ok(())
    }

    /// Parses a vertex line and appends the resulting 'Point' to the 'RawStl' structure.
    fn read_vertex(
        raw: &mut RawStl,
        rest_of_line: &str,
        trimmed_line: &str,
    ) -> Result<(), MeshError> {
        let point = Self::parse_finite_coords(rest_of_line).ok_or_else(|| {
            MeshError::ParseError(format!(
                "Línea de vértice mal formada o no finita: '{}",
                trimmed_line
            ))
        })?;
        raw.points.push(point);
        Ok(())
    }

    /// Dispatches an ASCII STL line to the appropriate parser based on its leading keyword
    fn handle_line(
        raw: &mut RawStl,
        trimmed_line: &str,
        region_name: &mut String,
        start_triangle: &mut usize,
    ) -> Result<(), MeshError> {
        if let Some(rest) = Self::strip_keyword(trimmed_line, "vertex") {
            Self::read_vertex(raw, rest, trimmed_line)?;
        } else if Self::strip_keyword(trimmed_line, "endsolid").is_some() {
            Self::read_region_end(raw, region_name, *start_triangle)?;
        } else if let Some(rest) = Self::strip_keyword(trimmed_line, "solid") {
            Self::read_region_start(raw, rest, region_name, start_triangle);
        }
        Ok(())
    }

    /// Reads and parses an ASCII STL stream line by line into a 'RawStl' structure
    fn read_ascii_stl<R: BufRead>(reader: R) -> Result<RawStl, MeshError> {
        let mut raw = RawStl::new();
        let mut name = String::new();
        let mut start_triangle: usize = 0;

        for line_result in reader.lines() {
            let line = line_result?;
            let trimmed_line = line.trim();

            Self::handle_line(&mut raw, trimmed_line, &mut name, &mut start_triangle)?;
        }

        Ok(raw)
    }

    /// Parses a point from a 12-byte slice starting at 'offset'
    fn parse_point_from_slice(buf: &[u8], offset: usize) -> Result<Point, MeshError> {
        let slice = buf.get(offset..offset + 12).ok_or_else(|| {
            MeshError::ParseError("Buffer incompleto: se esperaba leer 12 bytes".to_string())
        })?;

        let mut x_bytes = [0u8; 4];
        let mut y_bytes = [0u8; 4];
        let mut z_bytes = [0u8; 4];

        x_bytes.copy_from_slice(&slice[0..4]);
        y_bytes.copy_from_slice(&slice[4..8]);
        z_bytes.copy_from_slice(&slice[8..12]);

        let x = f32::from_le_bytes(x_bytes) as f64;
        let y = f32::from_le_bytes(y_bytes) as f64;
        let z = f32::from_le_bytes(z_bytes) as f64;

        if x.is_finite() && y.is_finite() && z.is_finite() {
            Ok(Point::new(x, y, z))
        } else {
            Err(MeshError::ParseError(
                "Coordenada no finita (NaN o Infinito) detectada en STL binario".to_string(),
            ))
        }
    }

    // Reads the specified number triangle records from a binary STL stream
    /// into a 'RawStl' structure.
    fn read_binary_stl<R: Read>(reader: &mut R, num_triangles: usize) -> Result<RawStl, MeshError> {
        let mut raw = RawStl::new();

        let mut tri_buffer: [u8; 50] = [0; 50];

        for _ in 0..num_triangles {
            reader.read_exact(&mut tri_buffer)?;

            let p1 = Self::parse_point_from_slice(&tri_buffer, 12)?;
            let p2 = Self::parse_point_from_slice(&tri_buffer, 24)?;
            let p3 = Self::parse_point_from_slice(&tri_buffer, 36)?;

            raw.points.push(p1);
            raw.points.push(p2);
            raw.points.push(p3);
        }

        raw.regions.push(("region0".to_string(), num_triangles));
        Ok(raw)
    }

    /// Detects whether the STL stream is binary or ASCII based on file size and header metadata,
    /// and parses it into a 'RawStl'.
    fn read_raw_from_reader<R: Read + Seek>(reader: &mut R) -> Result<RawStl, MeshError> {
        let total_file_len = reader.seek(SeekFrom::End(0))?;

        if total_file_len >= 84 {
            reader.seek(SeekFrom::Start(0))?;

            let mut header: [u8; 80] = [0; 80];
            reader.read_exact(&mut header)?;

            let mut tri_count: [u8; 4] = [0; 4];
            reader.read_exact(&mut tri_count)?;

            let num_triangles = u32::from_le_bytes(tri_count) as usize;

            let expected_file_len = 84 + (num_triangles as u64) * 50;
            if total_file_len == expected_file_len {
                return Self::read_binary_stl(reader, num_triangles);
            }
        }

        reader.seek(SeekFrom::Start(0))?;
        let buf_reader = BufReader::new(reader);
        Self::read_ascii_stl(buf_reader)
    }

    /// Opens the STL file at the given path and parses its contents into a 'RawStl'
    fn read_raw(path: &Path) -> Result<RawStl, MeshError> {
        let mut file = File::open(path)?;

        Self::read_raw_from_reader(&mut file)
    }

    pub fn load_stl(
        path: &Path,
        tolerance: Option<f64>,
    ) -> Result<(SurfaceMesh, Topology, LoadReport), MeshError> {
        let raw = Self::read_raw(path)?;
        let mut load_report = LoadReport::new();
        let mut mesh;
        match tolerance {
            Some(val) => mesh = Welder::weld(&raw, val, &mut load_report)?,
            None => mesh = Welder::weld(&raw, raw.default_tolerance(), &mut load_report)?,
        };
        let topology = Topology::new(&mesh);
        OrientationCorrector::correct_orientation(&mut mesh, &topology, &mut load_report);
        Ok((mesh, topology, load_report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_strip_keyword_ignores_case_and_returns_the_rest() {
        assert_eq!(
            StlParser::strip_keyword("vertex 1 2 3", "vertex"),
            Some(" 1 2 3")
        );
        assert_eq!(
            StlParser::strip_keyword("VERTEX 1 2 3", "vertex"),
            Some(" 1 2 3")
        );
        assert_eq!(StlParser::strip_keyword("solid", "solid"), Some(""));
    }

    #[test]
    fn test_strip_keyword_requires_word_boundary() {
        assert_eq!(StlParser::strip_keyword("solidarity", "solid"), None);
        assert_eq!(StlParser::strip_keyword("vertex_normal", "vertex"), None);
    }

    #[test]
    fn test_strip_keyword_returns_none_when_it_does_not_match() {
        assert_eq!(StlParser::strip_keyword("endsolid x", "solid"), None);
        assert_eq!(StlParser::strip_keyword("vert", "vertex"), None);
        assert_eq!(StlParser::strip_keyword("", "vertex"), None);
    }

    #[test]
    fn test_parse_finite_coords_accepts_valid_numbers() {
        assert_eq!(
            StlParser::parse_finite_coords(" 1 2 3"),
            Some(Point::new(1.0, 2.0, 3.0))
        );
        assert_eq!(
            StlParser::parse_finite_coords("1e-3 -2.5E2 0"),
            Some(Point::new(1e-3, -250.0, 0.0))
        );
    }

    #[test]
    fn test_parse_finite_coords_rejects_malformed_or_non_finite_values() {
        assert_eq!(StlParser::parse_finite_coords("1 2"), None);
        assert_eq!(StlParser::parse_finite_coords("1 dos 3"), None);
        assert_eq!(StlParser::parse_finite_coords("nan 0 0"), None);
        assert_eq!(StlParser::parse_finite_coords("0 inf 0"), None);
        assert_eq!(StlParser::parse_finite_coords("0 0 -infinity"), None);
        assert_eq!(StlParser::parse_finite_coords("1e999 0 0"), None);
    }

    #[test]
    fn test_parse_valid_ascii_stl_single_region() -> Result<(), MeshError> {
        let stl_data = r#"
            solid cube_face
                facet normal 0 0 1
                    outer loop
                        vertex 0.0 0.0 0.0
                        vertex 1.0 0.0 0.0
                        vertex 0.0 1.0 0.0
                    endloop
                endfacet
            endsolid cube_face
        "#;

        let mut reader = Cursor::new(stl_data);

        let raw = StlParser::read_raw_from_reader(&mut reader)?;

        assert_eq!(raw.points.len(), 3);
        assert_eq!(raw.regions.len(), 1);
        assert_eq!(raw.regions[0].0, "cube_face");
        assert_eq!(raw.regions[0].1, 1);
        Ok(())
    }

    #[test]
    fn test_parse_multiple_regions() -> Result<(), MeshError> {
        let stl_data = r#"
            solid inlet
                facet normal 1 0 0
                    outer loop
                        vertex 0.0 0.0 0.0
                        vertex 0.0 1.0 0.0
                        vertex 0.0 0.0 1.0
                    endloop
                endfacet
            endsolid inlet
            solid outlet
                facet normal -1 0 0
                    outer loop
                        vertex 10.0 0.0 0.0
                        vertex 10.0 1.0 0.0
                        vertex 10.0 0.0 1.0
                    endloop
                endfacet
            endsolid outlet
        "#;

        let mut reader = Cursor::new(stl_data);

        let raw = StlParser::read_raw_from_reader(&mut reader)?;

        assert_eq!(raw.points.len(), 6);
        assert_eq!(raw.regions.len(), 2);
        assert_eq!(raw.regions[0], ("inlet".to_string(), 1));
        assert_eq!(raw.regions[1], ("outlet".to_string(), 1));
        Ok(())
    }

    #[test]
    fn test_parse_unnamed_solid_assigns_default_region_name() -> Result<(), MeshError> {
        let stl_data = r#"
            solid
                facet normal 0 0 1
                    outer loop
                        vertex 0.0 0.0 0.0
                        vertex 1.0 0.0 0.0
                        vertex 0.0 1.0 0.0
                    endloop
                endfacet
            endsolid
        "#;

        let mut reader = Cursor::new(stl_data);

        let raw = StlParser::read_raw_from_reader(&mut reader)?;

        assert_eq!(raw.regions.len(), 1);
        assert_eq!(raw.regions[0].0, "region0");
        Ok(())
    }

    #[test]
    fn test_parse_fails_on_incomplete_triangle_vertex_count() {
        let stl_data = r#"
            solid broken
                facet normal 0 0 1
                    outer loop
                        vertex 0.0 0.0 0.0
                        vertex 1.0 0.0 0.0
                    endloop
                endfacet
            endsolid broken
        "#;

        let mut reader = Cursor::new(stl_data);

        let result = StlParser::read_raw_from_reader(&mut reader);
        assert!(matches!(result, Err(MeshError::ParseError(_))));
    }

    #[test]
    fn test_parse_fails_on_invalid_vertex_coords() {
        let stl_data = r#"
            solid bad_coords
                facet normal 0 0 1
                    outer loop
                        vertex 0.0 abc 0.0
                        vertex 1.0 0.0 0.0
                        vertex 0.0 1.0 0.0
                    endloop
                endfacet
            endsolid bad_coords
        "#;

        let mut reader = Cursor::new(stl_data);

        let result = StlParser::read_raw_from_reader(&mut reader);
        assert!(matches!(result, Err(MeshError::ParseError(_))));
    }

    fn create_binary_stl_bytes(triangles: &[[Point; 3]]) -> Vec<u8> {
        let mut bytes = vec![0u8; 80];
        let num_tris = triangles.len() as u32;
        bytes.extend_from_slice(&num_tris.to_le_bytes());

        for tri in triangles {
            bytes.extend_from_slice(&0.0f32.to_le_bytes());
            bytes.extend_from_slice(&0.0f32.to_le_bytes());
            bytes.extend_from_slice(&0.0f32.to_le_bytes());

            for pt in tri {
                bytes.extend_from_slice(&(pt.x as f32).to_le_bytes());
                bytes.extend_from_slice(&(pt.y as f32).to_le_bytes());
                bytes.extend_from_slice(&(pt.z as f32).to_le_bytes());
            }

            bytes.extend_from_slice(&0u16.to_le_bytes());
        }

        bytes
    }

    #[test]
    fn test_parse_binary_stl_single_triangle() -> Result<(), MeshError> {
        let tri = [
            Point::new(0.0, 0.0, 0.0),
            Point::new(1.0, 0.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
        ];

        let binary_bytes = create_binary_stl_bytes(&[tri]);
        let mut reader = Cursor::new(binary_bytes);
        let raw = StlParser::read_raw_from_reader(&mut reader)?;

        assert_eq!(raw.points.len(), 3);
        assert_eq!(raw.regions.len(), 1);
        assert_eq!(raw.regions[0].0, "region0");
        assert_eq!(raw.regions[0].1, 1);

        assert_eq!(raw.points[0], Point::new(0.0, 0.0, 0.0));
        assert_eq!(raw.points[1], Point::new(1.0, 0.0, 0.0));
        assert_eq!(raw.points[2], Point::new(0.0, 1.0, 0.0));

        Ok(())
    }

    #[test]
    fn test_parse_binary_stl_multiple_triangles() -> Result<(), MeshError> {
        let tris = vec![
            [
                Point::new(0.0, 0.0, 0.0),
                Point::new(1.0, 0.0, 0.0),
                Point::new(0.0, 1.0, 0.0),
            ],
            [
                Point::new(1.0, 0.0, 0.0),
                Point::new(1.0, 1.0, 0.0),
                Point::new(0.0, 1.0, 0.0),
            ],
        ];

        let binary_bytes = create_binary_stl_bytes(&tris);
        let mut reader = Cursor::new(binary_bytes);

        let raw = StlParser::read_raw_from_reader(&mut reader)?;

        assert_eq!(raw.points.len(), 6);
        assert_eq!(raw.regions[0].1, 2);

        assert_eq!(raw.points[0], Point::new(0.0, 0.0, 0.0));
        assert_eq!(raw.points[1], Point::new(1.0, 0.0, 0.0));
        assert_eq!(raw.points[2], Point::new(0.0, 1.0, 0.0));

        assert_eq!(raw.points[3], Point::new(1.0, 0.0, 0.0));
        assert_eq!(raw.points[4], Point::new(1.0, 1.0, 0.0));
        assert_eq!(raw.points[5], Point::new(0.0, 1.0, 0.0));

        Ok(())
    }
}
