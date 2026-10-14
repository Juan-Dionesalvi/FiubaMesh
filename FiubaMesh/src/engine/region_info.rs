
use crate::analysis::distribution::Distribution;

#[derive(Debug, Clone)]
pub struct RegionInfo {
    pub name: String,
    pub edge_length: Distribution,
    pub n_layers: i64,
}
