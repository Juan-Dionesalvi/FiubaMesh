use super::analysis_errors::AnalysisError;

#[derive(Debug, PartialEq)]
pub struct Distribution {
    metrics: Vec<f64>,
    n: usize,
    n_nonfinite: usize,
    avg: f64,
}

impl Distribution {
    pub fn new(raw_data: Vec<f64>) -> Result<Distribution, AnalysisError> { 
        let mut data: Vec<f64> = Vec::new();
        let mut n_nonfinite = 0;
        for x in raw_data {
            if x.is_finite() {
                data.push(x);
            } else {
                n_nonfinite += 1;
            }
        }
        
        if data.len() == 0 {
            return Err(AnalysisError::NoFiniteDataError.into());
        }

        data.sort_by(|a, b| a.total_cmp(b));
        let avg= data.iter().sum::<f64>() / (data.len() as f64);

        let metrics = Distribution::get_metrics(data);
        let n = metrics.len();
        
        Ok(Distribution { metrics, n, n_nonfinite, avg }) 
    }

    fn get_metrics(data: Vec<f64>) -> Vec<f64> {
        if data.len() <= 101 {
            return data;
        }

        let mut metrics = Vec::new();
        for i in 0..101 {
            metrics.push(data[i * (data.len() - 1) / 100]);
        }

        metrics
    }

    pub fn n(&self) -> usize {
        self.n
    }

    pub fn n_nonfinite(&self) -> usize {
        self.n_nonfinite
    }

    pub fn avg(&mut self) -> f64 {
        self.avg
    }

    pub fn median(&mut self) -> f64 {
        self.metrics[self.metrics.len() / 2]
    }

    pub fn min(&mut self) -> f64 {
        self.metrics[0]
    }

    pub fn max(&mut self) -> f64 {
        self.metrics[self.metrics.len() - 1]
    }

    // q is a number ranging from 0 to 100 representing a percentage
    pub fn quantile(&mut self, q: usize) -> Result<f64, AnalysisError> {
        if q > 100 {
            return Err(AnalysisError::InvalidQuantileError { q });
        }
        
        Ok(self.metrics[q * (self.metrics.len() - 1) / 100])
    }

    pub fn fraction_below(&mut self, x: f64) -> usize {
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
            return izq * 100 / self.metrics.len()
        }
        0
    }
}

#[cfg(test)]
mod functional_tests {
    use super::*;

    #[test]
    fn test_distribution_saves_elements_properly() {
        let dist = Distribution::new(vec![1.0, 0.0, -1.0, -1.0, -4.0, 3.0]).unwrap();

        assert!(dist.n() == 6);
        assert!(dist.n_nonfinite() == 0);
    }

    #[test]
    fn test_distribution_calculates_avg_properly () {
        let mut dist = Distribution::new(vec![1.0, 0.0, -1.0, -1.0, 4.0, 3.0]).unwrap();

        assert!(dist.avg() == 1.0);
    }

    #[test]
    fn test_distribution_calculates_median_properly () {
        let mut dist = Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]).unwrap();

        assert!(dist.median() == 2.0);
    }

    #[test]
    fn test_distribution_calculates_min_properly () {
        let mut dist = Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]).unwrap();

        assert!(dist.min() == -1.0);
    }

    #[test]
    fn test_distribution_calculates_max_properly () {
        let mut dist = Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]).unwrap();

        assert!(dist.max() == 4.0);
    }

    #[test]
    fn test_distribution_calculates_quantile_q_properly () {
        let mut dist = Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]).unwrap();

        assert!(dist.quantile(80) == Ok(3.0));
    }

    #[test]
    fn test_distribution_calculates_fraction_below_x_properly () {
        let mut dist = Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]).unwrap();

        assert!(dist.fraction_below(2.0) == 40);
    }

    #[test]
    fn test_distribution_calculates_fraction_below_min_returns_0 () {
        let mut dist = Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]).unwrap();
        let min = dist.min();

        assert!(dist.fraction_below(min) == 0);
    }
}

#[cfg(test)]
mod error_tests {
    use super::*;

    #[test]
    fn test_cannot_create_a_distribution_out_of_a_vec_without_data() {
        assert_eq!(Distribution::new(Vec::new()), Err(AnalysisError::NoFiniteDataError));

    }

    #[test]
    fn test_cannot_create_a_distribution_out_of_a_vec_with_no_finite_data() {
        assert_eq!(Distribution::new(vec![f64::NAN]), Err(AnalysisError::NoFiniteDataError));
    }

    #[test]
    fn test_invalid_quantile_q_fails() {
        let mut dist = Distribution::new(vec![0.0]).unwrap();
        
        assert_eq!(dist.quantile(101), Err(AnalysisError::InvalidQuantileError { q: 101 }));
    }
}