use super::distribution::Distribution;
use super::analysis_errors::AnalysisError;
use crate::mesh::Point;
use std::ops::Range;

use parry3d_f64::{math::Point as Parry3dPoint, query::{Ray, RayCast}, shape::TriMesh,};


// Returns a distribution with the region's thickness
// Returns None if the geometry has no thickness
pub fn calculate_thickness(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>) -> Option<Distribution> {
    match distance_to_nearest_surface_along_normal(vertices, triangles, range, -1.0) {
        Ok(distribution) => Some(distribution),
        Err(_) => None
    }
}

// Returns a distribution with the region's gap
// Returns None if the geometry has no gap
pub fn calculate_gap(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>) -> Option<Distribution>{
    match distance_to_nearest_surface_along_normal(vertices, triangles, range, 1.0) {
        Ok(distribution) => Some(distribution),
        Err(_) => None
    }
}

// Computes, for every triangle in `range`, the distance from its centroid to the
// nearest surface of the whole mesh, travelling along the triangle's normal,
// and returns the resulting distribution.
// sign selects the direction: `1.0` follows the normal (outwards, assuming
// outward-facing triangles) and `-1.0` goes against it (inwards).
// Fails if the distribution cannot be built from the results.
pub fn distance_to_nearest_surface_along_normal(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>, sign: f64) -> Result<Distribution, AnalysisError> {
    let start = range.start as usize;
    let end = range.end as usize;
    
    let pv = get_parry3d_vertices(vertices);
    
    let mesh = TriMesh::new(pv, triangles.to_vec());
    let pv = mesh.vertices();

    let eps = get_epsilon(pv);

    let mut result = Vec::with_capacity(end - start);

    for &[i, j, k] in &triangles[start..end] {
        let a = pv[i as usize];
        let b = pv[j as usize];
        let c = pv[k as usize];

        let Some(n) = (b - a).cross(&(c - a)).try_normalize(1e-300) else {
            result.push(f64::NAN); // degenerated triangle
            continue;
        };

        let direction = n * sign;
        let centroid = Parry3dPoint::from((a.coords + b.coords + c.coords) / 3.0);
        let ray = Ray::new(centroid + direction * eps, direction);

        let t = match mesh.cast_local_ray(&ray, f64::MAX, false) {
            Some(t) => t + eps,
            None => f64::NAN,
        };
        result.push(t);
    }

    Distribution::new(result)
}

// Converts the points in vertices into the Parry3dPoint type 
// Returns the vector casted into a Parry3dPoint vector
fn get_parry3d_vertices(vertices: &[Point]) -> Vec<Parry3dPoint<f64>> {
    vertices.iter().map(|p| Parry3dPoint::new(p.x, p.y, p.z)).collect()
}

