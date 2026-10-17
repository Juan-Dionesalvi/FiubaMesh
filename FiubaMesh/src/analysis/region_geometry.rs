use super::distribution::Distribution;
use super::analysis_errors::AnalysisError;
use crate::{analysis::histogram::Histogram, mesh::{Point, Region, Topology}};
use std::{f64::{self, consts::PI}, ops::Range};

pub struct RegionGeometry {
    pub name: String,
    pub area: f64,
    pub edge_length: Distribution,
    pub dihedral_deg: Histogram,
}

impl RegionGeometry {
    pub fn new (vertices: &[Point], triangles: &[[u32; 3]], region: &Region, topology: &Topology) -> Result<RegionGeometry, AnalysisError> {
        Ok(RegionGeometry {
            name: region.name.clone(),
            area: Self::calculate_area(vertices, triangles, &region.tris),
            edge_length: Self::calculate_edge_length(vertices, triangles, &region.tris, topology)?,
            dihedral_deg: Self::calculate_dihedral_deg(vertices, triangles, &region.tris, topology)?
        })
    }

    fn calculate_area(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>) -> f64 {
        let mut total_area = 0.0;
        for i in range.clone() {
            let v_n = Self::get_triangle_normal_vector(vertices, &triangles[i as usize]);
            total_area += v_n.norm() * 0.5;
        }
        total_area
    }

    fn calculate_edge_length(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>, topology: &Topology) -> Result<Distribution, AnalysisError> {
        let mut raw_data = Vec::new();
        let neighbors = &topology.neighbors;

        for triangle in range.clone() {
            let t1 = triangles[triangle as usize];
            for neighbor in neighbors[triangle as usize] {
                if triangle < neighbor {
                    let t2 = triangles[neighbor as usize];
                    
                    let [p1, p2] = Self::get_edge_in_common(vertices, &t1, &t2);

                    raw_data.push((p2 - p1).norm());
                }
            }
        }

        Distribution::new(raw_data)
    }

    fn get_edge_in_common(vertices: &[Point], t1: &[u32; 3], t2: &[u32; 3]) -> [Point; 2] {
        let mut res: [usize; 2] = [0; 2];
        let mut n = 0;

        for &x in t2 {
            if t1.contains(&x) {
                res[n] = x as usize;
                n += 1;
            }
        }

        [vertices[res[0]], vertices[res[1]]]
    }

    fn calculate_dihedral_deg(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>, topology: &Topology) -> Result<Histogram, AnalysisError> {
        const BIN_DIHEDRAL_DEGREE: usize = 5;
        let mut degrees = Vec::new();
        let mut distances = Vec::new();
        let neighbors = &topology.neighbors;

        for triangle in range.clone() {
            let t1 = triangles[triangle as usize];
            for neighbor in neighbors[triangle as usize] {
                if triangle < neighbor {
                    let t2 = triangles[neighbor as usize];
                    
                    let n1 = Self::get_triangle_normal_vector(vertices, &t1);
                    let n2 = Self::get_triangle_normal_vector(vertices, &t2);
                    
                    if n1.norm() * n2.norm() != 0.0 {
                        if let Some(angle) = n1.angle(&n2) {
                            degrees.push((angle  * 180.0 / PI) as usize);

                            let [p1, p2] = Self::get_edge_in_common(vertices, &t1, &t2);
                            distances.push((p2 - p1).norm());
                        }
                        // ignoring None case because it shouldnt get accounted
                    }
                }
            }
        }

        match Histogram::new(&degrees, &distances, BIN_DIHEDRAL_DEGREE) {
            Ok(histogram) => return Ok(histogram),
            Err(_) => return Err(AnalysisError::SystemFailureError),
        }
    }

    fn get_triangle_normal_vector(vertices: &[Point], triangle: &[u32; 3]) -> Point {
        let [a, b, c] = triangle;
        let v_a = vertices[*a as usize];
        let v_b = vertices[*b as usize];
        let v_c = vertices[*c as usize];

        let v_ab = v_b - v_a;
        let v_ac = v_c - v_a;

        v_ab.cross(&v_ac)
    }

    pub fn get_region_name(&self) -> &str {
        &self.name
    }


    pub fn get_edge_count(&self) -> usize {
        self.edge_length.len()
    }

    pub fn get_nonfinite_edge_count(&self) -> usize {
        self.edge_length.n_nonfinite()
    }

    pub fn get_avg_edge(&self) -> f64 {
        self.edge_length.avg()
    }

    pub fn get_median_edge(&self) -> f64 {
        self.edge_length.median()
    }

    pub fn get_min_edge(&self) -> f64 {
        self.edge_length.min()
    }

    pub fn get_max_edge(&self) -> f64 {
        self.edge_length.max()
    }

    pub fn get_quantile_edge(&self, q: usize) -> Result<f64, AnalysisError> {
        self.edge_length.quantile(q)
    }

    pub fn get_fraction_edge_below(&self, x: f64) -> usize {
        self.edge_length.fraction_below(x)
    }


    pub fn get_dihedral_bin(&self) -> usize {
        self.dihedral_deg.get_bin()
    }

    pub fn get_nonfinite_dihedral_count(&self) -> usize {
        self.dihedral_deg.get_nonfinite_count()
    }

    pub fn get_dihedral_frequency(&self, degrees: usize) -> f64 {
        self.dihedral_deg.get_frequency(degrees)
    }
} 
