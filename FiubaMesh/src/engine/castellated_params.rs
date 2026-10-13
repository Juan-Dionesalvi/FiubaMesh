

#[derive(Debug, Clone)]
pub struct CastellatedParams {
    pub inside_point: [f64; 3],
    pub max_local_cells: i64,
    pub max_global_cells: i64,
    pub resolve_feature_angle: i64,   
}
