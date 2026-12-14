use super::analysis_errors::AnalysisError;
use super::bbox::BBox;
use super::histogram::Histogram;
use super::region_geometry::RegionGeometry;
use crate::analysis::distribution::Distribution;
use crate::surface_parser::{Point, Region, SurfaceMesh, Topology};

use super::dihedral_deg::calculate_dihedral_deg;

pub struct GeometryReport {
    bbox: BBox,
    regions: Vec<RegionGeometry>,
    dihedral_deg: Histogram,
}

impl GeometryReport {
    // Creates a geometry report out of the surface mesh and topology
    // Fails if:
    // - there are no regions
    // - the report of any region cannot be created
    // - the dihedral angles cannot be computed
    pub fn new(
        surface_mesh: &SurfaceMesh,
        topology: &Topology,
    ) -> Result<GeometryReport, AnalysisError> {
        let vertices = &surface_mesh.vertices;
        let triangles = &surface_mesh.triangles;
        let stl_regions = &surface_mesh.regions;
        if stl_regions.is_empty() {
            return Err(AnalysisError::NoRegions);
        }

        let bbox = BBox::new(vertices);
        let regions = Self::create_regions(vertices, triangles, stl_regions, topology)?;
        Ok(GeometryReport {
            bbox,
            regions,
            dihedral_deg: calculate_dihedral_deg(vertices, triangles, topology)?,
        })
    }

    // Creates a vector of region geometries with every region passed by
    // Fails if the report of any region cannot be created
    fn create_regions(
        vertices: &[Point],
        triangles: &[[u32; 3]],
        stl_regions: &[Region],
        topology: &Topology,
    ) -> Result<Vec<RegionGeometry>, AnalysisError> {
        let mut regions: Vec<RegionGeometry> = Vec::new();
        for r in stl_regions {
            regions.push(RegionGeometry::new(vertices, triangles, r, topology)?);
        }
        Ok(regions)
    }

