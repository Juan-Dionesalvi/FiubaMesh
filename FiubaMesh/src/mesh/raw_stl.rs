use crate::mesh::Point;

#[derive(Debug)]
pub struct RawStl {
    pub points: Vec<Point>,
    pub regions: Vec<(String, usize)>
}

impl RawStl {
    pub fn new() -> RawStl {
        Self {points: Vec::new(), regions: Vec::new()}
    }

    fn determinate_min(min: &mut [f64;3], point: &Point) {
        min[0] = min[0].min(point.x);
        min[1] = min[1].min(point.y);
        min[2] = min[2].min(point.z);
    }

    fn determinate_max(max: &mut [f64;3], point: &Point) {
        max[0] = max[0].max(point.x);
        max[1] = max[1].max(point.y);
        max[2] = max[2].max(point.z);
    }

    fn calculate_diagonal(min: &[f64; 3], max: &[f64; 3]) -> f64 {
        let mut sum:f64= 0.0;
        for i in 0..3 {
            sum += (max[i] - min[i]).powi(2);
        }
        sum.sqrt()
    }

    pub fn default_tolerance(&self) -> f64{
        let mut min = [f64::INFINITY;3];
        let mut max = [f64::NEG_INFINITY;3];
        for point in &self.points {
            Self::determinate_min(&mut min, &point);
            Self::determinate_max(&mut max, &point);
        }
        let diag = Self::calculate_diagonal(&min, &max);
        if diag * 1e-8 > 0.0 {
            diag * 1e-8
        } else {
            1e-9
        }
    }
}