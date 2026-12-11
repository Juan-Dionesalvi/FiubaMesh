use crate::surface_parser::Point;
use std::ops::Range;


// Returns the area of the given region
pub fn calculate_area(vertices: &[Point], triangles: &[[u32; 3]], range: &Range<u32>) -> f64 {
    let mut total_area = 0.0;
    for i in range.clone() {
        let v_n = get_triangle_normal_vector(vertices, &triangles[i as usize]);
        total_area += v_n.norm() * 0.5;
    }
    total_area
}

// Returns the normal vector of a triangle
fn get_triangle_normal_vector(vertices: &[Point], triangle: &[u32; 3]) -> Point {
    let [a, b, c] = triangle;
    let v_a = vertices[*a as usize];
    let v_b = vertices[*b as usize];
    let v_c = vertices[*c as usize];

    let v_ab = v_b - v_a;
    let v_ac = v_c - v_a;

    v_ab.cross(&v_ac)
}