
#[derive(Debug, Clone)]
pub struct Domain {
    pub vertices: [[f64; 3]; 8],
    pub n_cells: [i64; 3],
}

#[derive(Debug, Clone)]
pub struct SurfaceFeaturesParams {
    pub included_angle: i64,
}

#[derive(Debug, Clone)]
pub struct CastellatedParams {
    pub inside_point: [f64; 3],
    pub max_local_cells: i64,
    pub max_global_cells: i64,
    pub resolve_feature_angle: i64,   
}

#[derive(Debug, Clone)]
pub struct LayerParams {
    pub expansion_ratio: f64,
    //pub first_layer_thickness: f64,
    pub final_layer_thickness: f64,
    pub min_thickness: f64,
    pub feature_angle: f64,
    //pub max_thickness_to_medial_ratio: f64,
}

#[derive(Debug, Clone)]
pub struct RegionParams {
    pub name: String,
    pub min_level: i64,
    pub max_level: i64,
    pub n_layers: i64,
}

#[derive(Debug, Clone)]
pub struct RegionInfo {
    pub name: String,
    pub edge_length: f64,
    pub n_layers: i64,
}

#[derive(Debug, Clone)]
pub struct MesherParams {
    pub domain: Domain,
    pub surface_features: SurfaceFeaturesParams,
    pub castellated: CastellatedParams,
    pub layers: LayerParams,
    pub regions: Vec<RegionParams>,
}