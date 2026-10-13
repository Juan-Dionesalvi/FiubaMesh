use crate::mesh::{MeshError, Region, Point ,SurfaceMesh, HashableVertex};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

pub struct StlParser;

impl StlParser {
    fn parse_coords(line: &str) -> Option<Point> {
        let mut parts = line.split_whitespace().skip(1);
        let x = parts.next()?.parse().ok()?;
        let y = parts.next()?.parse().ok()?;
        let z = parts.next()?.parse().ok()?;
        Some(Point::new(x, y, z))
    }

    fn try_commit_triangle(
        mesh: &mut SurfaceMesh,
        current_triangle_indices: &mut Vec<u32>,
    ) -> Result<(), MeshError> {
        if current_triangle_indices.len() == 3 {
            mesh.add_triangle([
                current_triangle_indices[0],
                current_triangle_indices[1],
                current_triangle_indices[2],
            ])?;
            current_triangle_indices.clear();
        }
        Ok(())
    }

    fn read_vertex(
        trimmed_line: &str,
        mesh: &mut SurfaceMesh,
        current_triangle_indices: &mut Vec<u32>,
        vertex_map: &mut HashMap<HashableVertex, u32>,
    ) -> Result<(), MeshError> {
        let point = Self::parse_coords(trimmed_line).ok_or_else(|| {
            MeshError::ParseError(format!("Linea de vértice mal formada: '{}'", trimmed_line))
        })?;

        let key = HashableVertex::new(point);

        let index = *vertex_map
            .entry(key)
            .or_insert_with(|| mesh.add_vertex(point));

        current_triangle_indices.push(index);

        Self::try_commit_triangle(mesh, current_triangle_indices)
    }

    fn read_region_start(
        trimmed_line: &str,
        current_region_starts: &mut u32,
        current_region_name: &mut String,
        mesh: &mut SurfaceMesh,
    ) {
        *current_region_name = trimmed_line.replace("solid", "").trim().to_string();
        *current_region_starts = mesh.num_triangles();
    }

    fn read_region_end(
        current_region_starts: &mut u32,
        current_region_name: &mut String,
        mesh: &mut SurfaceMesh,
    ) {
        let current_region_end = mesh.num_triangles();
        let region = Region::new(
            current_region_name,
            *current_region_starts,
            current_region_end,
        );
        mesh.add_region(region);
    }

    fn handle_line(
        trimmed_line: &str,
        mesh: &mut SurfaceMesh,
        current_triangle_indices: &mut Vec<u32>,
        current_region_starts: &mut u32,
        current_region_name: &mut String,
        vertex_map: &mut HashMap<HashableVertex, u32>,
    ) -> Result<(), MeshError> {
        if trimmed_line.starts_with("solid") {
            Self::read_region_start(
                trimmed_line,
                current_region_starts,
                current_region_name,
                mesh,
            );
        } else if trimmed_line.starts_with("vertex") {
            Self::read_vertex(trimmed_line, mesh, current_triangle_indices, vertex_map)?;
        } else if trimmed_line.starts_with("endsolid") {
            Self::read_region_end(current_region_starts, current_region_name, mesh);
        }
        Ok(())
    }

    pub fn load_stl(path: &Path) -> Result<SurfaceMesh, MeshError> {
        let file = File::open(path)?;
        let reader = BufReader::new(file);

        let mut mesh = SurfaceMesh::new();
        let mut vertex_map: HashMap<HashableVertex, u32> = HashMap::new();

        let mut current_triangle_indices: Vec<u32> = Vec::with_capacity(3);
        let mut current_region_starts: u32 = 0;
        let mut current_region_name = String::new();

        for line_result in reader.lines() {
            let line = line_result?;
            let trimmed = line.trim();

            Self::handle_line(
                trimmed,
                &mut mesh,
                &mut current_triangle_indices,
                &mut current_region_starts,
                &mut current_region_name,
                &mut vertex_map,
            )?;
        }
        Ok(mesh)
    }
}

