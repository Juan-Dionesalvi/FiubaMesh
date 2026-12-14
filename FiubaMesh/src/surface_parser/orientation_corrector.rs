use crate::surface_parser::{LoadReport, Point, SurfaceMesh, Topology};
use std::collections::VecDeque;

// Corrects the orientation of the triangles in the surface
pub struct OrientationCorrector;

impl OrientationCorrector {
    /// returns the index of the triangle that contains the vertex with the maximum X coordinate
    fn find_extrema_face_in_x(mesh: &SurfaceMesh, component_tris: &[u32]) -> u32 {
        let mut max_x = f64::NEG_INFINITY;
        let mut extreme_tri_idx = component_tris[0];

        for &tri_idx in component_tris {
            let triangle = mesh.triangles[tri_idx as usize];
            for i in &triangle {
                let vertex = &mesh.vertices[*i as usize];
                if vertex.x > max_x {
                    max_x = vertex.x;
                    extreme_tri_idx = tri_idx;
                }
            }
        }

        extreme_tri_idx
    }

    /// retuns the normal of the triangle calculated following the right-hand rule
    fn calculate_triangle_normal(mesh: &SurfaceMesh, triangle: &[u32; 3]) -> Point {
        let a = &mesh.vertices[triangle[0] as usize];
        let b = &mesh.vertices[triangle[1] as usize];
        let c = &mesh.vertices[triangle[2] as usize];

        let ab = b - a;
        let ac = c - a;

        ab.cross(&ac)
    }

    /// determines whether a mesh component has inverted normals by checking
    /// if the normal of its extreme face in the +X direction points is positive
    fn is_component_inverted_by_extremal_face(mesh: &SurfaceMesh, component_tris: &[u32]) -> bool {
        let extreme_tri_idx = Self::find_extrema_face_in_x(mesh, component_tris);
        let normal =
            Self::calculate_triangle_normal(mesh, &mesh.triangles[extreme_tri_idx as usize]);

        normal.x < 0.0
    }

    /// ensures all triangles in a mesh component are oriented outward
    fn ensure_outward_orientation(
        mesh: &mut SurfaceMesh,
        component_tris: &[u32],
        load_report: &mut LoadReport,
    ) {
        if Self::is_component_inverted_by_extremal_face(mesh, component_tris) {
            load_report.record_orientation_fix();
            for &tri_idx in component_tris {
                mesh.triangles[tri_idx as usize].swap(0, 1);
            }
        }
    }

    /// Returns the edges from a triangle
    fn get_edges_from_triangle(triangle: &[u32; 3]) -> [(u32, u32); 3] {
        [
            (triangle[0], triangle[1]),
            (triangle[1], triangle[2]),
            (triangle[2], triangle[0]),
        ]
    }

    /// Returns true if the triangles edges run in opposite directions
    fn shared_edge_runs_in_opposite_direction(
        a_triangle: &[u32; 3],
        another_triangle: &[u32; 3],
    ) -> Option<bool> {
        let tri_edges = Self::get_edges_from_triangle(a_triangle);
        let other_tri_edges = Self::get_edges_from_triangle(another_triangle);

        for &(a, b) in &tri_edges {
            if other_tri_edges.contains(&(a, b)) {
                return Some(false);
            } else if other_tri_edges.contains(&(b, a)) {
                return Some(true);
            }
        }
        None
    }

    /// aligns the orientation of the neighbor in relation to the trinagle
    fn align_neighbor_orientation(
        triangle: &[u32; 3],
        neighbor: &mut [u32; 3],
        load_report: &mut LoadReport,
    ) {
        if let Some(false) = Self::shared_edge_runs_in_opposite_direction(triangle, neighbor) {
            load_report.record_orientation_fix();
            neighbor.swap(0, 1);
        }
    }

