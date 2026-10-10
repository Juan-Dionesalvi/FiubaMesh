use super::distribution::Distribution;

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
            thickness: Distribution::empty(),
            dihedral_deg: Distribution::empty()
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
