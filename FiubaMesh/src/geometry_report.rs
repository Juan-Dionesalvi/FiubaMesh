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



struct BBox {
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
    z_min: f64,
    z_max: f64,
}
impl BBox {
    pub fn new(vertices: &[[f64; 3]]) -> BBox {
        let mut x_min: f64 = vertices[0][0];
        let mut x_max: f64 = vertices[0][0];
        let mut y_min: f64 = vertices[0][0];
        let mut y_max: f64 = vertices[0][0];
        let mut z_min: f64 = vertices[0][0];
        let mut z_max: f64 = vertices[0][0];

        for [x, y, z] in vertices {
            if *x < x_min {
                x_min = *x;
            } else if *x > x_max {
                x_max = *x
            }

            if *y < y_min {
                y_min = *y;
            } else if *y > y_max {
                y_max = *y
            }

            if *z < z_min {
                z_min = *z;
            } else if *z > z_max {
                z_max = *z
            }
        }

        BBox {x_min, x_max, y_min, y_max, z_min, z_max}
    }

    pub fn get_extremos(&self) -> [[f64; 3]; 8] {
        let (x0, x1) = (self.x_min, self.x_max);
        let (y0, y1) = (self.y_min, self.y_max);
        let (z0, z1) = (self.z_min, self.z_max);

        [
            // Cara inferior (z_min)
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            // Cara superior (z_max)
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
        ]
    }
}

struct Distribution {
    metrics: Vec<f64>,
    n_nonfinite: usize,
}
impl Distribution {
    pub fn new<F>(vertices: &[[f64; 3]], triangles: &[[u32; 3]], mut f: F) -> Distribution
    where
        F: FnMut(&[[f64; 3]; 3], &mut Vec<f64>),
    {
        let mut metrics: Vec<f64> = Vec::with_capacity(triangles.len());
        let mut scratch: Vec<f64> = Vec::with_capacity(3);
        let mut n_nonfinite = 0usize;

        for tri in triangles {
            let p = [
                vertices[tri[0] as usize],
                vertices[tri[1] as usize],
                vertices[tri[2] as usize],
            ];
            scratch.clear();
            f(&p, &mut scratch);
            for &v in &scratch {
                if v.is_finite() {
                    metrics.push(v);
                } else {
                    n_nonfinite += 1;
                }
            }
        }

        metrics.sort_unstable_by(|a, b| a.total_cmp(b));

        Distribution { metrics, n_nonfinite }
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
            bbox: BBox::new(&vertices),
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
            edge_length: Distribution::new(vertices, triangles, RegionGeometry::get_triangle_edge_length),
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
            total_area += RegionGeometry::get_edge_length(x_n, y_n, z_n) * 0.5;
        
        }
        total_area
    }

    fn get_triangle_edge_length(vertices: &[[f64; 3]; 3], scratch: &mut Vec<f64>) {
        for [x_u, y_u, z_u] in vertices {
            scratch.push(RegionGeometry::get_edge_length(*x_u, *y_u, *z_u));
        }
    }

    fn get_edge_length(x: f64, y: f64, z: f64) -> f64 {
        (x * x + y * y + z * z).sqrt()
    }
} 
