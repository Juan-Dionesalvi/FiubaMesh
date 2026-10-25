use parry3d_f64::na::DimDiff;

use super::distribution::Distribution;
use super::analysis_errors::AnalysisError;
use crate::analysis::thickness::calculate_gap;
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
    gap: Option<Distribution>,
}

impl RegionGeometry {
    pub fn new (vertices: &[Point], triangles: &[[u32; 3]], region: &Region, topology: &Topology) -> Result<RegionGeometry, AnalysisError> {
        Ok(RegionGeometry {
            name: region.name.clone(),
            area: calculate_area(vertices, triangles, &region.tris),
            edge_length: calculate_edge_length(vertices, triangles, &region.tris, topology)?,
            curvature: calculate_surface_curvature(vertices, triangles, &region.tris, topology)?, 
            thickness: calculate_thickness(vertices, triangles, &region.tris)?,
            gap: calculate_gap(vertices, triangles, &region.tris),
        })
    }

    pub fn get_region_name(&self) -> &str {
        &self.name
    }

    pub fn get_area(&self) -> f64 {
        self.area
    }

    pub fn get_edge_length(&self) -> &Distribution {
        &self.edge_length
    }

    pub fn get_curvature(&self) -> &Distribution {
        &self.curvature
    }

    pub fn get_thickness(&self) -> &Distribution {
        &self.thickness
    }

    pub fn get_gap(&self) -> Option<&Distribution> {
        self.gap.as_ref()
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
    fn test_cube_area_is_calculated_correctly() {
        let geom = unit_cube_geometry();
        assert!((geom.area - 6.0).abs() < TOLERANCE);
    }
}

