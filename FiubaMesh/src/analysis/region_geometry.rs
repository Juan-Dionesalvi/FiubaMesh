use super::distribution::Distribution;
use super::analysis_errors::AnalysisError;
use crate::{analysis::histogram::Histogram, mesh::{Point, Region, Topology}};
use std::{f64::{self, consts::PI}, ops::Range};

use parry3d_f64::{math::Point as Parry3dPoint, query::{Ray, RayCast}, shape::TriMesh,};


pub struct RegionGeometry {
    name: String,
    area: f64,
    edge_length: Distribution,
    dihedral_deg: Histogram,
    curvature: Distribution,
    thickness: Distribution,
}

impl RegionGeometry {
    pub fn new (vertices: &[Point], triangles: &[[u32; 3]], region: &Region, topology: &Topology) -> Result<RegionGeometry, AnalysisError> {
        Ok(RegionGeometry {
            name: region.name.clone(),
            area: Self::calculate_area(vertices, triangles, &region.tris),
            edge_length: Self::calculate_edge_length(vertices, triangles, &region.tris, topology)?,
            dihedral_deg: Self::calculate_dihedral_deg(vertices, triangles, &region.tris, topology)?,
            curvature: Self::calculate_surface_curvature(vertices, triangles, &region.tris, topology)?, 
            thickness: Self::calculate_thickness(vertices, triangles, &region.tris)?,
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
            for neighbor in neighbors[triangle as usize].iter() {
                if triangle < *neighbor {
                    let t2 = triangles[*neighbor as usize];
                    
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
            for neighbor in neighbors[triangle as usize].iter() {
                if triangle < *neighbor {
                    let t2 = triangles[*neighbor as usize];
                    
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

    fn calculate_surface_curvature(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>, topology: &Topology) -> Result<Distribution, AnalysisError> {
        let mut raw_data:Vec<f64> = Vec::new();
        let neighbors = &topology.neighbors;
        let mut invalid_neighbors_count = 0;

        for triangle in range.clone() {
            let t1 = triangles[triangle as usize];
            let n1 = Self::get_triangle_normal_vector(vertices, &t1);
            let c1 = Self::get_triangle_centroid(vertices, &t1);
            let mut curvature = 0.0;
            let mut valid_neighbors = 0;
            for neighbor in neighbors[triangle as usize].iter() {

                let t2 = triangles[*neighbor as usize];
                let n2 = Self::get_triangle_normal_vector(vertices, &t2);
                let c2 = Self::get_triangle_centroid(vertices, &t2);

                if let Some(neighbor_curvature) = Self::calculate_neighbor_curvature(c1, c2, n1, n2) {
                    curvature += neighbor_curvature;
                    valid_neighbors += 1;
                } else {
                    invalid_neighbors_count += 1;
                    if invalid_neighbors_count > range.len() / 20 {
                        return Err(AnalysisError::CurvatureAnalysisError);
                    }
                }
            }
            if valid_neighbors > 0 {
                raw_data.push(curvature / (valid_neighbors as f64));
            }
        }

        Distribution::new(raw_data)
    }

    fn calculate_neighbor_curvature(centroid1: Point, centroid2: Point, normal1: Point, normal2: Point) -> Option<f64>{
        let centroid_distance = (centroid1 - centroid2).norm();
        if centroid_distance == 0.0 {
            return None
        }
        if let Some(angle_rad) = normal1.angle(&normal2) {
            let angle_deg = angle_rad.to_degrees();
            Some(angle_deg / centroid_distance)
        } else {
            None
        }
    }

    fn get_triangle_centroid(vertices: &[Point], triangle: &[u32; 3]) -> Point {
        let [a, b, c] = triangle;
        let p1 = vertices[*a as usize];
        let p2 = vertices[*b as usize];
        let p3 = vertices[*c as usize];
        
        let mut centroid = p1 + p2 + p3;
        centroid.x = centroid.x / 3.0;
        centroid.y = centroid.y / 3.0;
        centroid.z = centroid.z / 3.0;

        centroid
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

    fn calculate_thickness(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>) -> Result<Distribution, AnalysisError> {
        let start = range.start as usize;
        let end = range.end as usize;
        
        let pv = Self::get_parry3d_vertices(vertices);
        
        let mesh = TriMesh::new(pv, triangles.to_vec());
        let pv = mesh.vertices();
    
        let eps = Self::get_epsilon(pv);

        let mut thickness = Vec::with_capacity(end - start);

        for &[i, j, k] in &triangles[start..end] {
            let a = pv[i as usize];
            let b = pv[j as usize];
            let c = pv[k as usize];

            let Some(n) = (b - a).cross(&(c - a)).try_normalize(1e-300) else {
                thickness.push(f64::NAN); // triángulo degenerado
                continue;
            };
            let centroid = Parry3dPoint::from((a.coords + b.coords + c.coords) / 3.0);
            let ray = Ray::new(centroid - n * eps, -n);

            let t = match mesh.cast_local_ray(&ray, f64::MAX, false) {
                Some(t) => t + eps,
                None => f64::NAN,
            };
            thickness.push(t);
        }

        Distribution::new(thickness)
    }

    fn get_parry3d_vertices(vertices: &[Point]) -> Vec<Parry3dPoint<f64>> {
        vertices.iter().map(|p| Parry3dPoint::new(p.x, p.y, p.z)).collect()
    }

    fn get_epsilon(pv: &[Parry3dPoint<f64>]) -> f64 {
        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];

        for p in pv {
            for k in 0..3 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }

        let diag = (0..3).map(|k| (max[k] - min[k]).powi(2)).sum::<f64>().sqrt();
        let max_abs = (0..3).map(|k| min[k].abs().max(max[k].abs())).fold(0.0, f64::max);

        1e-9 * diag.max(max_abs)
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


    pub fn get_curvature_count(&self) -> usize {
        self.curvature.len()
    }

    pub fn get_nonfinite_curvature_count(&self) -> usize {
        self.curvature.n_nonfinite()
    }

    pub fn get_avg_curvature(&self) -> f64 {
        self.curvature.avg()
    }

    pub fn get_median_curvature(&self) -> f64 {
        self.curvature.median()
    }

    pub fn get_min_curvature(&self) -> f64 {
        self.curvature.min()
    }

    pub fn get_max_curvature(&self) -> f64 {
        self.curvature.max()
    }

    pub fn get_quantile_curvature(&self, q: usize) -> Result<f64, AnalysisError> {
        self.curvature.quantile(q)
    }

    pub fn get_fraction_curvature_below(&self, x: f64) -> usize {
        self.curvature.fraction_below(x)
    }


    pub fn get_triangle_thickness_count(&self) -> usize {
        self.thickness.len()
    }

    pub fn get_nonfinite_triangle_thickness_count(&self) -> usize {
        self.thickness.n_nonfinite()
    }

    pub fn get_avg_thickness(&self) -> f64 {
        self.thickness.avg()
    }

    pub fn get_median_thickness(&self) -> f64 {
        self.thickness.median()
    }

    pub fn get_min_thickness(&self) -> f64 {
        self.thickness.min()
    }

    pub fn get_max_thickness(&self) -> f64 {
        self.thickness.max()
    }

    pub fn get_quantile_thickness(&self, q: usize) -> Result<f64, AnalysisError> {
        self.thickness.quantile(q)
    }

    pub fn get_fraction_thickness_below(&self, x: f64) -> usize {
        self.thickness.fraction_below(x)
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

    //box with diferent length axis, x=1, y=2, z=3
    fn box_data() -> (Vec<Point>, Vec<[u32; 3]>) {
        let vertices = vec![
            Point::new(0.0, 0.0, 0.0), // 0
            Point::new(1.0, 0.0, 0.0), // 1
            Point::new(1.0, 2.0, 0.0), // 2
            Point::new(0.0, 2.0, 0.0), // 3
            Point::new(0.0, 0.0, 3.0), // 4
            Point::new(1.0, 0.0, 3.0), // 5
            Point::new(1.0, 2.0, 3.0), // 6
            Point::new(0.0, 2.0, 3.0), // 7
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

    fn geometry(vertices: Vec<Point>, triangles: Vec<[u32; 3]>) -> RegionGeometry {

        // La topología se construye desde un SurfaceMesh real
        let mut mesh = SurfaceMesh::new();
        for v in &vertices {
            mesh.add_vertex(*v);
        }
        for t in &triangles {
            mesh.add_triangle(*t).expect("Error produced adding a triangle");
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

    fn box_geometry() -> RegionGeometry {
        let (vertices, triangles) = box_data();
        geometry(vertices, triangles)
    }

    #[test]
    fn test_region_name_is_correct() {
        let geom = unit_cube_geometry();
        assert_eq!(geom.get_region_name(), "body");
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

    #[test]
    fn test_get_triangle_centroid() {
        let vertices = vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(3.0, 0.0, 0.0),
            Point::new(0.0, 3.0, 0.0),
        ];
        let triangle = [0, 1, 2];

        let centroid = RegionGeometry::get_triangle_centroid(&vertices, &triangle);

        assert_eq!(centroid.x, 1.0);
        assert_eq!(centroid.y, 1.0);
        assert_eq!(centroid.z, 0.0);
    }

    #[test]
    fn test_calculate_neighbor_curvature_for_triangles_with_same_centroid_is_none(){
        let c1 = Point::new(1.0, 1.0, 1.0);
        let c2 = Point::new(1.0, 1.0, 1.0); 
        let n1 = Point::new(0.0, 0.0, 1.0);
        let n2 = Point::new(0.0, 0.0, -1.0);

        let curvature = RegionGeometry::calculate_neighbor_curvature(c1, c2, n1, n2);
        assert!(curvature.is_none())    
    }

    #[test]
    fn test_calculate_neighbor_curvature_for_triangles_with_normal_zero_is_none(){
        let c1 = Point::new(0.0, 0.0, 0.0);
        let c2 = Point::new(1.0, 1.0, 1.0); 
        let n1 = Point::new(0.0, 0.0, 0.0);
        let n2 = Point::new(0.0, 0.0, -1.0);

        let curvature = RegionGeometry::calculate_neighbor_curvature(c1, c2, n1, n2);
        assert!(curvature.is_none())
    }

    #[test]

    fn test_calculate_neighbor_curvature_coplanar() {
        let c1 = Point::new(0.0, 0.0, 0.0);
        let c2 = Point::new(1.0, 0.0, 0.0); 
        // angle is 0
        let n1 = Point::new(0.0, 0.0, 1.0);
        let n2 = Point::new(0.0, 0.0, 1.0); 
        let curvature = RegionGeometry::calculate_neighbor_curvature(c1, c2, n1, n2);

        assert_eq!(curvature.unwrap(), 0.0);
    }

    #[test]
    fn test_calculate_neighbor_curvature_orthogonal() {
        let c1 = Point::new(0.0, 0.0, 0.0);
        let c2 = Point::new(2.0, 0.0, 0.0); 
        // angle is 90
        let n1 = Point::new(0.0, 0.0, 1.0);
        let n2 = Point::new(0.0, 1.0, 0.0);

        let curvature = RegionGeometry::calculate_neighbor_curvature(c1, c2, n1, n2);

        assert_eq!(curvature.unwrap(), 45.0);
    }

    fn create_flat_mesh() -> (Vec<Point>, Vec<[u32; 3]>, Topology) {
        let vertices = vec![
            Point::new(0.0, 0.0, 0.0), 
            Point::new(1.0, 0.0, 0.0), 
            Point::new(0.0, 1.0, 0.0), 
            Point::new(1.0, 1.0, 0.0), 
        ];
        let triangles = vec![
            [0, 1, 2],
            [1, 3, 2],
        ];

        let mut mesh = SurfaceMesh::new();
        for v in &vertices {
            mesh.add_vertex(*v);
        }
        for t in &triangles {
            mesh.add_triangle(*t).unwrap();
        }
        let topology = Topology::new(&mesh);

        (vertices, triangles, topology)
    }

    #[test]
    fn test_calculate_surface_curvature_flat_mesh() -> Result<(), AnalysisError>{
        let (vertices, triangles, topology) = create_flat_mesh();
        let range = 0..(triangles.len() as u32);

        let dist = RegionGeometry::calculate_surface_curvature(&vertices, &triangles, &range, &topology)?;

        assert_eq!(dist.len(), 2);
        assert_eq!(dist.n_nonfinite(), 0);
        assert_eq!(dist.avg(), 0.0);
        assert_eq!(dist.min(), 0.0);
        assert_eq!(dist.max(), 0.0);
        assert_eq!(dist.median(), 0.0);

        Ok(())
    } 

    fn create_right_angle_mesh() -> (Vec<Point>, Vec<[u32; 3]>, Topology) {
        let vertices = vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(1.0, 0.0, 0.0), 
            Point::new(0.0, 1.0, 0.0), 
            Point::new(0.0, 0.0, 1.0), 
        ];
        let triangles = vec![
            // Normal (0,0,1)
            [0, 1, 2], 
            // Normal (0,1,0)
            [0, 3, 1], 
        ];

        let mut mesh = SurfaceMesh::new();
        for v in &vertices {
            mesh.add_vertex(*v);
        }
        for t in &triangles {
            mesh.add_triangle(*t).unwrap();
        }
        let topology = Topology::new(&mesh);

        (vertices, triangles, topology)
    }

    #[test]
    fn test_calculate_surface_curvature_right_angle_mesh() -> Result<(), AnalysisError>{
        let (vertices, triangles, topology) = create_right_angle_mesh();
        let range = 0..(triangles.len() as u32);

        let dist = RegionGeometry::calculate_surface_curvature(&vertices, &triangles, &range, &topology)?;

        // centroide1 = (1/3, 1/3, 0)
        // centroide2 = (1/3, 0, 1/3)
        // distance = sqrt((0)^2 + (-1/3)^2 + (1/3)^2) = sqrt(2) / 3
        let expected_curvature = 90.0 / (2.0_f64.sqrt() / 3.0);

        assert_eq!(dist.len(), 2);
        assert_eq!(dist.n_nonfinite(), 0);
        assert!((dist.avg() - expected_curvature).abs() < 1e-13);
        assert!((dist.min() - expected_curvature).abs() < 1e-13);
        assert!((dist.max() - expected_curvature).abs() < 1e-13);
        Ok(())
    }

    #[test]
    fn test_region_geometry_curvature_getters() -> Result<(), AnalysisError>{
        let (vertices, triangles, topology) = create_right_angle_mesh();
        let region = Region::new(&"reguin".to_string(), 0, triangles.len() as u32);

        let geom = RegionGeometry::new(&vertices, &triangles, &region, &topology)?;
        
        // centroide1 = (1/3, 1/3, 0)
        // centroide2 = (1/3, 0, 1/3)
        // distance = sqrt((0)^2 + (-1/3)^2 + (1/3)^2) = sqrt(2) / 3
        let expected_curvature = 90.0 / (2.0_f64.sqrt() / 3.0);

        assert_eq!(geom.get_curvature_count(), 2);
        assert_eq!(geom.get_nonfinite_curvature_count(), 0);
        assert!((geom.get_avg_curvature() - expected_curvature).abs() < 1e-13);
        assert_eq!(geom.get_min_curvature() - geom.get_max_curvature(), 0.0);
        assert_eq!(geom.get_quantile_curvature(50).unwrap(), geom.get_median_curvature());
        assert_eq!(geom.get_fraction_curvature_below(100.0), 0);
        assert_eq!(geom.get_fraction_curvature_below(191.0), 100);
        Ok(())
    }


    fn test_cube_thickness_count() {
        let geom = box_geometry();
        assert_eq!(geom.get_triangle_thickness_count(), 12);
        assert_eq!(geom.get_nonfinite_triangle_thickness_count(), 0);
    }

    #[test]
    fn test_cube_thickness_stats() {
        let geom = box_geometry();

        assert!((geom.get_min_thickness() - 1.0).abs() < TOLERANCE);
        assert!((geom.get_max_thickness() - 3.0).abs() < TOLERANCE);

        // 4 thicknesss of distance 1, 2 and 3
        let expected_avg = ((1.0 * 4.0) + (2.0 * 4.0) + (3.0 * 4.0)) / 12.0;
        assert!((geom.get_avg_thickness() - expected_avg).abs() < TOLERANCE);

        // Ordered: 4 times 1, 4 times 2, 4 times 3, median falls into 2
        assert!((geom.get_median_thickness() - 2.0).abs() < TOLERANCE);
    }

    #[test]
    fn test_quantile_thickness_returns_quantiles_properly() -> Result<(), AnalysisError>{
        let geom = box_geometry();

        // lower 33% of thicknesss length is 1
        assert!((geom.get_quantile_thickness(0)? - 1.0).abs() < TOLERANCE);
        assert!((geom.get_quantile_thickness(10)? - 1.0).abs() < TOLERANCE);
        assert!((geom.get_quantile_thickness(30)? - 1.0).abs() < TOLERANCE);
    
        // middle 33% of thicknesss length is 2
        assert!((geom.get_quantile_thickness(37)? - 2.0).abs() < TOLERANCE);
        assert!((geom.get_quantile_thickness(50)? - 2.0).abs() < TOLERANCE);
        assert!((geom.get_quantile_thickness(65)? - 2.0).abs() < TOLERANCE);

        // upper 33% of thickness length is 3
        assert!((geom.get_quantile_thickness(73)? - 3.0).abs() < TOLERANCE);
        assert!((geom.get_quantile_thickness(85)? - 3.0).abs() < TOLERANCE);
        assert!((geom.get_quantile_thickness(95)? - 3.0).abs() < TOLERANCE);
        
        Ok(())
    }

    #[test]
    fn test_quantile_thickness_out_of_range() {
        let geom = box_geometry();
        assert!(geom.get_quantile_thickness(101).is_err());
    }

    #[test]
    fn test_fraction_thickness_returns_fraction_thickness_properly() {
        let geom = box_geometry();

        // There are now thicknesss shorter than 0.5
        assert_eq!(geom.get_fraction_thickness_below(0.5), 0);

        // 1.2 between 1.0 y sqrt(2): only 12 thicknesss of length 1
        assert_eq!(geom.get_fraction_thickness_below(2.5), 66);

        // No thicknesss with length over 4
        assert_eq!(geom.get_fraction_thickness_below(4.0), 100);
    }
}