    /// corrects the orientation of the neighboring triangles.
    /// enqueues the neighbors to continue with the bfs
    fn orient_and_enqueue_neighbors(
        mesh: &mut SurfaceMesh,
        topology: &Topology,
        visited: &mut [bool],
        triangle: u32,
        queue: &mut VecDeque<u32>,
        component_tris: &mut Vec<u32>,
        load_report: &mut LoadReport,
    ) {
        let current_triangle = mesh.triangles[triangle as usize];

        for neighbor in topology.neighbors[triangle as usize].iter() {
            if visited[*neighbor as usize] {
                continue;
            }

            Self::align_neighbor_orientation(
                &current_triangle,
                &mut mesh.triangles[*neighbor as usize],
                load_report,
            );

            visited[*neighbor as usize] = true;
            queue.push_back(*neighbor);
            component_tris.push(*neighbor);
        }
    }

    /// performs a bfs correcting the orientations of the triangles' normals
    fn bfs_orient_connected_component(
        mesh: &mut SurfaceMesh,
        topology: &Topology,
        seed: u32,
        visited: &mut [bool],
        component_tris: &mut Vec<u32>,
        load_report: &mut LoadReport,
    ) {
        component_tris.clear();
        let mut queue: VecDeque<u32> = VecDeque::new();

        visited[seed as usize] = true;
        queue.push_back(seed);
        component_tris.push(seed);

        while let Some(triangle) = queue.pop_front() {
            Self::orient_and_enqueue_neighbors(
                mesh,
                topology,
                visited,
                triangle,
                &mut queue,
                component_tris,
                load_report,
            );
        }

        Self::ensure_outward_orientation(mesh, component_tris, load_report);
    }

    /// corrects the orientation of each surface component
    fn correct_local_orientation(
        mesh: &mut SurfaceMesh,
        topology: &Topology,
        load_report: &mut LoadReport,
    ) {
        let mut visited: Vec<bool> = vec![false; mesh.num_triangles() as usize];
        let mut component_tris: Vec<u32> = Vec::with_capacity(mesh.num_triangles() as usize);

        for i in 0..visited.len() {
            if !visited[i] {
                Self::bfs_orient_connected_component(
                    mesh,
                    topology,
                    i as u32,
                    &mut visited,
                    &mut component_tris,
                    load_report,
                );
            }
        }
    }

    pub fn correct_orientation(
        mesh: &mut SurfaceMesh,
        topology: &Topology,
        load_report: &mut LoadReport,
    ) {
        Self::correct_local_orientation(mesh, topology, load_report);
    }
}

#[cfg(test)]
mod tests {
    use crate::surface_parser::{
        LoadReport, MeshError, Point, SurfaceMesh, Topology,
        orientation_corrector::OrientationCorrector,
    };

    #[test]
    fn test_shared_edge_runs_in_opposite_direction() {
        let tri1 = [0, 1, 2];
        let tri2_ok = [2, 1, 3];
        let tri2_bad = [1, 2, 3];

        assert_eq!(
            OrientationCorrector::shared_edge_runs_in_opposite_direction(&tri1, &tri2_ok),
            Some(true)
        );

        assert_eq!(
            OrientationCorrector::shared_edge_runs_in_opposite_direction(&tri1, &tri2_bad),
            Some(false)
        );
    }

    #[test]
    fn test_disjoint_triangles_return_none() {
        let tri1 = [0, 1, 2];
        let tri2 = [3, 4, 5];

        let result = OrientationCorrector::shared_edge_runs_in_opposite_direction(&tri1, &tri2);

        assert_eq!(result, None);
    }

