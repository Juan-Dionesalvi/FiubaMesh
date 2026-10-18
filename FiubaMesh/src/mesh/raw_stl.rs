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

    /// Determina para cada eje si es menor el valor en el vector min o en Point 
    fn determinate_min(min: &mut [f64;3], point: &Point) {
        min[0] = min[0].min(point.x);
        min[1] = min[1].min(point.y);
        min[2] = min[2].min(point.z);
    }

    /// Determina para cada eje si es mayor el valor en el vector max o en Point
    fn determinate_max(max: &mut [f64;3], point: &Point) {
        max[0] = max[0].max(point.x);
        max[1] = max[1].max(point.y);
        max[2] = max[2].max(point.z);
    }

    /// Calcula el largo de la diagonal de la superficie
    fn calculate_diagonal(min: &[f64; 3], max: &[f64; 3]) -> f64 {
        let mut sum:f64= 0.0;
        for i in 0..3 {
            sum += (max[i] - min[i]).powi(2);
        }
        sum.sqrt()
    }

    /// calcula una tolerancia default que es una parte muy pequeña de la diagonal
    pub fn default_tolerance(&self) -> f64{
        if self.points.is_empty() { return 1e-9; }
        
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Point;

    fn unit_cube_points() -> Vec<Point> {
            vec![
                Point::new(0.0, 0.0, 0.0),
                Point::new(1.0, 0.0, 0.0),
                Point::new(1.0, 1.0, 0.0),
                Point::new(0.0, 1.0, 0.0),
                Point::new(0.0, 0.0, 1.0),
                Point::new(1.0, 0.0, 1.0),
                Point::new(1.0, 1.0, 1.0),
                Point::new(0.0, 1.0, 1.0),
            ]
    }

    fn negative_and_positive_points() -> Vec<Point> {
            vec![
                Point::new(-10.0, -5.0, 2.0),
                Point::new(10.0, 15.0, -8.0),
                Point::new(0.0, 0.0, 0.0),
            ]
        }

    #[test]
    fn test_raw_stl_initialization_is_empty() {
        let raw = RawStl::new();
        assert!(raw.points.is_empty());
        assert!(raw.regions.is_empty());
    }

    #[test]
    fn test_determinate_min_and_max_updates_bounding_box() {
        let points = negative_and_positive_points();

        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];

        for p in &points {
            RawStl::determinate_min(&mut min, p);
            RawStl::determinate_max(&mut max, p);
        }

        assert_eq!(min, [-10.0, -5.0, -8.0]);
        assert_eq!(max, [10.0, 15.0, 2.0]);
    }

    #[test]
    fn test_calculate_diagonal_for_known_box() {
        let min = [0.0, 0.0, 0.0];
        let max = [3.0, 4.0, 0.0];

        let diag = RawStl::calculate_diagonal(&min, &max);
        assert_eq!(diag, 5.0);
    }

    #[test]
    fn test_default_tolerance_calculation_for_unit_cube() {
        let mut raw = RawStl::new();
        raw.points = unit_cube_points();

        let expected_diag = 3.0f64.sqrt();
        let expected_tolerance = expected_diag * 1e-8;

        let tol = raw.default_tolerance();

        assert_eq!(tol, expected_tolerance);
    }

    #[test]
    fn test_default_tolerance_fallback_when_diagonal_is_zero() {
        let mut raw = RawStl::new();

        raw.points.push(Point::new(5.0, 5.0, 5.0));
        raw.points.push(Point::new(5.0, 5.0, 5.0));

        assert_eq!(raw.default_tolerance(), 1e-9);
    }
}