use super::distribution::Distribution;
use super::analysis_errors::AnalysisError;
use crate::mesh::{Point, Region, Topology};

use super::region_area::calculate_area;
use super::edge_length::calculate_edge_length;
use super::surface_curvature::calculate_surface_curvature;
use super::thickness::calculate_thickness;

pub struct RegionGeometry {
    name: String,
    area: f64,
    edge_length: Distribution,
    curvature: Distribution,
    thickness: Distribution,
}

impl RegionGeometry {
    pub fn new (vertices: &[Point], triangles: &[[u32; 3]], region: &Region, topology: &Topology) -> Result<RegionGeometry, AnalysisError> {
        Ok(RegionGeometry {
            name: region.name.clone(),
            area: calculate_area(vertices, triangles, &region.tris),
            edge_length: calculate_edge_length(vertices, triangles, &region.tris, topology)?,
            curvature: calculate_surface_curvature(vertices, triangles, &region.tris, topology)?, 
            thickness: calculate_thickness(vertices, triangles, &region.tris)?,
        })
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
}

