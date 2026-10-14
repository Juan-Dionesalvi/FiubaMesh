use super::analysis_errors::AnalysisError;

#[derive(Debug, Clone)]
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

    pub fn avg(&mut self) -> Result<f64, AnalysisError> {
        if self.metrics.len() == 0 {
            return Err(AnalysisError::EmptyDistribution.into());
        }

        Ok(self.metrics.iter().sum::<f64>() / self.metrics.len() as f64)
    }

    pub fn median(&mut self) -> Result<f64, AnalysisError> {
        if self.metrics.len() == 0 {
            return Err(AnalysisError::EmptyDistribution.into());
        }

        if !self.is_ordered {
            self.order();
        } 
        Ok(self.metrics[self.metrics.len() / 2])
    }

    pub fn min(&mut self) -> Result<f64, AnalysisError> {
        if self.metrics.len() == 0 {
            return Err(AnalysisError::EmptyDistribution.into());
        }
        
        if !self.is_ordered {
            self.order();
        } 
        Ok(self.metrics[0])
    }

    pub fn max(&mut self) -> Result<f64, AnalysisError> {
        if self.metrics.len() == 0 {
            return Err(AnalysisError::EmptyDistribution.into());
        }
        
        if !self.is_ordered {
            self.order();
        }
        Ok(self.metrics[self.metrics.len() - 1])
    }

    // q is a number ranging from 0 to 100 representing a percentage
    pub fn quantile(&mut self, q: usize) -> Result<f64, AnalysisError> {
        if self.metrics.len() == 0 {
            return Err(AnalysisError::EmptyDistribution.into());
        } else if q > 100 {
            return Err(AnalysisError::InvalidQuantile { q });
        }
        
        if !self.is_ordered {
            self.order();
        }        
        Ok(self.metrics[q * (self.metrics.len() - 1) / 100])
    }

    pub fn fraction_below(&mut self, x: f64) -> Result<usize, AnalysisError> {
        if self.metrics.len() == 0 {
            return Err(AnalysisError::EmptyDistribution.into());
        }
        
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
            Ok(izq * 100 / self.metrics.len())
        } else {
            Ok(0)
        }
    }
}

#[cfg(test)]
mod functional_tests {
    use super::*;

    fn dist_from(values: &[f64]) -> Distribution {
        let mut dist = Distribution::new();
        for &v in values {
            dist.push(v);
        }
        dist
    }

    #[test]
    fn test_empty_distribution_has_0_elements() {
        let dist = Distribution::new();

        assert!(dist.n() == 0);
        assert!(dist.n_nonfinite() == 0);
    }

    #[test]
    fn test_distribution_saves_elements_properly() {
        let dist = dist_from(&[1.0, 0.0, -1.0, -1.0, -4.0, 3.0]);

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
    fn test_distribution_calculates_avg_properly () -> Result<(), AnalysisError> {
        let mut dist = dist_from(&[1.0, 0.0, -1.0, -1.0, 4.0, 3.0]);

        assert!(dist.avg()? == 1.0);
        Ok(())
    }

    #[test]
    fn test_distribution_calculates_median_properly () -> Result<(), AnalysisError> {
        let mut dist = dist_from(&[2.0, -1.0, -1.0, 4.0, 3.0]);

        assert!(dist.median()? == 2.0);
        Ok(())
    }

    #[test]
    fn test_distribution_calculates_min_properly () -> Result<(), AnalysisError> {
        let mut dist = dist_from(&[2.0, -1.0, -1.0, 4.0, 3.0]);

        assert!(dist.min()? == -1.0);
        Ok(())
    }

    #[test]
    fn test_distribution_calculates_max_properly () -> Result<(), AnalysisError> {
        let mut dist = dist_from(&[2.0, -1.0, -1.0, 4.0, 3.0]);

        assert!(dist.max()? == 4.0);
        Ok(())
    }

    #[test]
    fn test_distribution_calculates_quantile_q_properly () -> Result<(), AnalysisError> {
        let mut dist = dist_from(&[2.0, -1.0, -1.0, 4.0, 3.0]);

        assert!(dist.quantile(80)? == 3.0);
        Ok(())
    }

    #[test]
    fn test_distribution_calculates_fraction_below_x_properly () -> Result<(), AnalysisError> {
        let mut dist = dist_from(&[2.0, -1.0, -1.0, 4.0, 3.0]);

        assert!(dist.fraction_below(2.0)? == 40);
        Ok(())
    }

    #[test]
    fn test_distribution_calculates_fraction_below_min_returns_0 () -> Result<(), AnalysisError> {
        let mut dist = dist_from(&[2.0, -1.0, -1.0, 4.0, 3.0]);
        let min = dist.min()?;
        
        assert!(dist.fraction_below(min)? == 0);
        Ok(())
    }
}

#[cfg(test)]
mod error_tests {
    use super::*;

    #[test]
    fn test_avg_fails_on_empty_distribution() {
        let mut dist = Distribution::new();

        assert_eq!(dist.avg(), Err(AnalysisError::EmptyDistribution));
    }


    #[test]
    fn test_median_fails_on_empty_distribution() {
        let mut dist = Distribution::new();

        assert_eq!(dist.median(), Err(AnalysisError::EmptyDistribution));
    }


    #[test]
    fn test_min_fails_on_empty_distribution() {
        let mut dist = Distribution::new();

        assert_eq!(dist.min(), Err(AnalysisError::EmptyDistribution));
    }


    #[test]
    fn test_max_fails_on_empty_distribution() {
        let mut dist = Distribution::new();

        assert_eq!(dist.max(), Err(AnalysisError::EmptyDistribution));
    }


    #[test]
    fn test_quantile_q_fails_on_empty_distribution() {
        let mut dist = Distribution::new();

        assert_eq!(dist.quantile(0), Err(AnalysisError::EmptyDistribution));
    }

    #[test]
    fn test_invalid_quantile_q_fails() {
        let mut dist = Distribution::new();
        dist.push(0.0);

        assert_eq!(dist.quantile(101), Err(AnalysisError::InvalidQuantile { q: 101 }));
    }


    #[test]
    fn test_fraction_belox_x_fails_on_empty_distribution() {
        let mut dist = Distribution::new();

        assert_eq!(dist.fraction_below(0.0), Err(AnalysisError::EmptyDistribution));
    }
}