use std::ops::{Add, Sub};
use serde::{Serialize, Deserialize};
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}
 
impl Point {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Point { x, y, z }
    }
 
    pub fn norm(&self) -> f64 {
        self.dot(self).sqrt()
    }
 
    pub fn dot(&self, other: &Point) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }
 
    pub fn cross(&self, other: &Point) -> Point {
        Point::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }
 
    pub fn angle(&self, other: &Point) -> Option<f64> {
        let denom = self.norm() * other.norm();
        if denom == 0.0 {
            return None;
        }
        // clamp to avoid NaN because of rounding errors (ej: 1.0000000000000002)
        let cos = (self.dot(other) / denom).clamp(-1.0, 1.0);
        Some(cos.acos())
    }

    pub fn distance_squared(&self, other: &Point) -> f64{
        (self.x - other.x).powi(2) + (self.y - other.y).powi(2) + (self.z - other.z).powi(2)
    } 
}
 
impl Add for Point {
    type Output = Point;
    fn add(self, other: Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}
 
impl<'a> Add<&'a Point> for &'a Point {
    type Output = Point;
    fn add(self, other: &Point) -> Point {
        Point::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}
 
impl Sub for Point {
    type Output = Point;
    fn sub(self, other: Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}
 
impl<'a> Sub<&'a Point> for &'a Point {
    type Output = Point;
    fn sub(self, other: &Point) -> Point {
        Point::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_4};

    const TOLERANCE: f64 = 1e-12;

    #[test]
    fn test_point_gets_initialized_properly() {
        let point = Point::new(1.0, 2.0, 3.0);

        assert!(point.x == 1.0);
        assert!(point.y == 2.0);
        assert!(point.z == 3.0);
    }

    #[test]
    fn test_point_norm_is_calculated_properly() {
        let point = Point::new(1.0, 2.0, 2.0);

        assert!(point.norm() == 3.0);
    }

    #[test]
    fn test_point_dot_product_is_calculated_properly() {
        let p1 = Point::new(1.0, 2.0, 3.0);
        let p2 = Point::new(1.0, 2.0, 2.0);

        assert!(p1.dot(&p2) == 11.0);
    }

    #[test]
    fn test_point_cross_product_is_calculated_properly() {
        let p1 = Point::new(1.0, 0.0, 0.0);
        let p2 = Point::new(0.0, 1.0, 0.0);

        assert!(p1.cross(&p2) == Point::new(0.0, 0.0, 1.0));
    }    

    #[test]
    fn test_point_angle_is_calculated_properly() {
        let p1 = Point::new(1.0, 0.0, 0.0);
        let p2 = Point::new(1.0, 1.0, 0.0);

        if let Some(angle) = p1.angle(&p2) {
            assert!(FRAC_PI_4 - TOLERANCE < angle  && angle < FRAC_PI_4 + TOLERANCE);
        } else {
            panic!("Some was expected, but angle method returned None");
        }
    }

    #[test]
    fn test_point_angle_with_a_null_point_returns_none() {
        let p1 = Point::new(0.0, 0.0, 0.0);
        let p2 = Point::new(1.0, 1.0, 0.0);

        assert!(p1.angle(&p2) == None);
    }

    #[test]
    fn test_point_sum_is_calculated_properly() {
        let p1 = Point::new(0.0, 0.0, 1.0);
        let p2 = Point::new(1.0, 1.0, 0.0);

        assert!(p1+p2 == Point::new(1.0, 1.0, 1.0));
    }

    #[test]
    fn test_point_sub_is_calculated_properly() {
        let p1 = Point::new(1.0, 1.0, 0.0);
        let p2 = Point::new(0.0, 0.0, 1.0);

        assert!(p1-p2 == Point::new(1.0, 1.0, -1.0));
    }
}