pub struct Distribution {
    metrics: Vec<f64>,
    n_nonfinite: usize,
    is_ordered: bool,
}

impl Distribution {
    pub fn new() -> Distribution { Distribution { metrics: Vec::new(), n_nonfinite: 0, is_ordered: true } }

    fn order(&mut self) {
        self.metrics.sort_by(|a, b| a.total_cmp(b));
        self.is_ordered = true;
    }

    pub fn push(&mut self, value: f64) {
        if value.is_finite() {
            self.metrics.push(value);
            self.is_ordered = false;
        } else {
            self.n_nonfinite += 1;
        }
    }

    pub fn n(&self) -> usize {
        self.metrics.len()
    }

    pub fn n_nonfinite(&self) -> usize {
        self.n_nonfinite
    }

    pub fn avg(&mut self) -> f64 {
        self.metrics.iter().sum::<f64>() / self.metrics.len() as f64
    }

    pub fn median(&mut self) -> f64 {
        if !self.is_ordered {
            self.order();
        } 
        self.metrics[self.metrics.len() / 2]
    }

    pub fn min(&mut self) -> f64 {
        if !self.is_ordered {
            self.order();
        } 
        self.metrics[0]
    }

    pub fn max(&mut self) -> f64 {
        if !self.is_ordered {
            self.order();
        }
        self.metrics[self.metrics.len() - 1]
    }

    // q is a number ranging from 0 to 100 representing a percentage
    pub fn quantile(&mut self, q: usize) -> f64 {
        if !self.is_ordered {
            self.order();
        }        
        self.metrics[q * (self.metrics.len() - 1) / 100]
    }

    pub fn fraction_below(&mut self, x: f64) -> usize {
        if !self.is_ordered {
            self.order();
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn get_vertices_x(vertices: &[[f64; 3]; 3], scratch: &mut Vec<f64>) {
        for v in vertices {
            scratch.push(v[0]);
        }
    }

    #[test]
    fn test_empty_distribution_has_0_elements() {
        let dist = Distribution::new();

        assert!(dist.n() == 0);
        assert!(dist.n_nonfinite() == 0);
    }

    #[test]
    fn test_distribution_saves_elements_properly() {
        let mut dist = Distribution::new();
        dist.push(1.0);
        dist.push(0.0);
        dist.push(-1.0);
        dist.push(-1.0);
        dist.push(-4.0);
        dist.push(3.0);

        assert!(dist.n() == 6);
        assert!(dist.n_nonfinite() == 0);
    }

    #[test]
    fn test_distribution_saves_nonfinite_properly() {
        let mut dist = Distribution::new();
        dist.push(f64::NAN);

        assert!(dist.n() == 0);
        assert!(dist.n_nonfinite() == 1);
    }

    #[test]
    fn test_distribution_calculates_avg_properly () {
        let mut dist = Distribution::new();
        dist.push(1.0);
        dist.push(0.0);
        dist.push(-1.0);
        dist.push(-1.0);
        dist.push(4.0);
        dist.push(3.0);

        assert!(dist.avg() == 1.0);
    }

    #[test]
    fn test_distribution_calculates_median_properly () {
        let mut dist = Distribution::new();
        dist.push(2.0);
        dist.push(-1.0);
        dist.push(-1.0);
        dist.push(4.0);
        dist.push(3.0);

        assert!(dist.median() == 2.0);
    }

    #[test]
    fn test_distribution_calculates_min_properly () {
        let mut dist = Distribution::new();
        dist.push(2.0);
        dist.push(-1.0);
        dist.push(-1.0);
        dist.push(4.0);
        dist.push(3.0);

        assert!(dist.median() == -1.0);
    }

    #[test]
    fn test_distribution_calculates_max_properly () {
        let mut dist = Distribution::new();
        dist.push(2.0);
        dist.push(-1.0);
        dist.push(-1.0);
        dist.push(4.0);
        dist.push(3.0);

        assert!(dist.max() == 4.0);
    }

    #[test]
    fn test_distribution_calculates_quantile_q_properly () {
        let mut dist = Distribution::new();
        dist.push(2.0);
        dist.push(-1.0);
        dist.push(-1.0);
        dist.push(4.0);
        dist.push(3.0);

        assert!(dist.quantile(80) == 3.0);
    }

    #[test]
    fn test_distribution_calculates_fraction_below_x_properly () {
        let mut dist = Distribution::new();
        dist.push(2.0);
        dist.push(-1.0);
        dist.push(-1.0);
        dist.push(4.0);
        dist.push(3.0);

        assert!(dist.fraction_below(2.0) == 60);
    }
}