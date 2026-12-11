use crate::surface_parser::Point;

pub struct BBox {
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
    z_min: f64,
    z_max: f64,
}

impl BBox {
    // Vertices must contain at least one vertex
    // Creates a minimal bounding box axis-aligned that contains every vertex in vertices 
    pub fn new(vertices: &[Point]) -> BBox {
        let mut x_min: f64 = vertices[0].x;
        let mut x_max: f64 = vertices[0].x;
        let mut y_min: f64 = vertices[0].y;
        let mut y_max: f64 = vertices[0].y;
        let mut z_min: f64 = vertices[0].z;
        let mut z_max: f64 = vertices[0].z;

        for vertice in vertices {
            if vertice.x < x_min {
                x_min = vertice.x;
            } else if vertice.x > x_max {
                x_max = vertice.x
            }

            if vertice.y < y_min {
                y_min = vertice.y;
            } else if vertice.y > y_max {
                y_max = vertice.y
            }

            if vertice.z < z_min {
                z_min = vertice.z;
            } else if vertice.z > z_max {
                z_max = vertice.z
            }
        }

        BBox {x_min, x_max, y_min, y_max, z_min, z_max}
    }

    // Returns two specific points from the bbox, the one with the minimal x, y, z and the one with maximal x, y, z
    pub fn get_extrema(&self) -> [Point; 2] {
        [
            Point::new(self.x_min, self.y_min, self.z_min),
            Point::new(self.x_max, self.y_max, self.z_max),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bbox_is_initialized_properly() {
        let vertices = vec![Point::new(1.0, 0.0, 0.0),
                                        Point::new(-1.0, 0.0, 0.0),
                                        Point::new(0.0, 2.0, 0.0),
                                        Point::new(0.0, -2.0, 0.0),
                                        Point::new(0.0, 0.0, 3.0),
                                        Point::new(0.0, 0.0, -3.0)];
        let bbox = BBox::new(&vertices);

        assert!(bbox.x_min == -1.0);
        assert!(bbox.x_max == 1.0);
        assert!(bbox.y_min == -2.0);
        assert!(bbox.y_max == 2.0);
        assert!(bbox.z_min == -3.0);
        assert!(bbox.z_max == 3.0);
    }

    #[test]
    fn test_bbox_returns_extrema_properly() {
        let vertices = vec![Point::new(1.0, 0.0, 0.0),
                                        Point::new(-1.0, 0.0, 0.0),
                                        Point::new(0.0, 2.0, 0.0),
                                        Point::new(0.0, -2.0, 0.0),
                                        Point::new(0.0, 0.0, 3.0),
                                        Point::new(0.0, 0.0, -3.0)];
        let bbox = BBox::new(&vertices);

        let [min, max] = bbox.get_extrema();
        assert!(min == Point::new(-1.0, -2.0, -3.0));
        assert!(max == Point::new(1.0, 2.0, 3.0));
    }
}