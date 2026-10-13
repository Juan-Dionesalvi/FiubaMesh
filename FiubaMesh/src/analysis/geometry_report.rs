use super::bbox::BBox;
use super::region_geometry::RegionGeometry;
use crate::mesh::{SurfaceMesh, Topology, Region, Point};

pub struct GeometryReport {
    pub bbox: BBox,
    // metros
    pub triangle_count: usize,
    pub total_area: f64,
    // m2
    pub volume: f64,
    // m3, siempre definido
    pub regions: Vec<RegionGeometry>, // mismo orden que SurfaceMesh.regions
    pub histogram:  Vec<f64>,
    pub bin_width: f64,
}

impl GeometryReport {
    pub fn new(surface_mesh: SurfaceMesh, topology: Topology) -> GeometryReport {
        let vertices = surface_mesh.vertices;
        let triangles = surface_mesh.triangles;
        let stl_regions = surface_mesh.regions;

        let regions = GeometryReport::create_regions(&vertices, &triangles, &stl_regions, &topology);
        let total_area = GeometryReport::calculate_area(&regions);

        GeometryReport {
            bbox: BBox::new(&vertices),
            regions,
            triangle_count: triangles.len(),
            total_area,
            volume: 0.0,
            histogram: vec![0.0, 0.0, 0.0, 0.0],
            bin_width: 5.0,
        }
    }

    fn create_regions (vertices: &Vec<Point>, triangles: &[[u32; 3]], stl_regions: &Vec<Region>, topology: &Topology) -> Vec<RegionGeometry> {
        let mut regions: Vec<RegionGeometry> = Vec::new();
        for r in stl_regions {
            regions.push(RegionGeometry::new(vertices, triangles, r, topology));
        }
        regions
    }

    fn calculate_area(regions: &Vec<RegionGeometry>) -> f64 {
        let mut area = 0.0;
        for r in regions {
            area += r.area;
        }
        area
    }
}


