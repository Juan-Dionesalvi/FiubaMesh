


#[derive(Debug, Clone)]
pub struct GeometryReport {
    pub min_x: f64,
    pub max_x: f64,
    pub min_z: f64,
    pub max_z: f64,
    pub min_y: f64,
    pub max_y: f64,
    pub histogram:  Vec<f64>,
    pub bin_width: f64,
}