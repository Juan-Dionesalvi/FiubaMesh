use super::distribution::Distribution;
use super::analysis_errors::AnalysisError;
use crate::mesh::Point;
use std::ops::Range;

use parry3d_f64::{math::Point as Parry3dPoint, query::{Ray, RayCast}, shape::TriMesh,};


pub fn calculate_thickness(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>) -> Result<Distribution, AnalysisError> {
    let start = range.start as usize;
    let end = range.end as usize;
    
    let pv = get_parry3d_vertices(vertices);
    
    let mesh = TriMesh::new(pv, triangles.to_vec());
    let pv = mesh.vertices();

    let eps = get_epsilon(pv);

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


#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{SurfaceMesh, Topology, Region};
    use crate::analysis::region_geometry::RegionGeometry;

    const TOLERANCE: f64 = 1e-9;

    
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

    fn box_geometry() -> RegionGeometry {
        let (vertices, triangles) = box_data();
        geometry(vertices, triangles)
    }


    #[test]
    fn test_cube_thickness_count() {
        let geom = box_geometry();
        let thickness = geom.get_thickness();
        assert_eq!(thickness.len(), 12);
        assert_eq!(thickness.n_nonfinite(), 0);
    }

    #[test]
    fn test_cube_thickness_stats() {
        let geom = box_geometry();
        let thickness = geom.get_thickness();

        assert!((thickness.min() - 1.0).abs() < TOLERANCE);
        assert!((thickness.max() - 3.0).abs() < TOLERANCE);

        // 4 thicknesss of distance 1, 2 and 3
        let expected_avg = ((1.0 * 4.0) + (2.0 * 4.0) + (3.0 * 4.0)) / 12.0;
        assert!((thickness.avg() - expected_avg).abs() < TOLERANCE);

        // Ordered: 4 times 1, 4 times 2, 4 times 3, median falls into 2
        assert!((thickness.median() - 2.0).abs() < TOLERANCE);
    }

    #[test]
    fn test_quantile_thickness_returns_quantiles_properly() -> Result<(), AnalysisError>{
        let geom = box_geometry();
        let thickness = geom.get_thickness();

        // lower 33% of thicknesss length is 1
        assert!((thickness.quantile(0)? - 1.0).abs() < TOLERANCE);
        assert!((thickness.quantile(10)? - 1.0).abs() < TOLERANCE);
        assert!((thickness.quantile(30)? - 1.0).abs() < TOLERANCE);
    
        // middle 33% of thicknesss length is 2
        assert!((thickness.quantile(37)? - 2.0).abs() < TOLERANCE);
        assert!((thickness.quantile(50)? - 2.0).abs() < TOLERANCE);
        assert!((thickness.quantile(65)? - 2.0).abs() < TOLERANCE);

        // upper 33% of thickness length is 3
        assert!((thickness.quantile(73)? - 3.0).abs() < TOLERANCE);
        assert!((thickness.quantile(85)? - 3.0).abs() < TOLERANCE);
        assert!((thickness.quantile(95)? - 3.0).abs() < TOLERANCE);
        
        Ok(())
    }

    #[test]
    fn test_quantile_thickness_out_of_range() {
        let geom = box_geometry();
        let thickness = geom.get_thickness();
        assert!(thickness.quantile(101).is_err());
    }

    #[test]
    fn test_fraction_thickness_returns_fraction_thickness_properly() {
        let geom = box_geometry();
        let thickness = geom.get_thickness();

        // There are now thicknesss shorter than 0.5
        assert_eq!(thickness.fraction_below(0.5), 0);

        // 1.2 between 1.0 y sqrt(2): only 12 thicknesss of length 1
        assert_eq!(thickness.fraction_below(2.5), 66);

        // No thicknesss with length over 4
        assert_eq!(thickness.fraction_below(4.0), 100);
    }
}