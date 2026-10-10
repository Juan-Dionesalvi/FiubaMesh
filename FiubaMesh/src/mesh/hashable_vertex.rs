#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HashableVertex([u64; 3]);

impl HashableVertex {
    pub fn new(coords: [f64; 3]) -> Self {
        Self([
            coords[0].to_bits(),
            coords[1].to_bits(),
            coords[2].to_bits(),
        ])
    }
}