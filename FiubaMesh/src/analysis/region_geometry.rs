use super::distribution::Distribution;
use super::analysis_errors::AnalysisError;
use crate::{analysis::histogram::Histogram, mesh::{Point, Region, Topology}};
use std::{f64::{self, consts::PI}, ops::Range, ptr::null};

pub struct RegionGeometry {
    name: String,
    area: f64,
    edge_length: Distribution,
    dihedral_deg: Histogram,
}

impl RegionGeometry {
    pub fn new (vertices: &[Point], triangles: &[[u32; 3]], region: &Region, topology: &Topology) -> Result<RegionGeometry, AnalysisError> {
        Ok(RegionGeometry {
            name: region.name.clone(),
            area: Self::calculate_area(vertices, triangles, &region.tris),
            edge_length: Self::calculate_edge_length(vertices, triangles, &region.tris, topology)?,
            dihedral_deg: Self::calculate_dihedral_deg(vertices, triangles, &region.tris, topology)?
        })
    }

    fn calculate_area(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>) -> f64 {
        let mut total_area = 0.0;
        for i in range.clone() {
            let v_n = Self::get_triangle_normal_vector(vertices, &triangles[i as usize]);
            total_area += v_n.norm() * 0.5;
        }
        total_area
    }

    fn calculate_edge_length(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>, topology: &Topology) -> Result<Distribution, AnalysisError> {
        let mut raw_data = Vec::new();
        let neighbors = &topology.neighbors;

        for triangle in range.clone() {
            let t1 = triangles[triangle as usize];
            for neighbor in neighbors[triangle as usize] {
                if triangle < neighbor {
                    let t2 = triangles[neighbor as usize];
                    
                    let [p1, p2] = Self::get_edge_in_common(vertices, &t1, &t2);

                    raw_data.push((p2 - p1).norm());
                }
            }
        }

        Distribution::new(raw_data)
    }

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

