use std::collections::HashMap;

use crate::mesh::MeshError;
use serde::{Serialize, Deserialize};

use super::surface_mesh::SurfaceMesh;
#[derive(Serialize, Deserialize, Debug)]
pub struct Topology {
    pub neighbors: Vec<[u32; 3]>,
}

#[derive(Hash, PartialEq, Eq)]
struct EdgeKey(u32, u32);

impl EdgeKey {
    fn new(u: u32, v: u32) -> Self {
        if u < v { Self(u, v) } else { Self(v, u) }
    }
}

impl Topology {
    fn build_edge_map(mesh: &SurfaceMesh) -> HashMap<EdgeKey, Vec<(usize, usize)>> {
        let mut edge_map: HashMap<EdgeKey, Vec<(usize, usize)>> = HashMap::new();

        for (tri_idx, tri) in mesh.triangles.iter().enumerate() {
            let edges = [
                EdgeKey::new(tri[0], tri[1]),
                EdgeKey::new(tri[1], tri[2]),
                EdgeKey::new(tri[2], tri[0]),
            ];

            for (edge_idx, key) in edges.into_iter().enumerate() {
                edge_map.entry(key).or_default().push((tri_idx, edge_idx));
            }
        }

        edge_map
    }

    fn connect_neighbors(
        mesh: &SurfaceMesh,
        edge_map: HashMap<EdgeKey, Vec<(usize, usize)>>,
    ) -> Result<Vec<[u32; 3]>, MeshError> {
        let mut neighbors = vec![[u32::MAX; 3]; mesh.num_triangles() as usize];

        for (edge_key, tri_refs) in edge_map {
            if tri_refs.len() != 2 {
                return Err(MeshError::IncorrectEdge {
                    v1: edge_key.0,
                    v2: edge_key.1,
                    count: tri_refs.len(),
                });
            }

            let (first_tir_idx, first_edge_idx) = tri_refs[0];
            let (second_tri_idx, second_edge_idx) = tri_refs[1];

            neighbors[first_tir_idx][first_edge_idx] = second_tri_idx as u32;
            neighbors[second_tri_idx][second_edge_idx] = first_tir_idx as u32;
        }

        Ok(neighbors)
    }

    pub fn new(mesh: &SurfaceMesh) -> Result<Self, MeshError> {
        let edge_map = Self::build_edge_map(mesh);
        let neighbors = Self::connect_neighbors(mesh, edge_map)?;

        Ok(Self { neighbors })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{MeshError, SurfaceMesh, Point};

    #[test]
    fn test_empty_mesh_topology() {
        let mesh = SurfaceMesh::new();
        match Topology::new(&mesh) {
            Err(_) => assert!(false),
            Ok(topo) => assert!(topo.neighbors.is_empty()),
        }
    }

    #[test]
    fn test_valid_closed_geometry() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();

        let v0 = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let v1 = mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        let v2 = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        let v3 = mesh.add_vertex(Point::new(0.0, 0.0, 1.0));

        mesh.add_triangle([v0, v1, v2])?;
        mesh.add_triangle([v0, v2, v3])?;
        mesh.add_triangle([v0, v3, v1])?;
        mesh.add_triangle([v1, v3, v2])?;

        let topo = Topology::new(&mesh)?;

        let expected_neighbors = vec![[2, 3, 1], [0, 3, 2], [1, 3, 0], [2, 1, 0]];
        assert!(topo.neighbors.len() == 4);
        assert!(topo.neighbors == expected_neighbors);
        Ok(())
    }

    #[test]
    fn test_open_surface_rejected() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();

        let v0 = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let v1 = mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        let v2 = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        let v3 = mesh.add_vertex(Point::new(0.0, 0.0, 1.0));

        mesh.add_triangle([v0, v1, v2])?;
        mesh.add_triangle([v0, v1, v3])?;

        match Topology::new(&mesh) {
            Err(MeshError::IncorrectEdge { .. }) => assert!(true),
            Err(_) => assert!(false),
            Ok(_) => assert!(false),
        }
        Ok(())
    }

    #[test]
    fn test_invalid_multiple_shared_edge_rejected() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();

        let v0 = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let v1 = mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        let v2 = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        let v3 = mesh.add_vertex(Point::new(0.0, 0.0, 1.0));
        let v4 = mesh.add_vertex(Point::new(0.0, -1.0, 0.0));

        mesh.add_triangle([v0, v1, v2])?;
        mesh.add_triangle([v0, v1, v3])?;
        mesh.add_triangle([v1, v2, v3])?;
        mesh.add_triangle([v0, v2, v3])?;
        mesh.add_triangle([v0, v2, v4])?;
        mesh.add_triangle([v0, v3, v4])?;
        mesh.add_triangle([v2, v3, v4])?;

        match Topology::new(&mesh) {
            Err(MeshError::IncorrectEdge { .. }) => assert!(true),
            Err(_) => assert!(false),
            Ok(_) => assert!(false),
        }
        Ok(())
    }

    #[test]
    fn test_valid_shape_accepted() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();

        let v0 = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let v1 = mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        let v2 = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        let v3 = mesh.add_vertex(Point::new(0.0, 0.0, 1.0));
        let v4 = mesh.add_vertex(Point::new(0.0, -1.0, 0.0));

        mesh.add_triangle([v0, v1, v2])?;
        mesh.add_triangle([v0, v1, v3])?;
        mesh.add_triangle([v1, v2, v3])?;
        mesh.add_triangle([v0, v2, v4])?;
        mesh.add_triangle([v0, v3, v4])?;
        mesh.add_triangle([v2, v3, v4])?;

        let topo = Topology::new(&mesh)?;
        assert!(topo.neighbors.len() == 6);
        Ok(())
    }
}
