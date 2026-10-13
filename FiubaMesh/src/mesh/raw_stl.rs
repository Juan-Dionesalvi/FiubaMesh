use crate::mesh::Point;

#[derive(Debug)]
pub struct RawStl {
    pub points: Vec<Point>,
    pub regions: Vec<(String, usize)>
}