    // Returns a vector with the names of every region
    pub fn get_region_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for r in self.regions.iter() {
            names.push(r.get_region_name().to_string());
        }
        names
    }

    // Returns the extrema points of the geometry's bounding box
    pub fn get_bbox_extrema(&self) -> [Point; 2] {
        self.bbox.get_extrema()
    }

    // Returns the geometry total area
    pub fn get_total_area(&self) -> f64 {
        let mut area = 0.0;
        for r in self.regions.iter() {
            area += r.get_area();
        }
        area
    }

    // Returns the geometry's dihedral degree histogram
    pub fn get_dihedral_deg(&self) -> &Histogram {
        &self.dihedral_deg
    }

    // Returns the region with the same name as r_name
    // Fails if there is no region with that name
    fn find_region(&self, r_name: &str) -> Result<&RegionGeometry, AnalysisError> {
        self.regions
            .iter()
            .find(|r| r.get_region_name() == r_name)
            .ok_or_else(|| AnalysisError::NoRegionFound {
                r_name: r_name.to_string(),
            })
    }

    // Returns the edge length distribution of a specific region
    // Fails if there is no region with that name
    pub fn get_edge_length_distribution_in_region(
        &self,
        r_name: &str,
    ) -> Result<&Distribution, AnalysisError> {
        let region = self.find_region(r_name)?;
        Ok(region.get_edge_length())
    }

    // Returns the curvature distribution of a specific region
    // Fails if there is no region with that name
    pub fn get_curvature_distribution_in_region(
        &self,
        r_name: &str,
    ) -> Result<&Distribution, AnalysisError> {
        let region = self.find_region(r_name)?;
        Ok(region.get_curvature())
    }

    // Returns the thickness distribution of a specific region
    // Fails if there is no region with that name
    pub fn get_thickness_distribution_in_region(
        &self,
        r_name: &str,
    ) -> Result<Option<&Distribution>, AnalysisError> {
        let region = self.find_region(r_name)?;
        Ok(region.get_thickness())
    }

    // Returns the gap distribution of a specific region
    // Fails if there is no region with that name
    pub fn get_gap_distribution_in_region(
        &self,
        r_name: &str,
    ) -> Result<Option<&Distribution>, AnalysisError> {
        let region = self.find_region(r_name)?;
        Ok(region.get_gap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f64 = 1e-9;
    const CUBE_1: &str = "cube 1";
    const CUBE_2: &str = "cube 2";

    // unitary cube, 8 vertices, 12 triangles
    fn unit_cube_mesh() -> SurfaceMesh {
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
            [0, 4, 7],
            [0, 7, 3], // (x = 0)
            [0, 1, 5],
            [0, 5, 4], // (y = 0)
            [0, 2, 1],
            [0, 3, 2], // (z = 0)
            [1, 2, 6],
            [1, 6, 5], // (x = 1)
            [3, 7, 6],
            [3, 6, 2], // (y = 1)
            [4, 5, 6],
            [4, 6, 7], // (z = 1)
        ];

        let mut mesh = SurfaceMesh::new();
        for v in &vertices {
            mesh.add_vertex(*v);
        }
        for t in &triangles {
            mesh.add_triangle(*t)
                .expect("Error produced adding a triangle");
        }
        mesh
    }

    // Report with two regions:
    //   "cube 1": triangles 0..6  (faces x = 0, y = 0, z = 0)
    //   "cube 2": triangles 6..12 (faces x = 1, y = 1, z = 1)
    fn unit_cube_report() -> GeometryReport {
        let mut mesh = unit_cube_mesh();
        let topology = Topology::new(&mesh);

        mesh.add_region(Region::new(&String::from(CUBE_1), 0, 6));
        mesh.add_region(Region::new(&String::from(CUBE_2), 6, 12));

        GeometryReport::new(&mesh, &topology)
            .expect("Error produced when creating the GeometryReport")
    }

    #[test]
    fn test_report_region_names() {
        let report = unit_cube_report();
        assert_eq!(
            report.get_region_names(),
            vec![String::from(CUBE_1), String::from(CUBE_2)]
        );
    }

    #[test]
    fn test_report_without_regions_fails() {
        let mesh = unit_cube_mesh();
        let topology = Topology::new(&mesh);

        match GeometryReport::new(&mesh, &topology) {
            Err(AnalysisError::NoRegions) => assert!(true),
            Err(_) => assert!(false),
            Ok(_) => assert!(false),
        }
    }

    #[test]
    fn test_bbox_extrema() {
        let report = unit_cube_report();
        let [min, max] = report.get_bbox_extrema();

        assert!(min == Point::new(0.0, 0.0, 0.0));
        assert!(max == Point::new(1.0, 1.0, 1.0));
    }

    #[test]
    fn test_total_area_is_sum_of_regions() {
        let report = unit_cube_report();

        assert!((report.regions[0].get_area() - 3.0).abs() < TOLERANCE);
        assert!((report.regions[1].get_area() - 3.0).abs() < TOLERANCE);

        assert!((report.get_total_area() - 6.0).abs() < TOLERANCE);
    }

    #[test]
    fn test_unknown_region_returns_error() {
        let report = unit_cube_report();

        match report.get_edge_length_distribution_in_region("cube 3") {
            Err(AnalysisError::NoRegionFound { r_name }) => assert_eq!(r_name, "cube 3"),
            Err(_) => assert!(false),
            Ok(_) => assert!(false),
        };

        match report.get_curvature_distribution_in_region("cube 3") {
            Err(AnalysisError::NoRegionFound { r_name }) => assert_eq!(r_name, "cube 3"),
            Err(_) => assert!(false),
            Ok(_) => assert!(false),
        };

        match report.get_thickness_distribution_in_region("cube 3") {
            Err(AnalysisError::NoRegionFound { r_name }) => assert_eq!(r_name, "cube 3"),
            Err(_) => assert!(false),
            Ok(_) => assert!(false),
        };
    }
}