    fn calculate_dihedral_deg(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>, topology: &Topology) -> Result<Histogram, AnalysisError> {
        const BIN_DIHEDRAL_DEGREE: usize = 5;
        let mut degrees = Vec::new();
        let mut distances = Vec::new();
        let neighbors = &topology.neighbors;
        let mut null_angle_count = 0;

        for triangle in range.clone() {
            let t1 = triangles[triangle as usize];
            for neighbor in neighbors[triangle as usize] {
                if triangle < neighbor {
                    let t2 = triangles[neighbor as usize];
                    
                    let n1 = Self::get_triangle_normal_vector(vertices, &t1);
                    let n2 = Self::get_triangle_normal_vector(vertices, &t2);
                    
                    if let Some(angle) = n1.angle(&n2) {
                        degrees.push((angle  * 180.0 / PI) as usize);

                        let [p1, p2] = Self::get_edge_in_common(vertices, &t1, &t2);
                        distances.push((p2 - p1).norm());
                    } else {
                        null_angle_count += 1;
                        // if the operation fails more than 5% of times, fail
                        if null_angle_count > range.len() / 20 {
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

    fn get_triangle_normal_vector(vertices: &[Point], triangle: &[u32; 3]) -> Point {
        let [a, b, c] = triangle;
        let v_a = vertices[*a as usize];
        let v_b = vertices[*b as usize];
        let v_c = vertices[*c as usize];

        let v_ab = v_b - v_a;
        let v_ac = v_c - v_a;

        v_ab.cross(&v_ac)
    }

    pub fn get_region_name(&self) -> &str {
        &self.name
    }

    pub fn get_area(&self) -> f64 {
        self.area
    }


    pub fn get_edge_count(&self) -> usize {
        self.edge_length.len()
    }

    pub fn get_nonfinite_edge_count(&self) -> usize {
        self.edge_length.n_nonfinite()
    }

    pub fn get_avg_edge(&self) -> f64 {
        self.edge_length.avg()
    }

    pub fn get_median_edge(&self) -> f64 {
        self.edge_length.median()
    }

    pub fn get_min_edge(&self) -> f64 {
        self.edge_length.min()
    }

    pub fn get_max_edge(&self) -> f64 {
        self.edge_length.max()
    }

    pub fn get_quantile_edge(&self, q: usize) -> Result<f64, AnalysisError> {
        self.edge_length.quantile(q)
    }

    pub fn get_fraction_edge_below(&self, x: f64) -> usize {
        self.edge_length.fraction_below(x)
    }


    pub fn get_dihedral_bin(&self) -> usize {
        self.dihedral_deg.get_bin()
    }

    pub fn get_nonfinite_dihedral_count(&self) -> usize {
        self.dihedral_deg.get_nonfinite_count()
    }

    pub fn get_dihedral_frequency(&self, degrees: usize) -> f64 {
        self.dihedral_deg.get_frequency(degrees)
    }
} 

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::SurfaceMesh;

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
            [0, 2, 1], [0, 3, 2], // (z = 0)
            [4, 5, 6], [4, 6, 7], // (z = 1)
            [0, 1, 5], [0, 5, 4], // (y = 0)
            [3, 7, 6], [3, 6, 2], // (y = 1)
            [0, 4, 7], [0, 7, 3], // (x = 0)
            [1, 2, 6], [1, 6, 5], // (x = 1)
        ];

        (vertices, triangles)
    }

    fn unit_cube_geometry() -> RegionGeometry {
        let (vertices, triangles) = unit_cube_data();

        // La topología se construye desde un SurfaceMesh real
        let mut mesh = SurfaceMesh::new();
        for v in &vertices {
            mesh.add_vertex(*v);
        }
        for t in &triangles {
            mesh.add_triangle(*t).expect("Error produced adding a triangle");
        }
        let topology = Topology::new(&mesh).expect("Error porduced when creating the Topology");

        let region = Region::new(&String::from("cube"), 0, triangles.len() as u32);

        RegionGeometry::new(&vertices, &triangles, &region, &topology)
            .expect("Error produced when creating the RegionGeometry")
    }

    #[test]
    fn test_region_name_is_correct() {
        let geom = unit_cube_geometry();
        assert_eq!(geom.get_region_name(), "cube");
    }

    #[test]
    fn test_cube_area() {
        let geom = unit_cube_geometry();
        assert!((geom.area - 6.0).abs() < TOLERANCE);
    }

    #[test]
    fn test_cube_edge_count() {
        let geom = unit_cube_geometry();
        assert_eq!(geom.get_edge_count(), 18);
        assert_eq!(geom.get_nonfinite_edge_count(), 0);
    }

    #[test]
    fn test_cube_edge_length_stats() {
        let geom = unit_cube_geometry();
        let sqrt2 = 2.0_f64.sqrt();

        assert!((geom.get_min_edge() - 1.0).abs() < TOLERANCE);
        assert!((geom.get_max_edge() - sqrt2).abs() < TOLERANCE);

        // 12 edges of distance 1 and 6 of distance sqrt(2)
        let expected_avg = (12.0 + 6.0 * sqrt2) / 18.0;
        assert!((geom.get_avg_edge() - expected_avg).abs() < TOLERANCE);

        // Ordered: 12 ones and then 6 sqrt(2) -> median falls into 1
        assert!((geom.get_median_edge() - 1.0).abs() < TOLERANCE);
    }

    #[test]
    fn test_quantile_edge_returns_quantiles_properly() -> Result<(), AnalysisError>{
        let geom = unit_cube_geometry();
        let sqrt2 = 2.0_f64.sqrt();

        // lower 66% of edges length is 1
        assert!((geom.get_quantile_edge(25)? - 1.0).abs() < TOLERANCE);
        assert!((geom.get_quantile_edge(50)? - 1.0).abs() < TOLERANCE);
        assert!((geom.get_quantile_edge(66)? - 1.0).abs() < TOLERANCE);
    
        // upper 33% of edges length is sqrt2
        assert!((geom.get_quantile_edge(71)? - sqrt2).abs() < TOLERANCE); 
        // 71 because 67 doesnt exist due to 18 elements
        assert!((geom.get_quantile_edge(90)? - sqrt2).abs() < TOLERANCE);
        
        Ok(())
    }

    #[test]
    fn test_quantile_edge_out_of_range() {
        let geom = unit_cube_geometry();
        assert!(geom.get_quantile_edge(101).is_err());
    }

 #[test]
    fn test_fraction_edge_returns_fraction_edge_properly() {
        let geom = unit_cube_geometry();

        // There are now edges shorter than 0.5
        assert_eq!(geom.get_fraction_edge_below(0.5), 0);

        // 1.2 between 1.0 y sqrt(2): only 12 edges of length 1
        assert_eq!(geom.get_fraction_edge_below(1.2), 66);

        // No edges with length over 2
        assert_eq!(geom.get_fraction_edge_below(2.0), 100);
    }

    #[test]
    fn test_cube_dihedral_bin_and_finite() {
        let geom = unit_cube_geometry();
        assert_eq!(geom.get_dihedral_bin(), 5);
        assert_eq!(geom.get_nonfinite_dihedral_count(), 0);
    }

    #[test]
    fn test_cube_dihedral_angles() {
        let geom = unit_cube_geometry();

        assert!(geom.get_dihedral_frequency(90) > 0.0);
        assert!(geom.get_dihedral_frequency(0) > 0.0);

        assert!(geom.get_dihedral_frequency(180) == 0.0);
    }

    #[test]
    fn test_cube_dihedral_weights_by_edge_length() {
        let geom = unit_cube_geometry();
        let sqrt2 = 2.0_f64.sqrt();

        // If histogram ponderates based on the edge length
        // weight(90) = 12 * 1, weight(0) = 6 * sqrt(2)
        assert!((geom.get_dihedral_frequency(90) - 12.0).abs() < TOLERANCE);
        assert!((geom.get_dihedral_frequency(0) - (6.0 * sqrt2)).abs() < TOLERANCE);
    }
}