    #[test]
    fn test_already_correct_mesh_remains_unchanged() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();
        mesh.add_vertex(Point::new(2.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        mesh.add_vertex(Point::new(0.0, -1.0, 0.0));
        mesh.add_vertex(Point::new(0.0, 0.0, 1.0));

        mesh.add_triangle([0, 1, 3])?;
        mesh.add_triangle([0, 3, 2])?;
        mesh.add_triangle([0, 2, 1])?;
        mesh.add_triangle([1, 2, 3])?;

        let topo = Topology::new(&mesh);
        let original_triangles = mesh.triangles.clone();
        let mut load_report = LoadReport::new();
        OrientationCorrector::correct_orientation(&mut mesh, &topo, &mut load_report);

        assert_eq!(mesh.triangles, original_triangles);
        Ok(())
    }

    #[test]
    fn test_correct_local_orientation() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();
        mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        mesh.add_vertex(Point::new(1.0, 1.0, 0.0));

        mesh.add_triangle([0, 1, 2])?;
        mesh.add_triangle([1, 2, 3])?;

        let topology = Topology::new(&mesh);
        let mut load_report = LoadReport::new();
        let is_opposite = OrientationCorrector::shared_edge_runs_in_opposite_direction(
            &mesh.triangles[0],
            &mesh.triangles[1],
        );
        assert_eq!(is_opposite, Some(false));

        OrientationCorrector::correct_orientation(&mut mesh, &topology, &mut load_report);

        let is_opposite = OrientationCorrector::shared_edge_runs_in_opposite_direction(
            &mesh.triangles[0],
            &mesh.triangles[1],
        );
        assert_eq!(is_opposite, Some(true));
        Ok(())
    }

    #[test]
    fn test_correct_global_orientation_inverted() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();
        mesh.add_vertex(Point::new(2.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        mesh.add_vertex(Point::new(0.0, -1.0, 0.0));
        mesh.add_vertex(Point::new(0.0, 0.0, 1.0));

        mesh.add_triangle([0, 3, 1])?;
        mesh.add_triangle([0, 2, 3])?;
        mesh.add_triangle([0, 1, 2])?;
        mesh.add_triangle([1, 3, 2])?;

        let mut load_report = LoadReport::new();
        let topo = Topology::new(&mesh);
        let mut extreme_idx = OrientationCorrector::find_extrema_face_in_x(&mesh, &[0, 1, 2, 3]);
        let mut normal = OrientationCorrector::calculate_triangle_normal(
            &mesh,
            &mesh.triangles[extreme_idx as usize],
        );
        assert!(normal.x < 0.0);

        OrientationCorrector::correct_orientation(&mut mesh, &topo, &mut load_report);

        extreme_idx = OrientationCorrector::find_extrema_face_in_x(&mesh, &[0, 1, 2, 3]);
        normal = OrientationCorrector::calculate_triangle_normal(
            &mesh,
            &mesh.triangles[extreme_idx as usize],
        );
        assert!(normal.x > 0.0);

        Ok(())
    }

    #[test]
    fn test_multiple_disconnected_components() -> Result<(), MeshError> {
        let mut mesh = SurfaceMesh::new();
        mesh.add_vertex(Point::new(5.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(3.0, 1.0, 0.0));
        mesh.add_vertex(Point::new(3.0, -1.0, 0.0));
        mesh.add_vertex(Point::new(3.0, 0.0, 1.0));

        mesh.add_triangle([0, 1, 3])?;
        mesh.add_triangle([0, 3, 2])?;
        mesh.add_triangle([0, 2, 1])?;
        mesh.add_triangle([1, 2, 3])?;

        mesh.add_vertex(Point::new(-1.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(-3.0, 1.0, 0.0));
        mesh.add_vertex(Point::new(-3.0, -1.0, 0.0));
        mesh.add_vertex(Point::new(-3.0, 0.0, 1.0));

        mesh.add_triangle([4, 7, 5])?;
        mesh.add_triangle([4, 6, 7])?;
        mesh.add_triangle([4, 5, 6])?;
        mesh.add_triangle([5, 7, 6])?;

        let topo = Topology::new(&mesh);
        let mut load_report = LoadReport::new();
        OrientationCorrector::correct_orientation(&mut mesh, &topo, &mut load_report);

        let component2_tris = [4, 5, 6, 7];
        let extreme_idx = OrientationCorrector::find_extrema_face_in_x(&mesh, &component2_tris);
        let normal = OrientationCorrector::calculate_triangle_normal(
            &mesh,
            &mesh.triangles[extreme_idx as usize],
        );

        assert!(normal.x > 0.0);
        Ok(())
    }
}
