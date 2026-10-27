
use crate::engine::domain::Domain;
use crate::engine::castellated_params::CastellatedParams;
use crate::engine::layer_params::LayerParams;
use crate::engine::region_params::RegionParams;
use crate::engine::user_inputs::UserInputs;
use crate::engine::engine_errors::EngineError;
use crate::analysis::geometry_report::GeometryReport;
use super::otsu_threshold::get_otsu_threshold;

#[derive(Debug, Clone)]
pub struct MesherParams {
    pub domain: Domain,
    pub included_angle: usize,
    pub castellated: CastellatedParams,
    pub layers: LayerParams,
    pub regions: Vec<RegionParams>,
}

impl MesherParams {
    // Determines the free space between the STL and each face of the domain
    // as a multiple of the longest dimension of the STL.
    const DOMAIN_MARGIN_FACTOR: f64 = 1.0;
            
    // Determines the amount of cells along the longest domain of the STL
    const BASE_N_CELLS: f64 = 50.0;
    
    // The total thickness of the layers should not be larger than 5% of the geometry size.
    const MAX_TOTAL_THICKNESS_PERCENTAGE: f64 = 0.05;        

    const MIN_RESOLVE_FEATURE_ANGLE: usize = 20;
    const MAX_RESOLVE_FEATURE_ANGLE: usize = 60;
        
    const MAX_GLOBAL_CELLS: usize = 2_000_000;
    
    pub fn new(user_inputs: &UserInputs, geometry_report: &GeometryReport) -> Result<MesherParams, EngineError> {
        let (initial_layer_thickness, final_layer_thickness, n_layers, expansion_ratio) = user_inputs.get_values();
        
        let total_thickness = Self::get_total_thickness(expansion_ratio, n_layers as f64, initial_layer_thickness);
    
        let (bbox_min, bbox_max, max_length) = Self::get_bbox_values(geometry_report, total_thickness)?;
          
        let margin = Self::DOMAIN_MARGIN_FACTOR * max_length;
        
        let (base_cell_size, domain_min, domain_max, n_cells) = Self::build_domain(bbox_min, bbox_max, max_length, margin);
        
        Self::check_base_cells(n_cells)?;
        
        let threshold = get_otsu_threshold(geometry_report).clamp(Self::MIN_RESOLVE_FEATURE_ANGLE, Self::MAX_RESOLVE_FEATURE_ANGLE);
        
        let castellated_params = CastellatedParams::new(domain_min, base_cell_size, bbox_min, Self::MAX_GLOBAL_CELLS, threshold)?;
        
        let region_params = RegionParams::create_regions_from_geometry_report(final_layer_thickness, base_cell_size, n_layers as usize, geometry_report)?;

        Ok(MesherParams {
            domain: Domain {
                vertices: Self::get_vertices_in_block_mesh_order(domain_min, domain_max),
                n_cells: n_cells,
            },
            
            included_angle: (180 - threshold) as usize,
            
            castellated: castellated_params,
            
            layers: LayerParams::new(expansion_ratio, final_layer_thickness, initial_layer_thickness)?,
            
            regions: region_params,
        })
    }
    
    fn check_base_cells(n_cells: [usize; 3]) -> Result<usize, EngineError> {
        for amount_of_cells in n_cells {
            if amount_of_cells < 1 {
                return Err(EngineError::ZeroCellsRequired.into());
            }
        }
        
        let base_cells: usize = n_cells.iter().product();
        if base_cells >= Self::MAX_GLOBAL_CELLS {
            return Err(EngineError::ExcesiveAmountOfCells.into());
        }
        Ok(base_cells)
    }
    
    fn build_domain(bbox_min: [f64; 3], bbox_max: [f64; 3], max_length: f64, margin: f64) -> (f64, [f64; 3], [f64; 3], [usize; 3]) {
        let mut domain_min = [0.0; 3];
        let mut domain_max = [0.0; 3];
        let mut n_cells = [0 as usize; 3];
        
        let base_cell_size = (max_length + 2.0 * margin) / Self::BASE_N_CELLS;
        
        for i in 0..3 {
            let center = 0.5 * (bbox_min[i] + bbox_max[i]);
            let wanted_length = (bbox_max[i] - bbox_min[i]) + 2.0 * margin;
            
            // The substraction prevents an extra cell if the division is exact
            // and the floating point gives a result like 60.00000000000001
            n_cells[i] = (wanted_length / base_cell_size - 1e-9).ceil() as usize;
            
            let length = n_cells[i] as f64 * base_cell_size;
            domain_min[i] = center - length / 2.0;
            domain_max[i] = center + length / 2.0;
        }
        
        (base_cell_size, domain_min, domain_max, n_cells)
    }

    fn get_vertices_in_block_mesh_order(min: [f64;3], max: [f64; 3]) -> [[f64; 3]; 8] {
        [
            [min[0], min[1], min[2]],
            [max[0], min[1], min[2]],
            [max[0], max[1], min[2]],
            [min[0], max[1], min[2]],
            [min[0], min[1], max[2]],
            [max[0], min[1], max[2]],
            [max[0], max[1], max[2]],
            [min[0], max[1], max[2]],
        ]
    }

    fn get_total_thickness(expansion_ratio: f64, n_layers: f64, initial_layer_thickness: f64) -> f64 {
        if (expansion_ratio - 1.0).abs() < 1e-9 {
            return n_layers * initial_layer_thickness;
        }
            
        initial_layer_thickness * (expansion_ratio.powf(n_layers) - 1.0) / (expansion_ratio - 1.0)
    }

