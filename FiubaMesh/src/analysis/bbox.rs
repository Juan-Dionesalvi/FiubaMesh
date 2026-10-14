use crate::mesh::Point;

pub struct BBox {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
    pub z_min: f64,
    pub z_max: f64,
}

impl BBox {
    pub fn new(vertices: &Vec<Point>) -> BBox {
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

    pub fn get_extremas(&self) -> [Point; 8] {
        let (x0, x1) = (self.x_min, self.x_max);
        let (y0, y1) = (self.y_min, self.y_max);
        let (z0, z1) = (self.z_min, self.z_max);

        [
            // Cara inferior (z_min)
            Point::new(x0, y0, z0),
            Point::new(x1, y0, z0),
            Point::new(x1, y1, z0),
            Point::new(x0, y1, z0),
            
            // Cara superior (z_max)
            Point::new(x0, y0, z1),
            Point::new(x1, y0, z1),
            Point::new(x1, y1, z1),
            Point::new(x0, y1, z1),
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
    fn test_bbox_extremas_are_organized_properly() {
        let vertices = vec![Point::new(1.0, 0.0, 0.0),
                                        Point::new(-1.0, 0.0, 0.0),
                                        Point::new(0.0, 2.0, 0.0),
                                        Point::new(0.0, -2.0, 0.0),
                                        Point::new(0.0, 0.0, 3.0),
                                        Point::new(0.0, 0.0, -3.0)];
        let bbox = BBox::new(&vertices);
        let extremas = bbox.get_extremas();

        assert!(extremas[0] == Point::new(-1.0, -2.0, -3.0));
        assert!(extremas[1] == Point::new(1.0, -2.0, -3.0));
        assert!(extremas[2] == Point::new(1.0, 2.0, -3.0));
        assert!(extremas[3] == Point::new(-1.0, 2.0, -3.0));

        assert!(extremas[4] == Point::new(-1.0, -2.0, 3.0));
        assert!(extremas[5] == Point::new(1.0, -2.0, 3.0));
        assert!(extremas[6] == Point::new(1.0, 2.0, 3.0));
        assert!(extremas[7] == Point::new(-1.0, 2.0, 3.0));
    }
}