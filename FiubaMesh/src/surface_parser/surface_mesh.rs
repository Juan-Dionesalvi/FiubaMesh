use crate::surface_parser::{MeshError, Point};

use super::region::Region;

/// Esta estructura almacena la superficie leída del archivo .stl.
/// En vertices guarda un vector de puntos. Cada punto es guardado una sola vez.
/// En triangles se guardan los triángulos. Cada triangulo tiene un vector con los índices de la posición de los puntos que lo conforman en el vector de vertices.
/// En regiones se guarda informacion de cada una de las regiones del archivo .stl.
#[derive(Debug)]
pub struct SurfaceMesh {
    pub vertices: Vec<Point>,
    pub triangles: Vec<[u32; 3]>,
    pub regions: Vec<Region>,
}

impl SurfaceMesh {
    pub fn new() -> Self {
        Self {
            vertices: Vec::new(),
            triangles: Vec::new(),
            regions: Vec::new(),
        }
    }

    /// Appends a vertex to the mesh and returns its assigned index
    pub fn add_vertex(&mut self, point: Point) -> u32 {
        let index = self.vertices.len() as u32;
        self.vertices.push(point);
        index
    }

    /// Validates that all vertex indices in 'triangle' exist within bounds and that
    /// no two vertices are identical (preventing degenerate triangles).
    fn validate_triangle(&self, triangle: &[u32; 3]) -> Result<(), MeshError> {
        let num_verts = self.vertices.len() as u32;
        if triangle[0] >= num_verts || triangle[1] >= num_verts || triangle[2] >= num_verts {
            return Err(MeshError::IndexOutOfBounds {
                triangle: *triangle,
                total_vertices: num_verts,
            });
        }

        if triangle[0] == triangle[1] || triangle[1] == triangle[2] || triangle[2] == triangle[0] {
            return Err(MeshError::DegenerateTriangle {
                triangle: *triangle,
            });
        }
        Ok(())
    }

    /// Validates and appends a triangle to the mesh, returning its assigned index
    pub fn add_triangle(&mut self, triangle: [u32; 3]) -> Result<u32, MeshError> {
        self.validate_triangle(&triangle)?;

        let idx = self.triangles.len() as u32;
        self.triangles.push(triangle);
        Ok(idx)
    }

    /// Appends a new region to the mesh
    pub fn add_region(&mut self, region: Region) {
        self.regions.push(region);
    }

    pub fn num_triangles(&self) -> u32 {
        self.triangles.len() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_surface_mesh_is_empty() {
        let mesh = SurfaceMesh::new();
        assert!(mesh.vertices.is_empty());
        assert!(mesh.triangles.is_empty());
        assert!(mesh.regions.is_empty());
        assert_eq!(mesh.num_triangles(), 0);
    }

    #[test]
    fn test_add_vertex_returns_correct_index() {
        let mut mesh = SurfaceMesh::new();
        let idx0 = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let idx1 = mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        let idx2 = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));

        assert_eq!(idx0, 0);
        assert_eq!(idx1, 1);
        assert_eq!(idx2, 2);
        assert_eq!(mesh.vertices.len(), 3);
    }

    #[test]
    fn test_add_triangle_increments_count() {
        let mut mesh = SurfaceMesh::new();
        let v0 = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let v1 = mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        let v2 = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));

        match mesh.add_triangle([v0, v1, v2]) {
            Err(_) => assert!(false),
            Ok(tri_idx) => {
                assert_eq!(tri_idx, 0);
                assert_eq!(mesh.num_triangles(), 1);
                assert_eq!(mesh.triangles[0], [0, 1, 2]);
            }
        }
    }

    #[test]
    fn test_add_triangle_out_of_bounds_fails() {
        let mut mesh = SurfaceMesh::new();
        mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(1.0, 0.0, 0.0));

        match mesh.add_triangle([0, 1, 2]) {
            Err(MeshError::IndexOutOfBounds { .. }) => assert!(true),
            Err(_) => assert!(false),
            Ok(_) => assert!(false),
        }
    }

    #[test]
    fn test_add_degenerate_triangle_fails() {
        let mut mesh = SurfaceMesh::new();
        mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(1.0, 0.0, 0.0));

        match mesh.add_triangle([0, 0, 1]) {
            Err(MeshError::DegenerateTriangle { .. }) => assert!(true),
            Err(_) => assert!(false),
            Ok(_) => assert!(false),
        }
    }

    #[test]
    fn test_precision_preservation_in_mesh() {
        let mut mesh = SurfaceMesh::new();
        let high_prec_coord = Point::new(
            0.0284444446623325348,
            0.021498428657650948,
            -5.26598108561314e-18,
        );

        let idx = mesh.add_vertex(high_prec_coord);
        assert_eq!(mesh.vertices[idx as usize].x, 0.0284444446623325348);
        assert_eq!(mesh.vertices[idx as usize].y, 0.021498428657650948);
        assert_eq!(mesh.vertices[idx as usize].z, -5.26598108561314e-18);
    }
}
