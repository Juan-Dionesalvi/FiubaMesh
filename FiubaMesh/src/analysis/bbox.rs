pub struct BBox {
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
    z_min: f64,
    z_max: f64,
}
impl BBox {
    pub fn new(vertices: &[[f64; 3]]) -> BBox {
        let mut x_min: f64 = vertices[0][0];
        let mut x_max: f64 = vertices[0][0];
        let mut y_min: f64 = vertices[0][0];
        let mut y_max: f64 = vertices[0][0];
        let mut z_min: f64 = vertices[0][0];
        let mut z_max: f64 = vertices[0][0];

        for [x, y, z] in vertices {
            if *x < x_min {
                x_min = *x;
            } else if *x > x_max {
                x_max = *x
            }

            if *y < y_min {
                y_min = *y;
            } else if *y > y_max {
                y_max = *y
            }

            if *z < z_min {
                z_min = *z;
            } else if *z > z_max {
                z_max = *z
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
