use super::bbox::BBox;
use super::region_geometry::RegionGeometry;
use super::analysis_errors::AnalysisError;
use crate::mesh::{SurfaceMesh, Topology, Region, Point};

pub struct GeometryReport {
    pub bbox: BBox,
    pub regions: Vec<RegionGeometry>, 
}

impl GeometryReport {
    pub fn new(surface_mesh: SurfaceMesh, topology: Topology) -> Result<GeometryReport, AnalysisError> {
        let vertices = surface_mesh.vertices;
        let triangles = surface_mesh.triangles;
        let stl_regions = surface_mesh.regions;
        if stl_regions.len() == 0 {
            return Err(AnalysisError::NoRegionsError);
        }

        let regions = Self::create_regions(&vertices, &triangles, &stl_regions, &topology)?;

        Ok(GeometryReport {
            bbox: BBox::new(&vertices),
            regions
        })
    }


    fn create_regions (vertices: &[Point], triangles: &[[u32; 3]], stl_regions: &[Region], topology: &Topology) -> Result<Vec<RegionGeometry>, AnalysisError> {
        let mut regions: Vec<RegionGeometry> = Vec::new();
        for r in stl_regions {
            regions.push(RegionGeometry::new(vertices, triangles, r, topology)?);
        }
        Ok(regions)
    }


