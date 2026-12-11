use crate::surface_parser::{MeshError, Point, Region, SurfaceMesh};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
pub struct StlWriter;

impl StlWriter {
    /// retuns the normal of the triangle calculated following the right-hand rule
    fn get_triangle_normal_vector(v0: Point, v1: Point, v2: Point) -> Point {
        let v_01 = v1 - v0;
        let v_02 = v2 - v0;

        v_01.cross(&v_02)
    }

    /// Formats and writes a single triangle
    fn write_stl_triangle<W: Write>(
        mesh: &SurfaceMesh,
        triangle_idx: u32,
        writer: &mut W,
    ) -> Result<(), MeshError> {
        let triangle = mesh.triangles[triangle_idx as usize];
        let v0 = mesh.vertices[triangle[0] as usize];
        let v1 = mesh.vertices[triangle[1] as usize];
        let v2 = mesh.vertices[triangle[2] as usize];

        let triangle_normal = Self::get_triangle_normal_vector(v0, v1, v2);

        writeln!(
            writer,
            " facet normal {} {} {}",
            triangle_normal.x, triangle_normal.y, triangle_normal.z
        )?;
        writeln!(writer, "  outer loop")?;
        writeln!(writer, "   vertex {} {} {}", v0.x, v0.y, v0.z)?;
        writeln!(writer, "   vertex {} {} {}", v1.x, v1.y, v1.z)?;
        writeln!(writer, "   vertex {} {} {}", v2.x, v2.y, v2.z)?;
        writeln!(writer, "  endloop")?;
        writeln!(writer, " endfacet")?;

        Ok(())
    }

    /// Writes a mesh region
    fn write_stl_region<W: Write>(
        mesh: &SurfaceMesh,
        region: &Region,
        writer: &mut W,
    ) -> Result<(), MeshError> {
        writeln!(writer, "solid {}", region.name)?;

        for triangle_idx in region.tris.clone() {
            Self::write_stl_triangle(mesh, triangle_idx, writer)?;
        }
        writeln!(writer, "endsolid {}", region.name)?;
        Ok(())
    }

    /// Serializes all regions of a 'SurfaceMesh' and writes them
    fn write_stl_ascii<W: Write>(mesh: &SurfaceMesh, writer: &mut W) -> Result<(), MeshError> {
        for region in &mesh.regions {
            Self::write_stl_region(mesh, region, writer)?;
        }
        Ok(())
    }

    /// Creates a file at 'path' and exports the 'SurfaceMesh' to it in ASCII STL format
    pub fn create_stl_ascii<P: AsRef<Path>>(mesh: &SurfaceMesh, path: P) -> Result<(), MeshError> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);
        Self::write_stl_ascii(mesh, &mut writer)?;
        writer.flush()?;
        Ok(())
    }
}

#[cfg(test)]
mod test {
    use super::*;

    fn unit_cube_data() -> SurfaceMesh {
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
            [0, 2, 1],
            [0, 3, 2], // (z = 0)
            [4, 5, 6],
            [4, 6, 7], // (z = 1)
            [0, 1, 5],
            [0, 5, 4], // (y = 0)
            [3, 7, 6],
            [3, 6, 2], // (y = 1)
            [0, 4, 7],
            [0, 7, 3], // (x = 0)
            [1, 2, 6],
            [1, 6, 5], // (x = 1)
        ];
        let mut mesh = SurfaceMesh::new();