/// Returns a displacement scaled to the size and position of the mesh:
/// `1e-9 * max(bbox diagonal, largest absolute coordinate)`
/// Used to offset ray origins so that a ray does not hit the triangle it starts from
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
        let thickness = match geom.get_thickness() {
            Some(dist) => dist,
            None => panic!("The geometry has no thickness"), 
        };
        assert_eq!(thickness.len(), 12);
        assert_eq!(thickness.n_nonfinite(), 0);
    }

    #[test]
    fn test_cube_thickness_stats() {
        let geom = box_geometry();
        let thickness = match geom.get_thickness() {
            Some(dist) => dist,
            None => panic!("The geometry has no thickness"), 
        };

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
        let thickness = match geom.get_thickness() {
            Some(dist) => dist,
            None => panic!("The geometry has no thickness"), 
        };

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
        let thickness = match geom.get_thickness() {
            Some(dist) => dist,
            None => panic!("The geometry has no thickness"), 
        };
        assert!(thickness.quantile(101).is_err());
    }

    #[test]
    fn test_fraction_thickness_returns_fraction_thickness_properly() {
        let geom = box_geometry();
        let thickness = match geom.get_thickness() {
            Some(dist) => dist,
            None => panic!("The geometry has no thickness"), 
        };

        // There are now thicknesss shorter than 0.5
        assert_eq!(thickness.fraction_below(0.5), 0);

        // 1.2 between 1.0 y sqrt(2): only 12 thicknesss of length 1
        assert_eq!(thickness.fraction_below(2.5), 66);

        // No thicknesss with length over 4
        assert_eq!(thickness.fraction_below(4.0), 100);
    }

    fn square_data() -> (Vec<Point>, Vec<[u32; 3]>) {
        let vertices = vec![
            Point::new(0.0, 0.0, 0.0), // 0
            Point::new(1.0, 0.0, 0.0), // 1
            Point::new(1.0, 2.0, 0.0), // 2
            Point::new(0.0, 2.0, 0.0), // 3
        ];

        let triangles = vec![
            [0, 2, 1], [0, 3, 2], // (z = 0)
        ];

        (vertices, triangles)
    }

    fn no_thickness_geometry() -> RegionGeometry {
        let (vertices, triangles) = square_data();
        geometry(vertices, triangles)
    }

    #[test]
    fn test_geometry_with_no_thickness_has_no_thickness() {
        let geom = no_thickness_geometry();
        assert!(geom.get_thickness().is_none());
    }

    /// two boxes like the ones from the function box_data() 
    /// moved in x so they are separated by a distnace d
    /// all triangles belong to the same region 
    fn two_boxes_data(d: f64) -> (Vec<Point>, Vec<[u32; 3]>) {
        let (vertices, triangles) = box_data();
        let dx = 1.0 + d; // the box has length 1 in x

        let mut v = vertices.clone();
        v.extend(vertices.iter().map(|p| Point::new(p.x + dx, p.y, p.z)));

        let mut t = triangles.clone();
        t.extend(triangles.iter().map(|&[a, b, c]| [a + 8, b + 8, c + 8]));

        (v, t)
    }

    fn two_boxes_geometry(d: f64) -> RegionGeometry{
        let (vertices, triangles) = two_boxes_data(d);
        geometry(vertices, triangles)
    } 


    #[test]
    fn test_gap_single_box_has_no_gap() -> Result<(), AnalysisError> {
        let geom = box_geometry();
        let gap = geom.get_gap();

        assert!(gap.is_none());
        Ok(())
    }

    #[test]
    fn test_two_boxes_gap_stats() {
        let d = 0.5;
        let geom = two_boxes_geometry(d);
        let gap = geom.get_gap().expect("Two boxes should have a gap");
        
        assert!((gap.min() - d).abs() < TOLERANCE);
        assert!((gap.max() - d).abs() < TOLERANCE);
        assert!((gap.avg() - d).abs() < TOLERANCE);
        assert!((gap.median() - d).abs() < TOLERANCE);
    }

    #[test]
    fn test_two_boxes_gap_scales_with_distance() {
        for &d in &[1e-6, 1e-3, 0.5, 10.0] {
            let geom = two_boxes_geometry(d);
            let gap = geom.get_gap().expect("Two boxes should have a gap");

            assert!((gap.min() - d).abs() < TOLERANCE, "failed with d = {d}");
            assert!((gap.max() - d).abs() < TOLERANCE, "failed with d = {d}");
        }
    }

    #[test]
    fn test_two_boxes_quantile_and_fraction_gap() -> Result<(), AnalysisError> {
        let geom = two_boxes_geometry(0.5);
        let gap = geom.get_gap().expect("Two boxes should have a gap");

        assert!((gap.quantile(0)? - 0.5).abs() < TOLERANCE);
        assert!((gap.quantile(50)? - 0.5).abs() < TOLERANCE);
        assert!((gap.quantile(100)? - 0.5).abs() < TOLERANCE);

        assert_eq!(gap.fraction_below(0.4), 0);
        assert_eq!(gap.fraction_below(0.6), 100);

        Ok(())
    }

    fn four_boxes_data(d1: f64, d2: f64, d3: f64) -> (Vec<Point>, Vec<[u32; 3]>) {
        let (vertices, triangles) = box_data();

        let offsets = [0.0, 1.0 + d1, 2.0 + d1 + d2, 3.0 + d1 + d2 + d3];

        let mut v = Vec::new();
        let mut t = Vec::new();
        for (i, dx) in offsets.iter().enumerate() {
            let base = (i * 8) as u32;
            v.extend(vertices.iter().map(|p| Point::new(p.x + dx, p.y, p.z)));
            t.extend(triangles.iter().map(|&[a, b, c]| [a + base, b + base, c + base]));
        }

        (v, t)
    }

    // gaps: 0.5 (box 1-2), 1.0 (box 2-3), 2.0 (box 3-4)
    fn four_boxes_geometry() -> RegionGeometry {
        let (vertices, triangles) = four_boxes_data(0.5, 1.0, 2.0);
        geometry(vertices, triangles)
    }

    #[test]
    fn test_four_boxes_gap_count() {
        let geom = four_boxes_geometry();
        let gap = geom.get_gap().expect("Four boxes should have a gap");

        // 4 facing triangles for each of the 3 gaps, the other 36 see nothing
        assert_eq!(gap.len(), 12);
        assert_eq!(gap.n_nonfinite(), 36);
    }

    #[test]
    fn test_four_boxes_gap_stats() {
        let geom = four_boxes_geometry();
        let gap = geom.get_gap().expect("Four boxes should have a gap");

        assert!((gap.min() - 0.5).abs() < TOLERANCE);
        assert!((gap.max() - 2.0).abs() < TOLERANCE);

        let expected_avg = ((0.5 * 4.0) + (1.0 * 4.0) + (2.0 * 4.0)) / 12.0;
        assert!((gap.avg() - expected_avg).abs() < TOLERANCE);

        assert!((gap.median() - 1.0).abs() < TOLERANCE);
    }

     #[test]
    fn test_four_boxes_quantile() -> Result<(), AnalysisError> {
        let geom = four_boxes_geometry();
        let gap = geom.get_gap().expect("Four boxes should have a gap");

        assert!((gap.quantile(10)? - 0.5).abs() < TOLERANCE);
        assert!((gap.quantile(50)? - 1.0).abs() < TOLERANCE);
        assert!((gap.quantile(90)? - 2.0).abs() < TOLERANCE);
        Ok(())
    }

    #[test]
    fn test_four_boxes_quantile_and_fraction_gap() -> Result<(), AnalysisError> {
        let geom = four_boxes_geometry();
        let gap = geom.get_gap().expect("Four boxes should have a gap");
        
        assert_eq!(gap.fraction_below(0.25), 0);
        assert_eq!(gap.fraction_below(0.75), 33);
        assert_eq!(gap.fraction_below(1.5), 66);
        assert_eq!(gap.fraction_below(2.5), 100);
        Ok(())
    }
}