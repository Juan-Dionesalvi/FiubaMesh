
// Contains the information form the layers of a region
#[derive(Debug, Default)]
pub struct PatchLayers {
    patch: String,
    faces: u64,
    layers: f64,
    thickness_m: f64,
    thickness_pct: f64,
}

impl PatchLayers {
    pub fn new(
        patch_name: String,
        faces: u64,
        layers: f64,
        thickness_m: f64,
        thickness_pct: f64,
    ) -> PatchLayers {
        PatchLayers {
            patch: patch_name,
            faces,
            layers,
            thickness_m,
            thickness_pct,
        }
    }
    // returns the patch name
    pub fn get_patch_name(&self) -> &String {
        &self.patch
    }

    // returns the total faces
    pub fn get_total_faces(&self) -> u64 {
        self.faces
    }

    // returns the total layers
    pub fn get_total_layers(&self) -> f64 {
        self.layers
    }

    // returns the thickness
    pub fn get_thickness_m(&self) -> f64 {
        self.thickness_m
    }

    // returns the percentage of thickness
    pub fn get_thickness_pct(&self) -> f64 {
        self.thickness_pct
    }
}

#[cfg(test)]
mod test {

    use super::*;

    #[test]
    fn test_patch_getters_return_correct_information() {
        let patch = PatchLayers::new("Region0".to_string(), 10, 10.5, 0.5, 99.01);

        assert_eq!(patch.get_patch_name(), "Region0");
        assert_eq!(patch.get_total_faces(), 10);
        assert_eq!(patch.get_total_layers(), 10.5);
        assert_eq!(patch.get_thickness_m(), 0.5);
        assert_eq!(patch.get_thickness_pct(), 99.01);
    }
}