        for v in vertices {
            mesh.add_vertex(v);
        }
        for t in triangles {
            mesh.add_triangle(t).expect("Error agregando triangulo");
        }
        let region = Region::new(&String::from("cubo"), 0, 6);
        mesh.add_region(region);
        mesh
    }

    fn single_triangle_surface() -> SurfaceMesh {
        let mut mesh = SurfaceMesh::new();
        mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        mesh.add_triangle([0, 1, 2])
            .expect("Error producido agregando un triangulo");
        mesh
    }

    fn two_triangles_surface() -> SurfaceMesh {
        let mut mesh = SurfaceMesh::new();
        mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(1.0, 0.0, 0.0));
        mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        mesh.add_vertex(Point::new(1.0, 1.0, 0.0));
        mesh.add_triangle([0, 1, 2])
            .expect("Error producido agregando un triangulo");
        mesh.add_triangle([1, 2, 3])
            .expect("Error producido agregando un triangulo");
        mesh
    }

    #[test]
    fn test_write_single_triangle_region_correctly() {
        let mut mesh = single_triangle_surface();
        let region = Region::new(&String::from("region1"), 0, 1);
        mesh.add_region(region);

        let mut buffer: Vec<u8> = Vec::new();
        let result = StlWriter::write_stl_ascii(&mesh, &mut buffer);
        assert!(result.is_ok());

        let text = String::from_utf8(buffer).expect("El texto escrito debe ser UTF-8");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 9);
        assert_eq!(lines[0], "solid region1");
        assert_eq!(lines[1], " facet normal 0 0 1");
        assert_eq!(lines[2], "  outer loop");
        assert_eq!(lines[3], "   vertex 0 0 0");
        assert_eq!(lines[4], "   vertex 1 0 0");
        assert_eq!(lines[5], "   vertex 0 1 0");
        assert_eq!(lines[6], "  endloop");
        assert_eq!(lines[7], " endfacet");
        assert_eq!(lines[8], "endsolid region1");
    }

    #[test]
    fn test_write_multiple_triangles_region_correctly() {
        let mut mesh = two_triangles_surface();
        let region = Region::new(&String::from("region1"), 0, 2);
        mesh.add_region(region);

        let mut buffer: Vec<u8> = Vec::new();
        let result = StlWriter::write_stl_ascii(&mesh, &mut buffer);
        assert!(result.is_ok());

        let text = String::from_utf8(buffer).expect("El texto escrito debe ser UTF-8");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 16);
        assert_eq!(lines[0], "solid region1");
        assert_eq!(lines[1], " facet normal 0 0 1");
        assert_eq!(lines[2], "  outer loop");
        assert_eq!(lines[3], "   vertex 0 0 0");
        assert_eq!(lines[4], "   vertex 1 0 0");
        assert_eq!(lines[5], "   vertex 0 1 0");
        assert_eq!(lines[6], "  endloop");
        assert_eq!(lines[7], " endfacet");
        assert_eq!(lines[8], " facet normal 0 0 -1");
        assert_eq!(lines[9], "  outer loop");
        assert_eq!(lines[10], "   vertex 1 0 0");
        assert_eq!(lines[11], "   vertex 0 1 0");
        assert_eq!(lines[12], "   vertex 1 1 0");
        assert_eq!(lines[13], "  endloop");
        assert_eq!(lines[14], " endfacet");
        assert_eq!(lines[15], "endsolid region1");
    }

    #[test]
    fn test_write_triangle_with_precise_vertices_correctly() {
        let mut mesh = SurfaceMesh::new();
        mesh.add_vertex(Point::new(
            0.028444446623325348,
            0.021498428657650948,
            -0.0002600154257379472,
        ));
        mesh.add_vertex(Point::new(
            0.028444446623325348,
            0.02149960771203041,
            -0.00012984866043552756,
        ));
        mesh.add_vertex(Point::new(
            0.029222222045063972,
            0.02149960771203041,
            -0.00012984866043552756,
        ));
        mesh.add_triangle([0, 1, 2])
            .expect("Error producido agregando un triangulo");
        let region = Region::new(&String::from("region1"), 0, 1);
        mesh.add_region(region);

        let mut buffer: Vec<u8> = Vec::new();
        let result = StlWriter::write_stl_ascii(&mesh, &mut buffer);
        assert!(result.is_ok());

        let text = String::from_utf8(buffer).expect("El texto escrito debe ser UTF-8");
        let lines: Vec<&str> = text.lines().collect();

        assert_eq!(
            lines[3],
            "   vertex 0.028444446623325348 0.021498428657650948 -0.0002600154257379472"
        );
        assert_eq!(
            lines[4],
            "   vertex 0.028444446623325348 0.02149960771203041 -0.00012984866043552756"
        );
        assert_eq!(
            lines[5],
            "   vertex 0.029222222045063972 0.02149960771203041 -0.00012984866043552756"
        );
    }

    #[test]
    fn test_write_multiple_regions_correctly() {
        let mut mesh = two_triangles_surface();
        let region1 = Region::new(&String::from("region1"), 0, 1);
        let region2 = Region::new(&String::from("region2"), 1, 2);
        mesh.add_region(region1);
        mesh.add_region(region2);

        let mut buffer: Vec<u8> = Vec::new();
        let result = StlWriter::write_stl_ascii(&mesh, &mut buffer);
        assert!(result.is_ok());

        let text = String::from_utf8(buffer).expect("El texto escrito debe ser UTF-8");
        let lines: Vec<&str> = text.lines().collect();

        assert_eq!(lines[0], "solid region1");
        assert_eq!(lines[8], "endsolid region1");
        assert_eq!(lines[9], "solid region2");
        assert_eq!(lines[17], "endsolid region2");
    }

    #[test]
    fn test_write_unit_cube_correctly() {
        let mesh = unit_cube_data();

        let mut buffer: Vec<u8> = Vec::new();
        let result = StlWriter::write_stl_ascii(&mesh, &mut buffer);
        assert!(result.is_ok());

        let text = String::from_utf8(buffer).expect("El texto escrito debe ser UTF-8");
        let lines: Vec<&str> = text.lines().collect();

        assert_eq!(lines.len(), 44);
        assert_eq!(lines[0], "solid cubo");
        assert_eq!(lines[43], "endsolid cubo");

        for i in (1..43).step_by(7) {
            assert!(lines[i].starts_with(" facet normal"));
            assert!(lines[i + 1].starts_with("  outer loop"));
            assert!(lines[i + 2].starts_with("   vertex"));
            assert!(lines[i + 3].starts_with("   vertex"));
            assert!(lines[i + 4].starts_with("   vertex"));
            assert!(lines[i + 5].starts_with("  endloop"));
            assert!(lines[i + 6].starts_with(" endfacet"));
        }
    }
}
