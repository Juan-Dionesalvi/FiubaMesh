use crate::engine::region_info::RegionInfo;

#[derive(Debug, Clone)]
pub struct RegionParams {
    pub name: String,
    pub min_level: i64,
    pub max_level: i64,
    pub n_layers: i64,
}


impl RegionParams {
    pub fn new(final_layer_thickness: f64, base_cell_size: f64, regions: Vec<RegionInfo>) -> Vec<RegionParams> {
        // Determines the relation between the size of the surface cells and the final layer.
        // A value of k closer to 1 means a smoother transition but more cells.
        const K_SURFACE: f64 = 2.0;
        
        // A level higher than this would produce a mesh that is too big.
        const MAX_ALLOWED_LEVEL: i64 = 8;
        
        // Refining past this fraction of the length of an edge adds no geometric detail.
        const EDGE_FLOOR_FACTOR: f64 = 0.75;
        
        let mut region_params = Vec::new();
        
        let wanted_cell_size = K_SURFACE * final_layer_thickness;
        
        for region in regions {
            let edge_floor = EDGE_FLOOR_FACTOR * region.edge_length;
            if edge_floor > wanted_cell_size {
                println!("no estoy seguro de lo que pasa aca y si se deberia evitar  o no");
            }
            let target_cell_size = wanted_cell_size.max(edge_floor);
            
            let mut max_level = (base_cell_size / target_cell_size).log2().ceil().max(0.0) as i64;
            if max_level > MAX_ALLOWED_LEVEL {
                println!("The layers are too thin for the geometry at region '{}', the required level would be {}.", region.name, max_level);
                println!("Applying maximum allowed level at region ({}).", MAX_ALLOWED_LEVEL);
                max_level = MAX_ALLOWED_LEVEL;
            }
            
            region_params.push(RegionParams {
                name: region.name,
                min_level: (max_level - 1).max(0),
                max_level: max_level,
                n_layers: region.n_layers,
            });
        }   
            
        return region_params;
    }
}