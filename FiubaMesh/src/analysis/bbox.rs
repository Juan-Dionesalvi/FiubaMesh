use crate::mesh::Point;

pub struct BBox {
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
    z_min: f64,
    z_max: f64,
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

    pub fn get_extremos(&self) -> [[f64; 3]; 8] {
        let (x0, x1) = (self.x_min, self.x_max);
        let (y0, y1) = (self.y_min, self.y_max);
        let (z0, z1) = (self.z_min, self.z_max);

        [
            // Cara inferior (z_min)
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y1, z0],
            [x0, y1, z0],
            // Cara superior (z_max)
            [x0, y0, z1],
            [x1, y0, z1],
            [x1, y1, z1],
            [x0, y1, z1],
        ]
    }
}
