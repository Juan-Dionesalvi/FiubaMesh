use crate::surface_parser::{LoadReport, MeshError, Point, RawStl, Region, SurfaceMesh};
use std::collections::HashMap;

type Grid = HashMap<[i64; 3], Vec<u32>>;

pub struct Welder;

impl Welder {
    /// Computes the 3D spatial grid cell coordinates corresponding to 'point' given 'tolerance'
    fn cell_of(point: &Point, tolerance: f64) -> [i64; 3] {
        [
            (point.x / tolerance).floor() as i64,
            (point.y / tolerance).floor() as i64,
            (point.z / tolerance).floor() as i64,
        ]
    }

    /// Searches 'cell' in the spatial grid for a vertex with identical coordinates
    fn find_exact_in_cell(
        mesh: &mut SurfaceMesh,
        grid: &mut Grid,
        cell: [i64; 3],
        point: &Point,
    ) -> Option<u32> {
        let list = grid.get(&cell)?;
        for &idx in list {
            let another_point = mesh.vertices[idx as usize];
            let distance_squared = point.distance_squared(&another_point);
            if distance_squared == 0.0 {
                return Some(idx);
            }
        }

        None
    }

    /// Searches 'cell' and its 26 neighboring cells for the closest vertex
    /// within 'tolerance_sq' of 'point'
    fn find_nearest_in_27_cells(
        point: &Point,
        cell: [i64; 3],
        tolerance_sq: f64,
        mesh: &mut SurfaceMesh,
        grid: &mut Grid,
    ) -> Option<u32> {
        let mut best: Option<(u32, f64)> = None;

        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let neighbor_cell = [cell[0] + dx, cell[1] + dy, cell[2] + dz];
                    if let Some(list) = grid.get(&neighbor_cell) {
                        for &idx in list {
                            let another_point = mesh.vertices[idx as usize];
                            let distance_squared = point.distance_squared(&another_point);
                            if distance_squared <= tolerance_sq
                                && best.is_none_or(|(_, min_dist)| distance_squared < min_dist)
                            {
                                best = Some((idx, distance_squared));
                            }
                        }
                    }
                }
            }
        }
        best.map(|(idx, _)| idx)
    }

    /// /// Inserts 'point' into 'mesh' and records its assigned vertex index in `grid`
    fn insert_vertex(point: Point, cell: [i64; 3], mesh: &mut SurfaceMesh, grid: &mut Grid) -> u32 {
        let idx = mesh.add_vertex(point);
        grid.entry(cell).or_default().push(idx);
        idx
    }

    /// Busca si el punto ya se encuentra en la grilla o hay un punto a un nivel de tolerancia aceptable
    /// Si no lo encuentra Lo inserta en la grilla y en SurfaceMesh
    /// Finds an existing vertex matching 'point' exactly or within 'tolerance'
    /// or inserts 'point' as a new vertex in 'mesh' and 'grid' if none is found.
    fn find_or_insert(
        point: Point,
        tolerance: f64,
        mesh: &mut SurfaceMesh,
        grid: &mut Grid,
        load_report: &mut LoadReport,
    ) -> u32 {
        let tolerance_squared = tolerance * tolerance;
        let cell = Self::cell_of(&point, tolerance);

        if let Some(idx) = Self::find_exact_in_cell(mesh, grid, cell, &point) {
            idx
        } else if let Some(idx) =
            Self::find_nearest_in_27_cells(&point, cell, tolerance_squared, mesh, grid)
        {
            load_report.record_welded_vertex();
            idx
        } else {
            Self::insert_vertex(point, cell, mesh, grid)
        }
    }

    /// Validates the tolerance and the raw stl structure
    fn validate_inputs(raw: &RawStl, tolerance: f64) -> Result<(), MeshError> {
        if !(tolerance.is_finite() && tolerance > 0.0) {
            return Err(MeshError::ParseError(
                "Tolerancia de soldadura invalida".to_string(),
            ));
        }

        let declared_tris: usize = raw.regions.iter().map(|(_, n)| n).sum();
        if declared_tris * 3 != raw.points.len() {
            return Err(MeshError::ParseError(format!(
                "Inconsistencia: los triángulos declarados ({}) no coinciden con los puntos ({})",
                declared_tris,
                raw.points.len() / 3
            )));
        }
        Ok(())
    }

    /// Inserts the 3 points of the triangle, welding any gaps at the vertices.
    /// Returns 'None' if the triangle is degenerate, or the 3 vertex indices within the 'SurfaceMesh' vector if valid.
    /// Updates 'next_point' 3 times by adding 1 as it advances through the three vertices of the triangle.
    fn weld_triangle(
        mesh: &mut SurfaceMesh,
        grid: &mut Grid,
        raw: &RawStl,
        tolerance: f64,
        next_point: &mut usize,
        load_report: &mut LoadReport,
    ) -> Option<[u32; 3]> {
        let mut idx = [0; 3];
        for slot in idx.iter_mut() {
            let point = raw.points[*next_point];
            *next_point += 1;
            *slot = Self::find_or_insert(point, tolerance, mesh, grid, load_report);
        }

        if idx[0] == idx[1] || idx[1] == idx[2] || idx[2] == idx[0] {
            load_report.record_degenerate_triangle();
            return None;
        }
        Some(idx)
    }

    /// Performs welding for all points in a region and adds the region to 'SurfaceMesh'
    fn weld_region(
        mesh: &mut SurfaceMesh,
        grid: &mut Grid,
        raw: &RawStl,
        tolerance: f64,
        number_of_tris: &usize,
        name: &str,
        next_point: &mut usize,
        load_report: &mut LoadReport,
    ) -> Result<(), MeshError> {
        let region_start = mesh.num_triangles();
        for _ in 0..*number_of_tris {
            if let Some(triangle) =
                Self::weld_triangle(mesh, grid, raw, tolerance, next_point, load_report)
            {
                mesh.add_triangle(triangle)?;
            }
        }
        mesh.add_region(Region::new(name, region_start, mesh.num_triangles()));
        Ok(())
    }

    pub fn weld(
        raw: &RawStl,
        tolerance: f64,
        load_report: &mut LoadReport,
    ) -> Result<SurfaceMesh, MeshError> {
        Self::validate_inputs(raw, tolerance)?;

        let mut mesh = SurfaceMesh::new();
        let mut grid = Grid::new();
        let mut next_point: usize = 0;

        for (name, number_of_tris) in &raw.regions {
            Self::weld_region(
                &mut mesh,
                &mut grid,
                raw,
                tolerance,
                number_of_tris,
                name,
                &mut next_point,
                load_report,
            )?;
        }

        Ok(mesh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface_parser::{MeshError, Point, RawStl};

    fn create_raw_stl(regions: Vec<(String, usize)>, points: Vec<Point>) -> RawStl {
        RawStl { points, regions }
    }

    #[test]
    fn test_invalid_tolerance_rejected() {
        let raw = create_raw_stl(
            vec![("region0".to_string(), 1)],
            vec![
                Point::new(0.0, 0.0, 0.0),
                Point::new(1.0, 0.0, 0.0),
                Point::new(0.0, 1.0, 0.0),
            ],
        );
        let mut load_report = LoadReport::new();
        assert!(Welder::weld(&raw, 0.0, &mut load_report).is_err());
        assert!(Welder::weld(&raw, -1e-5, &mut load_report).is_err());

        assert!(Welder::weld(&raw, f64::NAN, &mut load_report).is_err());
        assert!(Welder::weld(&raw, f64::INFINITY, &mut load_report).is_err());
    }

    #[test]
    fn test_inconsistent_points_count_rejected() {
        let raw = create_raw_stl(
            vec![("region0".to_string(), 1)],
            vec![
                Point::new(0.0, 0.0, 0.0),
                Point::new(1.0, 0.0, 0.0),
                Point::new(0.0, 1.0, 0.0),
                Point::new(0.0, 0.0, 1.0),
            ],
        );
        let mut load_report = LoadReport::new();
        match Welder::weld(&raw, 1e-6, &mut load_report) {
            Err(MeshError::ParseError(msg)) => assert!(msg.contains("Inconsistencia")),
            _ => assert!(false),
        }
    }

    #[test]
    fn test_weld_within_tolerance_neighbor_cells() -> Result<(), MeshError> {
        let tol = 1e-3;

        let p0 = Point::new(0.0009, 0.0, 0.0);
        let p1_close = Point::new(0.0012, 0.0, 0.0);

        let points = vec![
            p0,
            Point::new(1.0, 0.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
            p1_close,
            Point::new(1.0, 1.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
        ];
        let mut load_report = LoadReport::new();
        let raw = create_raw_stl(vec![("main".to_string(), 2)], points);
        let mesh = Welder::weld(&raw, tol, &mut load_report)?;

        assert_eq!(mesh.vertices.len(), 4);
        Ok(())
    }

    #[test]
    fn test_points_outside_tolerance_not_welded() -> Result<(), MeshError> {
        let tol = 1e-4;

        let points = vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(1.0, 0.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
            Point::new(0.0005, 0.0, 0.0),
            Point::new(1.0, 1.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
        ];

        let mut load_report = LoadReport::new();
        let raw = create_raw_stl(vec![("main".to_string(), 2)], points);
        let mesh = Welder::weld(&raw, tol, &mut load_report)?;

        assert_eq!(mesh.vertices.len(), 5);
        Ok(())
    }

    #[test]
    fn test_degenerate_triangle_collapsed_and_discarded() {
        let tol = 1e-3;

        let points = vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(1.0, 0.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
            Point::new(0.0, 0.0, 0.0),
            Point::new(0.0001, 0.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
        ];

        let mut load_report = LoadReport::new();
        let raw = create_raw_stl(vec![("main".to_string(), 2)], points);
        let mesh = Welder::weld(&raw, tol, &mut load_report).expect("Soldadura fallida");

        assert_eq!(mesh.num_triangles(), 1);
        assert_eq!(mesh.regions[0].tris.len(), 1);
    }

    fn two_triangles_sharing_an_edge(shared_x: f64) -> RawStl {
        let points = vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(1.0, 0.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
            Point::new(shared_x, 0.0, 0.0),
            Point::new(1.0, 1.0, 0.0),
            Point::new(0.0, 1.0, 0.0),
        ];
        let regions = vec![("region0".to_string(), 2)];
        create_raw_stl(regions, points)
    }

    #[test]
    fn test_exact_matches_are_not_counted_as_tolerance_welds() -> Result<(), MeshError> {
        let raw = two_triangles_sharing_an_edge(1.0);
        let mut report = LoadReport::new();
        let mesh = Welder::weld(&raw, 1e-6, &mut report)?;

        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(report.welded_with_tolerance(), 0);
        assert_eq!(report.degenerate_removed(), 0);
        Ok(())
    }

    #[test]
    fn test_point_within_tolerance_is_counted_once() -> Result<(), MeshError> {
        let raw = two_triangles_sharing_an_edge(1.0 + 1e-9);
        let mut report = LoadReport::new();
        let mesh = Welder::weld(&raw, 1e-6, &mut report)?;

        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(report.welded_with_tolerance(), 1);
        Ok(())
    }

    #[test]
    fn test_point_outside_tolerance_is_not_welded() -> Result<(), MeshError> {
        let raw = two_triangles_sharing_an_edge(1.0 + 1e-3);
        let mut report = LoadReport::new();
        let mesh = Welder::weld(&raw, 1e-6, &mut report)?;

        assert_eq!(mesh.vertices.len(), 5);
        assert_eq!(report.welded_with_tolerance(), 0);
        Ok(())
    }

    #[test]
    fn test_degenerate_triangle_with_identical_points_is_counted() -> Result<(), MeshError> {
        let raw = create_raw_stl(
            vec![("region0".to_string(), 1)],
            vec![
                Point::new(0.0, 0.0, 0.0),
                Point::new(0.0, 0.0, 0.0),
                Point::new(1.0, 0.0, 0.0),
            ],
        );
        let mut report = LoadReport::new();
        let mesh = Welder::weld(&raw, 1e-6, &mut report)?;

        assert_eq!(mesh.num_triangles(), 0);
        assert_eq!(report.degenerate_removed(), 1);
        assert_eq!(report.welded_with_tolerance(), 0);
        Ok(())
    }

    #[test]
    fn test_degenerate_triangle_collapsed_by_tolerance_is_counted_in_both() -> Result<(), MeshError>
    {
        let raw = create_raw_stl(
            vec![("region0".to_string(), 1)],
            vec![
                Point::new(0.0, 0.0, 0.0),
                Point::new(1e-9, 0.0, 0.0),
                Point::new(1.0, 0.0, 0.0),
            ],
        );
        let mut report = LoadReport::new();
        let mesh = Welder::weld(&raw, 1e-6, &mut report)?;

        assert_eq!(mesh.num_triangles(), 0);
        assert_eq!(report.degenerate_removed(), 1);
        assert_eq!(report.welded_with_tolerance(), 1);
        Ok(())
    }

    #[test]
    fn test_report_is_untouched_when_validation_fails() {
        let raw = two_triangles_sharing_an_edge(1.0);
        let mut report = LoadReport::new();

        assert!(Welder::weld(&raw, 0.0, &mut report).is_err());
        assert_eq!(report, LoadReport::new());
    }
}