    fn get_bbox_values(geometry_report: &GeometryReport, total_thickness: f64) -> Result<([f64; 3], [f64; 3], f64), EngineError> {        
        let bbox_min = [geometry_report.bbox.x_min, geometry_report.bbox.y_min, geometry_report.bbox.z_min];
        let bbox_max = [geometry_report.bbox.x_max, geometry_report.bbox.y_max, geometry_report.bbox.z_max];
        
        let bbox_length = [bbox_max[0] - bbox_min[0],
                            bbox_max[1] - bbox_min[1],
                            bbox_max[2] - bbox_min[2]];
        
        let max_length = bbox_length[0].max(bbox_length[1]).max(bbox_length[2]);
        
        if bbox_length.iter().any(|&length| length <= 0.0) {
            return Err(EngineError::EmptyBoundingBox.into());
        } else if total_thickness > Self::MAX_TOTAL_THICKNESS_PERCENTAGE * max_length {
            let max_total_thickness_percentage = Self::MAX_TOTAL_THICKNESS_PERCENTAGE;
            return Err(EngineError::InvalidTotalThickness{ max_total_thickness_percentage });
        }
        
        Ok((bbox_min, bbox_max, max_length))
    }
}


mod tests {
    use super::*;
    use crate::engine::user_inputs::UserInputs;
    use crate::mesh::{Point, Region, SurfaceMesh, Topology, MeshError};
    
    const VALID_INITIAL_THICKNESS: f64 = 0.001;
    const VALID_N_LAYERS: usize = 3;
    const VALID_EXPANSION_RATIO: f64 = 1.2;
        
    fn create_geometry_report(min: [f64; 3], max: [f64; 3]) -> Result<GeometryReport, MeshError> {
        let mut mesh = SurfaceMesh::new();
        
        let point_a = mesh.add_vertex(Point::new(min[0], min[1], min[2]));
        let point_b = mesh.add_vertex(Point::new(max[0], min[1], min[2]));
        let point_c = mesh.add_vertex(Point::new(min[0], max[1], max[2]));
        let point_d = mesh.add_vertex(Point::new(max[0], max[1], max[2]));
        
        mesh.add_triangle([point_a, point_b, point_c])?;
        mesh.add_triangle([point_b, point_a, point_d])?;
        
        mesh.add_region(Region::new(&"region".to_string(), 0, 2));
        
        let topology = Topology::new(&mesh);
        match GeometryReport::new(&mesh, topology) {
            Ok(report) => Ok(report),
            Err(error) => panic!("Could not create the geometry report: {error}")
        }  
    }
    
    fn create_geometry_report_with_empty_bounding_box() -> Result<GeometryReport, MeshError> {
        let mut mesh = SurfaceMesh::new();
        
        let point_a = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let point_b = mesh.add_vertex(Point::new(0.0, 0.0, 1.0));
        let point_c = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        let point_d = mesh.add_vertex(Point::new(0.0, 1.0, 1.0));
        
        mesh.add_triangle([point_a, point_b, point_c])?;
        mesh.add_triangle([point_b, point_a, point_d])?;
        
        mesh.add_region(Region::new(&"region".to_string(), 0, 2));
        
        let topology = Topology::new(&mesh);
        match GeometryReport::new(&mesh, topology) {
            Ok(report) => Ok(report),
            Err(error) => panic!("Could not create the geometry report: {error}")
        }
    }
    
    #[test]
    fn mesher_params_get_succesfully_created() {
        let user_inputs = match UserInputs::new(None, Some(VALID_INITIAL_THICKNESS), VALID_N_LAYERS, VALID_EXPANSION_RATIO) {
            Ok(inputs) => inputs,
            Err(error) => panic!("Could not create the user inputs needed for the test: {error}")
        };
        
        let geometry_report = match create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report needed for the test: {error}"),
        };
        
        let mesher_params = match MesherParams::new(&user_inputs, &geometry_report) {
            Ok(params) => params,
            Err(error) => panic!("An error occurred when creating the struct mesher_params: {error}"),
        };
        
        assert_eq!(mesher_params.domain.vertices.len(), 8);
        
        assert!(mesher_params.included_angle >= (180 - MesherParams::MAX_RESOLVE_FEATURE_ANGLE));
        assert!(mesher_params.included_angle <= (180 - MesherParams::MIN_RESOLVE_FEATURE_ANGLE));

        assert!(mesher_params.domain.n_cells[0] > 0);
        assert!(mesher_params.domain.n_cells[1] > 0);
        assert!(mesher_params.domain.n_cells[2] > 0);
    }
    
    #[test]
    fn can_not_create_with_an_empty_bounding_box() {
        let user_inputs = match UserInputs::new(None, Some(VALID_INITIAL_THICKNESS), VALID_N_LAYERS, VALID_EXPANSION_RATIO) {
            Ok(inputs) => inputs,
            Err(error) => panic!("Could not create the user inputs needed for the test: {error}"),
        };

        let geometry_report = match create_geometry_report_with_empty_bounding_box() {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report needed for the test: {error}"),
        };

        let result = MesherParams::new(&user_inputs, &geometry_report);
        assert!(matches!(result, Err(EngineError::EmptyBoundingBox)));
    }
    
    #[test]
    fn can_not_create_with_invalid_total_thickness() {
        let user_inputs = match UserInputs::new(None, Some(0.2), 10, 1.5) {
            Ok(inputs) => inputs,
            Err(error) => panic!("Could not create the user inputs needed for the test: {error}"),
        };

        let geometry_report = match create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]) {
            Ok(report) => report,
            Err(error) => panic!("Could not create the geometry report needed for the test: {error}"),
        };

        let result = MesherParams::new(&user_inputs, &geometry_report);
        assert!(matches!(result, Err(EngineError::InvalidTotalThickness { .. })));
    }      
}