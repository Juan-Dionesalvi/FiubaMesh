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
}
// Distribution: n(), min(), max(), quantile(q), fraction_below(x)
