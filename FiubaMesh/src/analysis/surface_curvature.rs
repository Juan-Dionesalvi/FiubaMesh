use super::distribution::Distribution;
use super::analysis_errors::AnalysisError;
use crate::mesh::{Point, Topology};
use std::ops::Range;

pub fn calculate_surface_curvature(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>, topology: &Topology) -> Result<Distribution, AnalysisError> {
    let mut raw_data:Vec<f64> = Vec::new();
    let neighbors = &topology.neighbors;
    let mut invalid_neighbors_count = 0;

    for triangle in range.clone() {
        let t1 = triangles[triangle as usize];
        let n1 = get_triangle_normal_vector(vertices, &t1);
        let c1 = get_triangle_centroid(vertices, &t1);
        let mut curvature = 0.0;
        let mut valid_neighbors = 0;
        for neighbor in neighbors[triangle as usize].iter() {

            let t2 = triangles[*neighbor as usize];
            let n2 = get_triangle_normal_vector(vertices, &t2);
            let c2 = get_triangle_centroid(vertices, &t2);

            if let Some(neighbor_curvature) = calculate_neighbor_curvature(c1, c2, n1, n2) {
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


#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{SurfaceMesh, Region};
    use crate::analysis::region_geometry::RegionGeometry;
    
    #[test]
    fn test_get_triangle_centroid() {
        let vertices = vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(3.0, 0.0, 0.0),
            Point::new(0.0, 3.0, 0.0),
        ];
        let triangle = [0, 1, 2];

        let centroid = get_triangle_centroid(&vertices, &triangle);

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

        let curvature = calculate_neighbor_curvature(c1, c2, n1, n2);
        assert!(curvature.is_none())    
    }

    #[test]
    fn test_calculate_neighbor_curvature_for_triangles_with_normal_zero_is_none(){
        let c1 = Point::new(0.0, 0.0, 0.0);
        let c2 = Point::new(1.0, 1.0, 1.0); 
        let n1 = Point::new(0.0, 0.0, 0.0);
        let n2 = Point::new(0.0, 0.0, -1.0);

        let curvature = calculate_neighbor_curvature(c1, c2, n1, n2);
        assert!(curvature.is_none())
    }

    #[test]
    fn test_calculate_neighbor_curvature_coplanar() {
        let c1 = Point::new(0.0, 0.0, 0.0);
        let c2 = Point::new(1.0, 0.0, 0.0); 
        // angle is 0
        let n1 = Point::new(0.0, 0.0, 1.0);
        let n2 = Point::new(0.0, 0.0, 1.0); 
        let curvature = calculate_neighbor_curvature(c1, c2, n1, n2);

        assert_eq!(curvature.unwrap(), 0.0);
    }

    #[test]
    fn test_calculate_neighbor_curvature_orthogonal() {
        let c1 = Point::new(0.0, 0.0, 0.0);
        let c2 = Point::new(2.0, 0.0, 0.0); 
        // angle is 90
        let n1 = Point::new(0.0, 0.0, 1.0);
        let n2 = Point::new(0.0, 1.0, 0.0);

        let curvature = calculate_neighbor_curvature(c1, c2, n1, n2);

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

        let dist = calculate_surface_curvature(&vertices, &triangles, &range, &topology)?;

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

        let dist = calculate_surface_curvature(&vertices, &triangles, &range, &topology)?;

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
}