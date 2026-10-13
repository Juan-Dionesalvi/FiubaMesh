use super::distribution::Distribution;
use crate::mesh::{Region, Topology, Point};
use std::ops::Range;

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
    pub fn new (vertices: &Vec<Point>, triangles: &[[u32; 3]], region: &Region, topology: &Topology) -> RegionGeometry {
        RegionGeometry {
            name: region.name.clone(),
            area: RegionGeometry::calculate_area(vertices, triangles, &region.tris),
            edge_length: Distribution::new(),
            thickness: Distribution::new(),
            dihedral_deg: RegionGeometry::calculate_dihedral_deg(vertices, triangles, &region.tris, topology)
        }
    }

    fn calculate_area(vertices: &Vec<Point>, triangles: &[[u32; 3]], range: &Range<u32>) -> f64 {
        let mut total_area = 0.0;
        for i in range.clone() {
            let v_n = RegionGeometry::get_triangle_normal_vector(vertices, &triangles[i as usize]);
            total_area += v_n.norm() * 0.5;
        }
        total_area
    }

    fn calculate_dihedral_deg(vertices: &Vec<Point>, triangles: &[[u32; 3]], range: &Range<u32>, topology: &Topology) -> Distribution {
        let mut dist = Distribution::new();
        let neighbors = &topology.neighbors;

        for triangle in range.clone() {
            let t1 = triangles[triangle as usize];
            for neighbor in neighbors[triangle as usize] {
                if triangle < neighbor {
                    let t2 = triangles[neighbor as usize];
                    
                    let n1 = RegionGeometry::get_triangle_normal_vector(vertices, &t1);
                    let n2 = RegionGeometry::get_triangle_normal_vector(vertices, &t2);
                    
                    if n1.norm() * n2.norm() != 0.0 {
                        dist.push(n1.angle(&n2).unwrap());
                    }
                }
            }
        }

        dist
    }

    fn get_triangle_normal_vector(vertices: &Vec<Point>, triangle: &[u32; 3]) -> Point {
        let [a, b, c] = triangle;
        let v_a = vertices[*a as usize];
        let v_b = vertices[*b as usize];
        let v_c = vertices[*c as usize];

        let v_ab = v_b - v_a;
        let v_ac = v_c - v_a;

        v_ab.cross(&v_ac)
    }
} 