    pub fn get_region_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for r in self.regions.iter() {
            names.push(r.get_region_name().to_string());
        }
        names
    }


    pub fn get_bbox_extrema(&self) -> [Point; 2] {
        self.bbox.get_extrema()
    }


    pub fn get_total_area(&self) -> f64 {
        let mut area = 0.0;
        for r in self.regions.iter() {
            area += r.get_area();
        }
        area
    }


    pub fn get_dihedral_bin(&self) -> usize {
        self.regions[0].get_dihedral_bin()
    }

    pub fn get_nonfinite_dihedral_count(&self) -> usize {
        self.regions.iter().map(|r| r.get_nonfinite_dihedral_count()).sum()
    }

    pub fn get_dihedral_frequency(&self, degrees: usize) -> f64 {
        self.regions.iter().map(|r| r.get_dihedral_frequency(degrees)).sum()
    }


    fn find_region(&self, r_name: &str) -> Result<&RegionGeometry, AnalysisError> {
        self.regions
            .iter()
            .find(|r| r.get_region_name() == r_name)
            .ok_or_else(|| AnalysisError::NoRegionFoundError { r_name: r_name.to_string() })
    }

    pub fn get_edge_count_in_region(&self, r_name: &str) -> Result<usize, AnalysisError> {
        self.find_region(r_name).map(|r| r.get_edge_count())
    }
 
    pub fn get_nonfinite_edge_count_in_region(&self, r_name: &str) -> Result<usize, AnalysisError> {
        self.find_region(r_name).map(|r| r.get_nonfinite_edge_count())
    }
 
    pub fn get_avg_edge_in_region(&self, r_name: &str) -> Result<f64, AnalysisError> {
        self.find_region(r_name).map(|r| r.get_avg_edge())
    }
 
    pub fn get_median_edge_in_region(&self, r_name: &str) -> Result<f64, AnalysisError> {
        self.find_region(r_name).map(|r| r.get_median_edge())
    }
 
    pub fn get_min_edge_in_region(&self, r_name: &str) -> Result<f64, AnalysisError> {
        self.find_region(r_name).map(|r| r.get_min_edge())
    }
 
    pub fn get_max_edge_in_region(&self, r_name: &str) -> Result<f64, AnalysisError> {
        self.find_region(r_name).map(|r| r.get_max_edge())
    }
 
    pub fn get_quantile_edge_in_region(&self, r_name: &str, q: usize) -> Result<f64, AnalysisError> {
        self.find_region(r_name)?.get_quantile_edge(q)
    }
 
    pub fn get_fraction_edge_below_in_region(&self, r_name: &str, x: f64) -> Result<usize, AnalysisError> {
        self.find_region(r_name).map(|r| r.get_fraction_edge_below(x))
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
            [0, 4, 7], [0, 7, 3], // (x = 0)
            [0, 1, 5], [0, 5, 4], // (y = 0)
            [0, 2, 1], [0, 3, 2], // (z = 0)
            [1, 2, 6], [1, 6, 5], // (x = 1)
            [3, 7, 6], [3, 6, 2], // (y = 1)
            [4, 5, 6], [4, 6, 7], // (z = 1)
        ];

        let mut mesh = SurfaceMesh::new();
        for v in &vertices {
            mesh.add_vertex(*v);
        }
        for t in &triangles {
            mesh.add_triangle(*t).expect("Error produced adding a triangle");
        }
        mesh
    }

    // Report with two regions:
    //   "cube 1": triangles 0..6  (faces x = 0, y = 0, z = 0)
    //   "cube 2": triangles 6..12 (faces x = 1, y = 1, z = 1)
    fn unit_cube_report() -> GeometryReport {
        let mut mesh = unit_cube_mesh();
        let topology = Topology::new(&mesh).expect("Error produced when creating the Topology");

        mesh.add_region(Region::new(&String::from(CUBE_1), 0, 6));
        mesh.add_region(Region::new(&String::from(CUBE_2), 6, 12));

        GeometryReport::new(mesh, topology)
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
        let topology = Topology::new(&mesh).expect("Error produced when creating the Topology");

        match GeometryReport::new(mesh, topology) {
            Err(AnalysisError::NoRegionsError) => assert!(true),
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
    fn test_cube_dihedral_bin_and_finite() {
        let report = unit_cube_report();
        assert_eq!(report.get_dihedral_bin(), 5);
        assert_eq!(report.get_nonfinite_dihedral_count(), 0);
    }

    #[test]
    fn test_dihedral_frequency_is_sum_of_regions() {
        let report = unit_cube_report();
        let sqrt2 = 2.0_f64.sqrt();

        // cube 1: 9 edges of length 1 (90 deg) and 3 diagonals (0 deg)
        assert!((report.regions[0].get_dihedral_frequency(90) - 9.0).abs() < TOLERANCE);
        assert!((report.regions[0].get_dihedral_frequency(0) - 3.0 * sqrt2).abs() < TOLERANCE);

        // cube 2: 3 edges of length 1 (90 deg) and 3 diagonals (0 deg)
        assert!((report.regions[1].get_dihedral_frequency(90) - 3.0).abs() < TOLERANCE);
        assert!((report.regions[1].get_dihedral_frequency(0) - 3.0 * sqrt2).abs() < TOLERANCE);

        // report: weight(90) = 12 * 1, weight(0) = 6 * sqrt(2)
        assert!((report.get_dihedral_frequency(90) - 12.0).abs() < TOLERANCE);
        assert!((report.get_dihedral_frequency(0) - 6.0 * sqrt2).abs() < TOLERANCE);
        assert!(report.get_dihedral_frequency(180) == 0.0);
    }

    #[test]
    fn test_edge_count_in_each_region() -> Result<(), AnalysisError> {
        let report = unit_cube_report();

        // An edge is counted in the region of the triangle with the lower index (to avoid repetition),
        // so the 6 boundary edges between both regions belong to cube 1:
        //   cube 1 = 3 diagonals + 3 inner edges + 6 boundary edges = 12
        //   cube 2 = 3 diagonals + 3 inner edges                    = 6
        assert_eq!(report.get_edge_count_in_region(CUBE_1)?, 12);
        assert_eq!(report.get_edge_count_in_region(CUBE_2)?, 6);

        // Every edge of the cube is counted exactly once: 18 in total
        let total = report.get_edge_count_in_region(CUBE_1)?
            + report.get_edge_count_in_region(CUBE_2)?;
        assert_eq!(total, 18);

        assert_eq!(report.get_nonfinite_edge_count_in_region(CUBE_1)?, 0);
        assert_eq!(report.get_nonfinite_edge_count_in_region(CUBE_2)?, 0);

        Ok(())
    }

    #[test]
    fn test_edge_length_stats_in_cube_1() -> Result<(), AnalysisError> {
        let report = unit_cube_report();
        let sqrt2 = 2.0_f64.sqrt();

        assert!((report.get_min_edge_in_region(CUBE_1)? - 1.0).abs() < TOLERANCE);
        assert!((report.get_max_edge_in_region(CUBE_1)? - sqrt2).abs() < TOLERANCE);

        // 9 edges of distance 1 and 3 of distance sqrt(2)
        let expected_avg = (9.0 + 3.0 * sqrt2) / 12.0;
        assert!((report.get_avg_edge_in_region(CUBE_1)? - expected_avg).abs() < TOLERANCE);

        // Ordered: 9 ones and then 3 sqrt(2) -> median falls into 1
        assert!((report.get_median_edge_in_region(CUBE_1)? - 1.0).abs() < TOLERANCE);
        Ok(())
    }

    #[test]
    fn test_edge_length_stats_in_cube_2() -> Result<(), AnalysisError> {
        let report = unit_cube_report();
        let sqrt2 = 2.0_f64.sqrt();

        assert!((report.get_min_edge_in_region(CUBE_2)? - 1.0).abs() < TOLERANCE);
        assert!((report.get_max_edge_in_region(CUBE_2)? - sqrt2).abs() < TOLERANCE);

        // 3 edges of distance 1 and 3 of distance sqrt(2)
        let expected_avg = (3.0 + 3.0 * sqrt2) / 6.0;
        assert!((report.get_avg_edge_in_region(CUBE_2)? - expected_avg).abs() < TOLERANCE);

        // 6 elements: [1, 1, 1, sqrt2, sqrt2, sqrt2]. With an even count the median
        // depends on the implementation (1, sqrt2 or (1 + sqrt2) / 2), so we only
        // check that it lies between the two values.
        let median = report.get_median_edge_in_region(CUBE_2)?;
        assert!(median >= 1.0 - TOLERANCE && median <= sqrt2 + TOLERANCE);
        Ok(())
    }

    #[test]
    fn test_quantile_edge_in_region_returns_quantiles_properly() -> Result<(), AnalysisError> {
        let report = unit_cube_report();
        let sqrt2 = 2.0_f64.sqrt();

        // cube 1: [1 x 9, sqrt2 x 3] -> lower 75% is 1, upper 25% is sqrt2
        // (q = 75 is skipped because it falls right on the boundary)
        assert!((report.get_quantile_edge_in_region(CUBE_1, 25)? - 1.0).abs() < TOLERANCE);
        assert!((report.get_quantile_edge_in_region(CUBE_1, 50)? - 1.0).abs() < TOLERANCE);
        assert!((report.get_quantile_edge_in_region(CUBE_1, 70)? - 1.0).abs() < TOLERANCE);
        assert!((report.get_quantile_edge_in_region(CUBE_1, 85)? - sqrt2).abs() < TOLERANCE);
        assert!((report.get_quantile_edge_in_region(CUBE_1, 95)? - sqrt2).abs() < TOLERANCE);

        // cube 2: [1 x 3, sqrt2 x 3] -> lower 50% is 1, upper 50% is sqrt2
        // (q = 50 is skipped because it falls right on the boundary)
        assert!((report.get_quantile_edge_in_region(CUBE_2, 25)? - 1.0).abs() < TOLERANCE);
        assert!((report.get_quantile_edge_in_region(CUBE_2, 40)? - 1.0).abs() < TOLERANCE);
        assert!((report.get_quantile_edge_in_region(CUBE_2, 60)? - sqrt2).abs() < TOLERANCE);
        assert!((report.get_quantile_edge_in_region(CUBE_2, 90)? - sqrt2).abs() < TOLERANCE);
        Ok(())
    }

    #[test]
    fn test_quantile_edge_in_region_out_of_range() {
        let report = unit_cube_report();
        assert!(report.get_quantile_edge_in_region(CUBE_1, 101).is_err());
        assert!(report.get_quantile_edge_in_region(CUBE_2, 101).is_err());
    }

    #[test]
    fn test_fraction_edge_below_in_region() -> Result<(), AnalysisError> {
        let report = unit_cube_report();

        // There are no edges shorter than 0.5 in any region
        assert_eq!(report.get_fraction_edge_below_in_region(CUBE_1, 0.5)?, 0);
        assert_eq!(report.get_fraction_edge_below_in_region(CUBE_2, 0.5)?, 0);

        // 1.2 between 1.0 and sqrt(2)
        // cube 1: 9 of 12 edges (75%)
        assert_eq!(report.get_fraction_edge_below_in_region(CUBE_1, 1.2)?, 75);
        // cube 2: 3 of 6 edges (50%)
        assert_eq!(report.get_fraction_edge_below_in_region(CUBE_2, 1.2)?, 50);

        // No edges with length over 2
        assert_eq!(report.get_fraction_edge_below_in_region(CUBE_1, 2.0)?, 100);
        assert_eq!(report.get_fraction_edge_below_in_region(CUBE_2, 2.0)?, 100);
        Ok(())
    }

    #[test]
    fn test_unknown_region_returns_error() {
        let report = unit_cube_report();

        match report.get_edge_count_in_region("cube 3") {
            Err(AnalysisError::NoRegionFoundError { r_name }) => assert_eq!(r_name, "cube 3"),
            Err(_) => assert!(false),
            Ok(_) => assert!(false),
        }

        assert!(report.get_nonfinite_edge_count_in_region("cube 3").is_err());
        assert!(report.get_avg_edge_in_region("cube 3").is_err());
        assert!(report.get_median_edge_in_region("cube 3").is_err());
        assert!(report.get_min_edge_in_region("cube 3").is_err());
        assert!(report.get_max_edge_in_region("cube 3").is_err());
        assert!(report.get_quantile_edge_in_region("cube 3", 50).is_err());
        assert!(report.get_fraction_edge_below_in_region("cube 3", 1.0).is_err());
    }
}

