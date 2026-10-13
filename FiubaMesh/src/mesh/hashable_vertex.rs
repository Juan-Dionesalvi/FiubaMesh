use super::point::Point;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HashableVertex([u64; 3]);

impl HashableVertex {
    pub fn new(point: Point) -> Self {
        Self([
            point.x.to_bits(),
            point.y.to_bits(),
            point.z.to_bits(),
        ])
    }
}