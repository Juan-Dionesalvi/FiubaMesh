use super::histogram::Histogram;
use super::analysis_errors::AnalysisError;
use crate::mesh::{Point, Topology};
use std::f64::consts::PI;

// Returns a Histogram with the dihedral degree of the triangles given as parameters with bin width of 5 degrees
// Fails if data is corrupted and there is big uncertainty about how precise the histogram is
pub fn calculate_dihedral_deg(vertices: &[Point], triangles: &[[u32; 3]], topology: &Topology) -> Result<Histogram, AnalysisError> {
    const BIN_DIHEDRAL_DEGREE: usize = 5;
    let mut degrees = Vec::new();
    let mut distances = Vec::new();
    let neighbors = &topology.neighbors;
    let mut null_angle_count = 0;

    for triangle in 0..triangles.len() {
        let t1 = triangles[triangle as usize];
        for neighbor in neighbors[triangle as usize].iter() {
            if triangle < *neighbor as usize {
                let t2 = triangles[*neighbor as usize];
                
                let n1 = get_triangle_normal_vector(vertices, &t1);
                let n2 = get_triangle_normal_vector(vertices, &t2);
                
                if let Some(angle) = n1.angle(&n2) {
                    degrees.push((angle  * 180.0 / PI) as usize);

                    let [p1, p2] = get_edge_in_common(vertices, &t1, &t2);
                    distances.push((p2 - p1).norm());
                } else {
                    null_angle_count += 1;
                    // if the operation fails more than 5% of times, fail
                    if null_angle_count > triangles.len() / 20 {
                        return Err(AnalysisError::DihedralDegreeAnalysisError);
                    }
                }
            }
        }
    }

    match Histogram::new(&degrees, &distances, BIN_DIHEDRAL_DEGREE) {
        Ok(histogram) => return Ok(histogram),
        Err(_) => return Err(AnalysisError::SystemFailureError),
    }
}

// Returns the normal vector of a triangle
fn get_triangle_normal_vector(vertices: &[Point], triangle: &[u32; 3]) -> Point {
    let [a, b, c] = triangle;
    let v_a = vertices[*a as usize];
    let v_b = vertices[*b as usize];
    let v_c = vertices[*c as usize];

    let v_ab = v_b - v_a;
    let v_ac = v_c - v_a;

    v_ab.cross(&v_ac)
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
    use crate::mesh::{SurfaceMesh, Topology, Region, Point};
    use crate::analysis::geometry_report::GeometryReport;

    const TOLERANCE: f64 = 1e-9;
    const CUBE_1: &str = "cube 1";
    const CUBE_2: &str = "cube 2";

    // unitary cube, 8 vertices, 12 triangles
    fn unit_cube_mesh() -> SurfaceMesh {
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
            [0, 4, 7], [0, 7, 3], // (x = 0)
            [0, 1, 5], [0, 5, 4], // (y = 0)
            [0, 2, 1], [0, 3, 2], // (z = 0)
            [1, 2, 6], [1, 6, 5], // (x = 1)
            [3, 7, 6], [3, 6, 2], // (y = 1)
            [4, 5, 6], [4, 6, 7], // (z = 1)
        ];

        let mut mesh = SurfaceMesh::new();
        for v in &vertices {
            mesh.add_vertex(*v);
        }
        for t in &triangles {
            mesh.add_triangle(*t).expect("Error produced adding a triangle");
        }
        mesh
    }

    // Report with two regions:
    //   "cube 1": triangles 0..6  (faces x = 0, y = 0, z = 0)
    //   "cube 2": triangles 6..12 (faces x = 1, y = 1, z = 1)
    fn unit_cube_report() -> GeometryReport {
        let mut mesh = unit_cube_mesh();
        let topology = Topology::new(&mesh);

        mesh.add_region(Region::new(&String::from(CUBE_1), 0, 6));
        mesh.add_region(Region::new(&String::from(CUBE_2), 6, 12));

        GeometryReport::new(&mesh, &topology)
            .expect("Error produced when creating the GeometryReport")
    }

    #[test]
    fn test_cube_dihedral_bin_and_finite() {
        let report = unit_cube_report();
        assert_eq!(report.get_dihedral_deg().get_bin(), 5);
        assert_eq!(report.get_dihedral_deg().get_nonfinite_count(), 0);
    }

    #[test]
    fn test_dihedral_frequency_is_calculated_correctly() {
        let report = unit_cube_report();
        let sqrt2 = 2.0_f64.sqrt();

        // report: weight(90) = 12 * 1, weight(0) = 6 * sqrt(2)
        assert!((report.get_dihedral_deg().get_frequency(90) - 12.0).abs() < TOLERANCE);
        assert!((report.get_dihedral_deg().get_frequency(0) - 6.0 * sqrt2).abs() < TOLERANCE);
        assert!(report.get_dihedral_deg().get_frequency(180) == 0.0);
    }

}