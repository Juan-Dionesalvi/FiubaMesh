use super::bbox::BBox;
use super::region_geometry::RegionGeometry;
use super::analysis_errors::AnalysisError;
use crate::mesh::{SurfaceMesh, Topology, Region, Point};

pub struct GeometryReport {
    pub bbox: BBox,
    // metros
    pub regions: Vec<RegionGeometry>, 
    // mismo orden que SurfaceMesh.regions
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
            area += r.area;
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


    fn find_region(&self, r_name: &str) -> Option<&RegionGeometry> {
        self.regions.iter().find(|r| r.name == r_name)
    }

    pub fn get_edge_count_in_region(&self, r_name: &str) -> Option<usize> {
        self.find_region(r_name).map(|r| r.get_edge_count())
    }

    pub fn get_nonfinite_edge_count_in_region(&self, r_name: &str) -> Option<usize> {
        self.find_region(r_name).map(|r| r.get_nonfinite_edge_count())
    }

    pub fn get_avg_edge_in_region(&self, r_name: &str) -> Option<f64> {
        self.find_region(r_name).map(|r| r.get_avg_edge())
    }

    pub fn get_median_edge_in_region(&self, r_name: &str) -> Option<f64> {
        self.find_region(r_name).map(|r| r.get_median_edge())
    }

    pub fn get_min_edge_in_region(&self, r_name: &str) -> Option<f64> {
        self.find_region(r_name).map(|r| r.get_min_edge())
    }

    pub fn get_max_edge_in_region(&self, r_name: &str) -> Option<f64> {
        self.find_region(r_name).map(|r| r.get_max_edge())
    }

    pub fn get_quantile_edge_in_region(&self, r_name: &str, q: usize) -> Option<Result<f64, AnalysisError>> {
        self.find_region(r_name).map(|r| r.get_quantile_edge(q))
    }

    pub fn get_fraction_edge_below_in_region(&self, r_name: &str, x: f64) -> Option<usize> {
        self.find_region(r_name).map(|r| r.get_fraction_edge_below(x))
    }
}


