use std::{range::Range};
pub struct SurfaceMesh {
    pub vertices: Vec<[f64; 3]>,
    // metros, ya soldados
    pub triangles: Vec<[u32; 3]>, 
    // índices a vertices: Vec; orientación consistente, normales hacia afuera
    pub regions: Vec<Region>,
    // una por solid del STL
}
pub struct Region { 
    pub name: String, 
    pub tris: Range<u32> //indices de los triangulos de esta region 
}
pub struct Topology { pub neighbors: Vec<[u32; 3]> } // vecino por arista, siempre válido



struct BBox {}
impl BBox {
    fn new() -> BBox {
        BBox {}
    }
}
struct Distribution {}
impl Distribution {
    fn new() -> Distribution {
        Distribution {}
    }
}
// Distribution: n(), min(), max(), quantile(q), fraction_below(x)

pub struct GeometryReport {
    pub bbox: BBox,
    // metros
    pub triangle_count: usize,
    pub total_area: f64,
    // m2
    pub volume: f64,
    // m3, siempre definido
    pub regions: Vec<RegionGeometry>, // mismo orden que SurfaceMesh.regions
}

impl GeometryReport {
    pub fn new(surface_mesh: SurfaceMesh, topology: Topology) -> GeometryReport {
        let vertices = surface_mesh.vertices;
        let triangles = surface_mesh.triangles;
        let stl_regions = surface_mesh.regions;

        let regions = GeometryReport::create_regions(&vertices, &triangles, &stl_regions);
        let total_area = GeometryReport::calculate_area(&regions);

        GeometryReport {
            bbox: BBox::new(),
            regions,
            triangle_count: triangles.len(),
            total_area,
            volume: 0.0
        }
    }

    fn create_regions (vertices: &[[f64; 3]], triangles: &[[u32; 3]], stl_regions: &Vec<Region>) -> Vec<RegionGeometry> {
        let mut regions: Vec<RegionGeometry> = Vec::new();
        for r in stl_regions {
            regions.push(RegionGeometry::new(vertices, triangles, r));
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


pub struct RegionGeometry {
    pub name: String,
    pub area: f64,
    pub edge_length: Distribution,
    // m
    pub thickness: Distribution,
    // m, espesor local hacia adentro
    pub dihedral_deg: Distribution,
    // desvío entre normales vecinas, ponderada por largo de arista
}

impl RegionGeometry {
    fn new (vertices: &[[f64; 3]], triangles: &[[u32; 3]], region: &Region) -> RegionGeometry {
        RegionGeometry {
            name: region.name.clone(),
            area: RegionGeometry::calculate_area(vertices, triangles, &region.tris),
            edge_length: Distribution::new(),
            thickness: Distribution::new(),
            dihedral_deg: Distribution::new()
        }
    }

    fn calculate_area(vertices: &[[f64; 3]], triangles: &[[u32; 3]], range: &Range<u32>) -> f64 {
        let mut total_area = 0.0;
        for i in *range {
            let [a, b, c] = triangles[i as usize];
            let [x_a, y_a, z_a] = vertices[a as usize];
            let [x_b, y_b, z_b] = vertices[b as usize];
            let [x_c, y_c, z_c] = vertices[c as usize];

            let [x_ab, y_ab, z_ab] = [x_b - x_a, y_b - y_a, z_b - z_a];
            let [x_ac, y_ac, z_ac] = [x_c - x_a, y_c - y_a, z_c - z_a];

            let [x_n, y_n, z_n] = [y_ab * z_ac - z_ab * y_ac, x_ac * z_ab - x_ab * z_ac, x_ab * y_ac - x_ac * y_ab];
            total_area += (x_n * x_n + y_n * y_n + z_n * z_n).sqrt() * 0.5;
        
        }
        total_area
    }
} 
