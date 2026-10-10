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
        GeometryReport {
            bbox: BBox::new(),
            triangle_count: triangles.len(),
            total_area: GeometryReport::calculate_area(&vertices, &triangles),
            volume: 0.0,
            regions: GeometryReport::create_regions(surface_mesh.regions)
        }
    }

    fn calculate_area(vertices: &[[f64; 3]], triangles: &[[u32; 3]]) -> f64 {
        let mut total_area = 0.0;
        for [a, b, c] in triangles {
            let [x_a, y_a, z_a] = vertices[*a as usize];
            let [x_b, y_b, z_b] = vertices[*b as usize];
            let [x_c, y_c, z_c] = vertices[*c as usize];

            let [x_ab, y_ab, z_ab] = [x_b - x_a, y_b - y_a, z_b - z_a];
            let [x_ac, y_ac, z_ac] = [x_c - x_a, y_c - y_a, z_c - z_a];

            let [x_n, y_n, z_n] = [y_ab * z_ac - z_ab * y_ac, x_ac * z_ab - x_ab * z_ac, x_ab * y_ac - x_ac * y_ab];
            total_area += (x_n * x_n + y_n * y_n + z_n * z_n).sqrt() * 0.5;
        }
        total_area
    }

    fn create_regions (regions: Vec<Region>) -> Vec<RegionGeometry> {
        vec![]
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
    fn new (name: String) -> RegionGeometry {
        RegionGeometry {
            name: name,
            area: 0.0,
            edge_length: Distribution::new(),
            thickness: Distribution::new(),
            dihedral_deg: Distribution::new()
        }
    }
} 
