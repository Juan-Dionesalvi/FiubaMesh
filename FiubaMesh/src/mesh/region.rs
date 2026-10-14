use std::ops::Range;
use serde::{Serialize, Deserialize};
#[derive(Debug, Serialize, Deserialize)]
pub struct Region {
    pub name: String,
    pub tris: Range<u32>,
}

impl Region {
    pub fn new(name: &String, start_tri: u32, end_tri: u32) -> Self {
        Self {
            name: name.clone(),
            tris: start_tri..end_tri,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_region_creation_and_bounds() {
        let region = Region {
            name: String::from("inlet"),
            tris: 0..150,
        };

        assert_eq!(region.name, "inlet");
        assert_eq!(region.tris.start, 0);
        assert_eq!(region.tris.end, 150);
        assert_eq!(region.tris.len(), 150);
    }

    #[test]
    fn test_region_contains_triangle_index() {
        let region = Region {
            name: String::from("outlet"),
            tris: 10..20,
        };

        assert!(region.tris.contains(&10));
        assert!(region.tris.contains(&19));
        assert!(!region.tris.contains(&20));
        assert!(!region.tris.contains(&9));
    }
}
