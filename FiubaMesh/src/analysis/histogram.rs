use std::{collections::BTreeMap};

use crate::analysis::analysis_errors::AnalysisError::{self, DifferentSizeParametersError, InvalidBinError};

#[derive(Debug, PartialEq)]
pub struct Histogram {
    metrics: BTreeMap<usize, f64>,
    bin: usize,
    n_nonfinite: usize,
}

impl Histogram {
    // Creates a histogram out of the given keys and frequencies grouping by the bin size
    // Fails if:
    // - keys and frequencies are empty
    // - keys and frequencies have different lengths
    // - bin size is 0
    // - all data is Nan
    pub fn new(keys: &[usize], frequencies: &[f64], bin: usize) -> Result<Histogram, AnalysisError> {
        if keys.len() != frequencies.len() {
            return Err(DifferentSizeParametersError);
        } else if bin == 0 {
            return Err(InvalidBinError);
        }

        let mut metrics: BTreeMap<usize, f64> = BTreeMap::new();
        let mut n_nonfinite = 0;
        for (&k, &f) in keys.iter().zip(frequencies) {
            if f.is_finite() {
                *metrics.entry(k - k % bin).or_insert(0.0) += f;
            } else {
                n_nonfinite += 1;
            }
        }

        if metrics.len() == 0 {
            return Err(AnalysisError::NoFiniteDataError.into());
        }

        Ok(Histogram {metrics, bin, n_nonfinite})
    }

    // Returns the histogram's bin size
    pub fn get_bin(&self) -> usize {
        self.bin
    }

    // Returns the number of non-finite frequencies (`NaN` or ±infinity) that were discarded
    pub fn get_nonfinite_count(&self) -> usize {
        self.n_nonfinite
    }

    // Returns the accumulated frequency of the bin that contains `key`,
    // or 0.0 if no data fell into that bin.
    pub fn get_frequency(&self, key: usize) -> f64 {
        let frequency = self.metrics.get(&(key - key % self.bin));
        if let Some(v) = frequency {
            *v
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_valid_parameters_result_in_an_initialized_histogram() {
        let res = Histogram::new(&[0, 10, 20], &[1.0, 2.0, 3.0], 10);
        assert!(res.is_ok());
    }

    #[test]
    fn test_bin_getter_returns_bin_width_properly() {
        let bin = 10;
        let res = Histogram::new(&[0, 10, 20], &[1.0, 2.0, 3.0], bin);
        match res {
            Ok(hist) => assert_eq!(hist.get_bin(), bin),
            Err(_) => panic!("Error while instancing the histrogram")
        }
    }

    #[test]
    fn test_non_finite_count_getter_returns_the_amount_of_non_finite_elements_introduced() {
        let res = Histogram::new(&[0, 10, 20], &[f64::NAN, f64::NAN, 3.0], 5);
        match res {
            Ok(hist) => assert_eq!(hist.get_nonfinite_count(), 2),
            Err(_) => panic!("Error while instancing the histrogram")
        } 
    }


    #[test]
    fn test_repeated_keys_get_stacked(){
        match Histogram::new(&[1, 1, 1], &[0.5, 0.25, 0.25], 1) {
            Ok(hist) => assert_eq!(hist.get_frequency(1), 1.0),
            Err(_) => panic!("Error while instancing the histrogram")
        };
    }

    #[test]
    fn test_frequencies_get_stacked_under_the_same_bin(){
        match Histogram::new(&[0, 5, 9, 10, 19], &[1.0, 2.0, 3.0, 4.0, 5.0], 10) {
            Ok(hist) => {
                assert_eq!(hist.get_frequency(0), 6.0);
                assert_eq!(hist.get_frequency(10), 9.0);
            },
            Err(_) => panic!("Error while instancing the histrogram")
        }
    }

    #[test]
    fn test_different_size_parameters_returns_error() {
        let res = Histogram::new(&[1, 2, 3], &[1.0, 2.0], 1);
        assert_eq!(res, Err(AnalysisError::DifferentSizeParametersError));
    }
 
    #[test]
    fn test_bin_width_equal_to_zero_returns_error() {
        let res = Histogram::new(&[1, 2], &[1.0, 2.0], 0);
        assert_eq!(res, Err(AnalysisError::InvalidBinError));
    }

    #[test]
    fn test_no_valid_parameters_results_in_an_error() {
        let res = Histogram::new(&[], &[], 5);
        assert_eq!(res, Err(AnalysisError::NoFiniteDataError));
    }
}