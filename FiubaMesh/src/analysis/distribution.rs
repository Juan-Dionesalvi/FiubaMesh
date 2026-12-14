use super::analysis_errors::AnalysisError;

#[derive(Debug, PartialEq)]
pub struct Distribution {
    metrics: Vec<f64>,
}

impl Distribution {
    // Creates a distribution out of the given data
    // Fails if all data is corrupted
    pub fn new(raw_data: Vec<f64>) -> Result<Distribution, AnalysisError> {
        let mut data: Vec<f64> = Vec::new();
        for x in raw_data {
            if x.is_finite() {
                data.push(x);
            }
        }

        if data.is_empty() {
            return Err(AnalysisError::NoFiniteData);
        }

        data.sort_by(|a, b| a.total_cmp(b));

        let metrics = Distribution::get_metrics(data);

        Ok(Distribution { metrics })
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

    // q is a number ranging from 0 to 100 representing a percentage
    // Returns the quantile at that percentile
    // Fails if q is not in the range 0 to 100
    pub fn quantile(&self, q: usize) -> Result<f64, AnalysisError> {
        if q > 100 {
            return Err(AnalysisError::InvalidQuantile { q });
        }

        Ok(self.metrics[q * (self.metrics.len() - 1) / 100])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_distribution_calculates_quantile_q_properly() {
        match Distribution::new(vec![2.0, -1.0, -1.0, 4.0, 3.0]) {
            Ok(dist) => assert!(dist.quantile(80) == Ok(3.0)),
            Err(_) => panic!("Error while instancing the distribution"),
        };
    }

    #[test]
    fn test_cannot_create_a_distribution_out_of_a_vec_without_data() {
        assert_eq!(
            Distribution::new(Vec::new()),
            Err(AnalysisError::NoFiniteData)
        );
    }

    #[test]
    fn test_cannot_create_a_distribution_out_of_a_vec_with_no_finite_data() {
        assert_eq!(
            Distribution::new(vec![f64::NAN]),
            Err(AnalysisError::NoFiniteData)
        );
    }

    #[test]
    fn test_invalid_quantile_q_fails() {
        match Distribution::new(vec![0.0]) {
            Ok(dist) => assert_eq!(
                dist.quantile(101),
                Err(AnalysisError::InvalidQuantile { q: 101 })
            ),
            Err(_) => panic!("Error while instancing the distribution"),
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
                assert!(dist.quantile(10) == Ok(999.0));
                assert!(dist.quantile(25) == Ok(2499.0));
                assert!(dist.quantile(70) == Ok(6999.0));
            }
            Err(_) => panic!("Error while instancing the distribution"),
        };
    }
}
