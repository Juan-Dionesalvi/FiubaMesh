use super::analysis_errors::AnalysisError;
use super::distribution::Distribution;
use crate::surface_parser::{Point, Topology};
use std::ops::Range;

// Returns a distribution with the edge length of the given triangles
// Fails if the data becomes corrupted
pub fn calculate_edge_length(
    vertices: &[Point],
    triangles: &[[u32; 3]],
    range: &Range<u32>,
    topology: &Topology,
) -> Result<Distribution, AnalysisError> {
    let mut raw_data = Vec::new();
    let neighbors = &topology.neighbors;

    for triangle in range.clone() {
        let t1 = triangles[triangle as usize];
        for neighbor in neighbors[triangle as usize].iter() {
            if triangle < *neighbor {
                let t2 = triangles[*neighbor as usize];

                let [p1, p2] = get_edge_in_common(vertices, &t1, &t2);

                raw_data.push((p2 - p1).norm());
            }
        }
    }

    Distribution::new(raw_data)
}

// Returns the common edge between two triangules assuming that both triangles share exactly one edge
fn get_edge_in_common(vertices: &[Point], t1: &[u32; 3], t2: &[u32; 3]) -> [Point; 2] {
    let mut res: [usize; 2] = [0; 2];
    let mut n = 0;

    for &x in t2 {
        if t1.contains(&x) {
            res[n] = x as usize;
            n += 1;
        }
    }

    [vertices[res[0]], vertices[res[1]]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::region_geometry::RegionGeometry;
    use crate::surface_parser::{Region, SurfaceMesh};

    const TOLERANCE: f64 = 1e-9;

    //unitary cube, 8 vertices, 12 triangles
    fn unit_cube_data() -> (Vec<Point>, Vec<[u32; 3]>) {
        let vertices = vec![
            Point::new(0.0, 0.0, 0.0), // 0
            Point::new(1.0, 0.0, 0.0), // 1
            Point::new(1.0, 1.0, 0.0), // 2
            Point::new(0.0, 1.0, 0.0), // 3
            Point::new(0.0, 0.0, 1.0), // 4
            Point::new(1.0, 0.0, 1.0), // 5
            Point::new(1.0, 1.0, 1.0), // 6
            Point::new(0.0, 1.0, 1.0), // 7
        ];

        let triangles = vec![
            [0, 2, 1],
            [0, 3, 2], // (z = 0)
            [4, 5, 6],
            [4, 6, 7], // (z = 1)
            [0, 1, 5],
            [0, 5, 4], // (y = 0)
            [3, 7, 6],
            [3, 6, 2], // (y = 1)
            [0, 4, 7],
            [0, 7, 3], // (x = 0)
            [1, 2, 6],
            [1, 6, 5], // (x = 1)
        ];

        (vertices, triangles)
    }

    fn geometry(vertices: Vec<Point>, triangles: Vec<[u32; 3]>) -> RegionGeometry {
        // La topología se construye desde un SurfaceMesh real
        let mut mesh = SurfaceMesh::new();
        for v in &vertices {
            mesh.add_vertex(*v);
        }
        for t in &triangles {
            mesh.add_triangle(*t)
                .expect("Error produced adding a triangle");
        }
        let topology = Topology::new(&mesh);

        let region = Region::new(&String::from("body"), 0, triangles.len() as u32);

        RegionGeometry::new(&vertices, &triangles, &region, &topology)
            .expect("Error produced when creating the RegionGeometry")
    }

    fn unit_cube_geometry() -> RegionGeometry {
        let (vertices, triangles) = unit_cube_data();
        geometry(vertices, triangles)
    }

    #[test]
    fn test_quantile_edge_returns_correct_quantiles() -> Result<(), AnalysisError> {
        let geom = unit_cube_geometry();
        let edge_length = geom.get_edge_length();
        let sqrt2 = 2.0_f64.sqrt();

        // lower 66% of edges length is 1
        assert!((edge_length.quantile(25)? - 1.0).abs() < TOLERANCE);
        assert!((edge_length.quantile(50)? - 1.0).abs() < TOLERANCE);
        assert!((edge_length.quantile(66)? - 1.0).abs() < TOLERANCE);

        // upper 33% of edges length is sqrt2
        assert!((edge_length.quantile(71)? - sqrt2).abs() < TOLERANCE);
        // 71 because 67 doesnt exist due to 18 elements
        assert!((edge_length.quantile(90)? - sqrt2).abs() < TOLERANCE);

        Ok(())
    }
}
