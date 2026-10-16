use crate::mesh::{LoadReport, MeshError, OrientationCorrector, Point, RawStl, SurfaceMesh, Topology, Welder, load_report};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

/// Esta estructura es utilizada para parsear el archivo.
/// No tiene atributos.
pub struct StlParser;

impl StlParser {
    /// Elimina la palabra clave de la línea si es que la contiene y devuelve el resto
    fn strip_keyword<'a>(line: &'a str, key_word: &str) -> Option<&'a str> {
        let head = line.get(..key_word.len())?;
        if head.eq_ignore_ascii_case(key_word) {
            Some(&line[key_word.len()..])
        } else {
            None
        }
    }

    /// Parsea las coordenadas y devuelve las coordenadas si se parseo un número válido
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

    /// Lee una línea que corres
    fn read_region_start(
        raw: &mut RawStl,
        rest_of_line: &str,
        region_name: &mut String,
        start_triangle: &mut usize,
    ) {
        *region_name = rest_of_line.trim().to_string();
        *start_triangle = raw.points.len() / 3;
    }

    /// Lee una línea que corresponde al final de una región y la guarda en la estructura RawStl
    fn read_region_end(
        raw: &mut RawStl,
        region_name: &String,
        start_triangle: usize,
    ) -> Result<(), MeshError> {
        if raw.points.len() % 3 != 0 {
            return Err(MeshError::ParseError(
                "La cantidad de vertices en una region no es múltiplo de 3".to_string(),
            ));
        }
        let number_of_triangles = raw.points.len() / 3 - start_triangle;
        let region_name = if region_name.is_empty() {
            format!("region{}", raw.regions.len())
        } else {
            region_name.clone()
        };
        raw.regions.push((region_name, number_of_triangles));
        Ok(())
    }

    /// Lee una línea que corresponde a un vértice y lo guarda en la estructura RawStl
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

    /// En base a la palabre clave al principio de una línea determina como parsearla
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

    /// lee todo el archivo y lo guarda en una estructura RawStl
    fn read_raw(path: &Path) -> Result<RawStl, MeshError> {
        let reader = BufReader::new(File::open(path)?);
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

    pub fn load_stl(path: &Path, tolerance: Option<f64>) -> Result<(SurfaceMesh, Topology), MeshError> {
        let raw = Self::read_raw(path)?; 
        let mut load_report = LoadReport::new();
        let mut mesh;
        match tolerance {
            Some(val) =>  { mesh = Welder::weld(&raw, val, &mut load_report)? },
            None => { mesh = Welder::weld(&raw, raw.default_tolerance(), &mut load_report)? },
        };
        let topology = Topology::new(&mesh);
        OrientationCorrector::correct_orientation(&mut mesh, &topology, &mut load_report);
        Ok((mesh, topology))
    }
}
