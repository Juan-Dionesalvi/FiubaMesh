use std::{collections::BTreeMap};

use crate::analysis::analysis_errors::AnalysisError::{self, DifferentSizeParametersError, InvalidBinError};

pub struct Histogram {
    metrics: BTreeMap<usize, f64>,
    bin: usize,
    n_nonfinite: usize,
}

impl Histogram {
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

        Ok(Histogram {metrics, bin, n_nonfinite})
    }

    pub fn get_bin(&self) -> usize {
        self.bin
    }

    pub fn get_n_nonfinite(&self) -> usize {
        self.n_nonfinite
    }

    pub fn get_frequency(&self, key: usize) -> f64 {
        let frequency = self.metrics.get(&(key - key % self.bin));
        if let Some(v) = frequency {
            *v
        } else {
            0.0
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, f64)> + '_ {
        self.metrics.iter().map(|(&k, &v)| (k, v))
    }
}