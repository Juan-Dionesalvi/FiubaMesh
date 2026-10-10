pub struct Distribution {
    metrics: Vec<f64>,
    n_nonfinite: usize,
}

impl Distribution {
    pub fn new<F>(vertices: &[[f64; 3]], triangles: &[[u32; 3]], mut f: F) -> Distribution
    where
        F: FnMut(&[[f64; 3]; 3], &mut Vec<f64>),
    {
        let mut metrics: Vec<f64> = Vec::with_capacity(triangles.len());
        let mut scratch: Vec<f64> = Vec::with_capacity(3);
        let mut n_nonfinite = 0usize;

        for tri in triangles {
            let p = [
                vertices[tri[0] as usize],
                vertices[tri[1] as usize],
                vertices[tri[2] as usize],
            ];
            scratch.clear();
            f(&p, &mut scratch);
            for &v in &scratch {
                if v.is_finite() {
                    metrics.push(v);
                } else {
                    n_nonfinite += 1;
                }
            }
        }

        metrics.sort_unstable_by(|a, b| a.total_cmp(b));

        Distribution { metrics, n_nonfinite }
    }

    pub fn empty() -> Distribution {
        Distribution { metrics: vec![], n_nonfinite: 0 }
    }

    pub fn n(&self) -> usize {
        self.metrics.len()
    }

    pub fn n_nonfinite(&self) -> usize {
        self.n_nonfinite
    }

    pub fn avg(&self) -> f64 {
        self.metrics.iter().sum::<f64>() / self.metrics.len() as f64
    }

    pub fn median(&self) -> f64 {
        self.metrics[self.metrics.len() / 2]
    }

    pub fn min(&self) -> f64 {
        self.metrics[0]
    }

    pub fn max(&self) -> f64 {
        self.metrics[self.metrics.len() - 1]
    }

    // q is a number ranging from 0 to 100 representing a percentage
    pub fn quantile(&self, q: usize) -> f64 {
        self.metrics[q / self.metrics.len()]
    }

    pub fn fraction_below(&self, x: f64) -> usize {
        let mut izq = 0;
        let mut der = self.metrics.len();

        while izq < der {
            let medio = izq + (der - izq) / 2;

            if self.metrics[medio] < x {
                izq = medio + 1;
            } else {
                der = medio;
            }
        }

        if izq > 0 {
            izq * 100 / self.metrics.len()
        } else {
            0
        }
    }
}
// Distribution: n(), min(), max(), quantile(q), fraction_below(x)
