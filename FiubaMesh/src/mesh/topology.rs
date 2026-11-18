use std::collections::HashMap;

use super::surface_mesh::SurfaceMesh;

pub struct Topology {
    pub neighbors: Vec<Vec<u32>>,
}

#[derive(Hash, PartialEq, Eq)]
struct EdgeKey(u32, u32);

impl EdgeKey {
    fn new(u: u32, v: u32) -> Self {
        if u < v { Self(u, v) } else { Self(v, u) }
    }
}

impl Topology {
    /// Creates and returns the three 'EdgeKey' identifiers corresponding to a triangle's edges
    fn get_edgekeys_from_triangle(triangle: &[u32; 3]) -> [EdgeKey; 3] {
        [
            EdgeKey::new(triangle[0], triangle[1]),
            EdgeKey::new(triangle[1], triangle[2]),
            EdgeKey::new(triangle[2], triangle[0]),
        ]
    }

    /// Builds a hash map associating each edge key with a list of indices of the triangles that share it
    fn build_edge_map(mesh: &SurfaceMesh) -> HashMap<EdgeKey, Vec<usize>> {
        let mut edge_map: HashMap<EdgeKey, Vec<usize>> = HashMap::new();

        for (tri_idx, tri) in mesh.triangles.iter().enumerate() {
            let edges = Self::get_edgekeys_from_triangle(tri);

            for key in edges.into_iter() {
                edge_map.entry(key).or_default().push(tri_idx);
            }
        }

        edge_map
    }

    /// Checks whether two triangles have different vertex sets
    fn tris_are_diferent(tri1: &usize, tri2: &usize, mesh: &SurfaceMesh) -> bool {
        let mut tria1 = mesh.triangles[*tri1];
        let mut tria2 = mesh.triangles[*tri2];
        tria1.sort();
        tria2.sort();
        if tria1[0] == tria2[0] {
            if tria1[1] == tria2[1] {
                if tria1[2] == tria2[2] {
                    return false;
                }
            }   
        }
        true
    }

    /// Builds an adjacency list where each entry contains the indices of neighboring triangles
    /// sharing an edge with the triangle at that index
    fn connect_neighbors(
        mesh: &SurfaceMesh,
        edge_map: HashMap<EdgeKey, Vec<usize>>,
    ) -> Vec<Vec<u32>> {
        let mut neighbors = vec![Vec::new(); mesh.num_triangles() as usize];

        for (_, tri_refs) in edge_map {
            for tri in tri_refs.iter() {
                for another_tri in tri_refs.iter() {
                    if tri != another_tri && Self::tris_are_diferent(tri, another_tri, mesh){
                        neighbors[*tri].push(*another_tri as u32);
                    }
                }
            }
        }

        neighbors
    }

    pub fn new(mesh: &SurfaceMesh) -> Self {
        let edge_map = Self::build_edge_map(mesh);
        let neighbors = Self::connect_neighbors(mesh, edge_map);

        Self { neighbors }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{MeshError, Point, SurfaceMesh};

    #[test]
    fn test_empty_mesh_topology() {
        let mesh = SurfaceMesh::new();
        let topo = Topology::new(&mesh);
        assert!(topo.neighbors.is_empty());
    }

    #[test]
    fn test_single_isolated_triangle() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();
        let v0 = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let v1 = mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        let v2 = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        mesh.add_triangle([v0, v1, v2])?;

        let topo = Topology::new(&mesh);
        assert_eq!(topo.neighbors.len(), 1);

        assert!(topo.neighbors[0].is_empty());
        Ok(())
    }

    #[test]
    fn test_two_triangles_sharing_one_edge() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();
        let v0 = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let v1 = mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        let v2 = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        let v3 = mesh.add_vertex(Point::new(1.0, 1.0, 0.0));

        mesh.add_triangle([v0, v1, v2])?;
        mesh.add_triangle([v1, v3, v2])?;

        let topo = Topology::new(&mesh);
        assert_eq!(topo.neighbors.len(), 2);
        assert_eq!(topo.neighbors[0], vec![1]);
        assert_eq!(topo.neighbors[1], vec![0]);
        Ok(())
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

        let topo = Topology::new(&mesh);

        for neighbors in topo.neighbors.iter() {
            assert_eq!(neighbors.len(), 3);
        }
        let mut t0_neighbors = topo.neighbors[0].clone();
        t0_neighbors.sort_unstable();
        assert_eq!(t0_neighbors, vec![1, 2, 3]);
        Ok(())
    }

    #[test]
    fn test_non_manifold_edge_accepted() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();
        let v0 = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let v1 = mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        let v2 = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        let v3 = mesh.add_vertex(Point::new(0.0, -1.0, 0.0));
        let v4 = mesh.add_vertex(Point::new(0.0, 0.0, 1.0));

        mesh.add_triangle([v0, v1, v2])?;
        mesh.add_triangle([v0, v1, v3])?;
        mesh.add_triangle([v0, v1, v4])?;

        let topo = Topology::new(&mesh);
        assert_eq!(topo.neighbors.len(), 3);

        let mut t0_neighbors = topo.neighbors[0].clone();
        t0_neighbors.sort_unstable();
        assert_eq!(t0_neighbors, vec![1, 2]);

        Ok(())
    }
}
