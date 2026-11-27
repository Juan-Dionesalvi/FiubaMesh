use super::analysis_errors::AnalysisError;

#[derive(Debug, PartialEq)]
pub struct Distribution {
    metrics: Vec<f64>,
    len: usize,
    n_nonfinite: usize,
    avg: f64,
}

impl Distribution {
    // Creates a distribution out of the given data
    // Fails if all data is corrupted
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
        let len = data.len();
        let avg= data.iter().sum::<f64>() / (data.len() as f64);

        let metrics = Distribution::get_metrics(data);
        
        Ok(Distribution { metrics, len, n_nonfinite, avg }) 
    }

    // data must be sorted in ascending order and must not contain `NaN`
    // Returns the values of data at each percentile (0th, 1st, ..., 100th)
    // If data has 101 elements or fewer, it is returned unchanged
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

    // Returns the amount of numeric elements used to build the distribution
    pub fn len(&self) -> usize {
        self.len
    }

    // Returns the number of non-finite frequencies (`NaN` or ±infinity) that were discarded
    pub fn n_nonfinite(&self) -> usize {
        self.n_nonfinite
    }

    // Returns the average value of the distribution
    pub fn avg(&self) -> f64 {
        self.avg
    }

    // Returns the median value of the distribution
    pub fn median(&self) -> f64 {
        self.metrics[self.metrics.len() / 2]
    }

    // Returns the minimal value of the distribution
    pub fn min(&self) -> f64 {
        self.metrics[0]
    }

    // Returns the maximal value of the distribution
    pub fn max(&self) -> f64 {
        self.metrics[self.metrics.len() - 1]
    }

    // q is a number ranging from 0 to 100 representing a percentage
    // Returns the quantile at that percentile
    // Fails if q is not in the range 0 to 100
    pub fn quantile(&self, q: usize) -> Result<f64, AnalysisError> {
        if q > 100 {
            return Err(AnalysisError::InvalidQuantileError { q });
        }
        
        Ok(self.metrics[q * (self.metrics.len() - 1) / 100])
    }

    // Returns the percentage of values below x with a 1% precision margin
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
            return izq * 100 / self.metrics.len()
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_distribution_saves_elements_properly() {
        match Distribution::new(vec![1.0, 0.0, -1.0, -1.0, -4.0, 3.0]) {
            Ok(dist) => {
                assert!(dist.len() == 6);
                assert!(dist.n_nonfinite() == 0);
            },
            Err(_) => panic!("Error while instancing the distribution")
        };
    }

    #[test]
    fn test_distribution_calculates_avg_properly () {
        match Distribution::new(vec![1.0, 0.0, -1.0, -1.0, 4.0, 3.0]) {
            Ok(dist) => assert!(dist.avg() == 1.0),
            Err(_) => panic!("Error while instancing the distribution") 
        };
    }

    #[test]
    fn test_distribution_calculates_median_properly () {
        match Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]) {
            Ok(dist) => assert!(dist.median() == 2.0),
            Err(_) => panic!("Error while instancing the distribution") 
        };
    }

    #[test]
    fn test_distribution_calculates_min_properly () {
        match Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]) {
            Ok(dist) => assert!(dist.min() == -1.0),
            Err(_) => panic!("Error while instancing the distribution")
        }
    }

    #[test]
    fn test_distribution_calculates_max_properly () {
        match Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]) {
            Ok(dist) => assert!(dist.max() == 4.0),
            Err(_) => panic!("Error while instancing the distribution")
        };
    }

    #[test]
    fn test_distribution_calculates_quantile_q_properly () {
        match Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]) {
            Ok(dist) => assert!(dist.quantile(80) == Ok(3.0)),
            Err(_) => panic!("Error while instancing the distribution")
        };
    }

    #[test]
    fn test_distribution_calculates_fraction_below_x_properly () {
       match Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]) {
            Ok(dist) => assert!(dist.fraction_below(2.0) == 40), 
            Err(_) => panic!("Error while instancing the distribution")
        };
    }

    #[test]
    fn test_distribution_calculates_fraction_below_min_returns_0 () {
        match Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]) {
            Ok(dist) => {
                let min = dist.min();
                assert!(dist.fraction_below(min) == 0);
            },
            Err(_) => panic!("Error while instancing the distribution")
        };
    }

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
        match Distribution::new(vec![0.0]) {
            Ok(dist) => assert_eq!(dist.quantile(101), Err(AnalysisError::InvalidQuantileError { q: 101 })),
            Err(_) => panic!("Error while instancing the distribution")
        };
    }

    #[test]
    fn test_stats_when_distribution_is_made_out_of_a_massive_data_vector() {
        let mut v: Vec<f64> = Vec::new();
        for i in 0..10000 {
            v.push(i as f64);
        }
        
        match Distribution::new(v) {
            Ok(dist) => {
                assert!(dist.len() == 10000);
                assert!(dist.n_nonfinite() == 0);
                assert!(dist.avg() == 4999.5);
                assert!(dist.median() == 4999.0);
                assert!(dist.min() == 0.0);
                assert!(dist.max() == 9999.0);
                assert!(dist.quantile(10) == Ok(999.0));
                assert!(dist.quantile(25) == Ok(2499.0));
                assert!(dist.quantile(70) == Ok(6999.0));
                assert!(dist.fraction_below(7900.0) == 79);
            },
            Err(_) => panic!("Error while instancing the distribution")
        };
    }
}