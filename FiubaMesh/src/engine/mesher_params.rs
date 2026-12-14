use crate::UserInputs;
use crate::analysis::geometry_report::GeometryReport;
use crate::engine::castellated_params::CastellatedParams;
use crate::engine::castellated_params::MeshGeometry;
use crate::engine::castellated_params::RefinementSettings;
use crate::engine::domain::Domain;
use crate::engine::domain_params::DomainParams;
use crate::engine::domain_params::LayerSettings;
use crate::engine::engine_errors::EngineError;
use crate::engine::layer_params::LayerParams;
use crate::engine::otsu_threshold::get_otsu_threshold;
use crate::engine::program_inputs::ProgramInputs;
use crate::engine::region_params::RegionParams;
use crate::engine::validators::ValidateFloat;

#[derive(Debug, Clone)]
pub struct MesherParams {
    pub domain: Domain,
    pub included_angle: usize,
    pub castellated: CastellatedParams,
    pub layers: LayerParams,
    pub regions: Vec<RegionParams>,
}

impl MesherParams {
    const MIN_RESOLVE_FEATURE_ANGLE: usize = 20;
    const MAX_RESOLVE_FEATURE_ANGLE: usize = 60;

    // Receives the inputs from the user and the program, combines them with the geometry report and creates all the structs needed to execute snappyHexMesh
    pub fn new(
        user_inputs: &UserInputs,
        geometry_report: &GeometryReport,
        program_inputs: &ProgramInputs,
    ) -> Result<MesherParams, EngineError> {
        let initial_layer_thickness = user_inputs.get_initial_layer_thickness();
        let final_layer_thickness = user_inputs.get_final_layer_thickness();
        let n_layers = user_inputs.get_n_layers();
        let expansion_ratio = user_inputs.get_expansion_ratio();

        let total_thickness =
            Self::get_total_thickness(expansion_ratio, n_layers, initial_layer_thickness);

        let (bbox_min, bbox_max) = Self::get_bbox_values(geometry_report, total_thickness)?;

        let layer_settings = LayerSettings {
            final_layer_thickness,
            total_thickness,
            n_layers,
        };

        let domain_params = DomainParams::new(
            layer_settings,
            program_inputs.get_max_global_cells(),
            bbox_max,
            bbox_min,
            geometry_report,
            program_inputs,
        )?;

        let threshold = get_otsu_threshold(geometry_report).clamp(
            Self::MIN_RESOLVE_FEATURE_ANGLE,
            Self::MAX_RESOLVE_FEATURE_ANGLE,
        );

        let regions = RegionParams::create_regions_from_geometry_report(
            final_layer_thickness,
            total_thickness,
            domain_params.get_base_cell_size(),
            domain_params.get_max_refinement_level(),
            n_layers,
            program_inputs.is_a_high_quality_mesh(),
            geometry_report,
        )?;

        let mesh_geometry = MeshGeometry {
            domain_min: domain_params.get_domain_min(),
            bbox_min,
            base_cell_size: domain_params.get_base_cell_size(),
        };

        let refinement_settings = RefinementSettings {
            resolve_feature_angle: threshold,
            features_level: domain_params.get_max_refinement_level(),
            min_level: Self::get_min_refinement_level(&regions),
            n_cells_between_levels: domain_params.get_n_cells_between_levels(),
        };

        Ok(MesherParams {
            domain: Domain {
                vertices: Self::get_vertices_in_block_mesh_order(
                    domain_params.get_domain_min(),
                    domain_params.get_domain_max(),
                ),
                n_cells: domain_params.get_n_cells(),
            },

            included_angle: threshold,

            castellated: CastellatedParams::new(
                &mesh_geometry,
                &refinement_settings,
                program_inputs,
            )?,

            layers: LayerParams::new(
                expansion_ratio,
                final_layer_thickness,
                initial_layer_thickness,
                180 - threshold,
            )?,

            regions,
        })
    }

    // Calculates the optimal amount of layers and expansion ratio based on an initial layer thickness and a percentage of the tbl to cover
    fn get_layer_configuration(
        initial_layer_thickness: f64,
        turbulent_boundary_layer_to_cover: f64,
    ) -> (usize, f64) {
        const MAX_EXPANSION_RATIO: f64 = 1.3;
        const EXPANSION_RATIO_STEP: f64 = 0.05;
        const MAX_FINAL_LAYER_THICKNESS_PROPORTION: f64 = 4.5;

        let mut expansion_ratio: f64 = 1.15;
        let mut default_layers: usize = 12;

        while expansion_ratio <= MAX_EXPANSION_RATIO {
            let (n_layers, total_thickness, final_layer_thickness) =
                Self::get_min_layers_for_expansion_ratio(
                    initial_layer_thickness,
                    expansion_ratio,
                    turbulent_boundary_layer_to_cover,
                );

            default_layers = n_layers;

            if total_thickness / final_layer_thickness < MAX_FINAL_LAYER_THICKNESS_PROPORTION {
                return (n_layers, expansion_ratio);
            }

            expansion_ratio += EXPANSION_RATIO_STEP;
        }

        (default_layers, MAX_EXPANSION_RATIO)
    }

    // Returns the minimum amount of layers needed to cover the given tbl with the resulting total thickness and final layer thickness
    fn get_min_layers_for_expansion_ratio(
        initial_layer_thickness: f64,
        expansion_ratio: f64,
        turbulent_boundary_layer_to_cover: f64,
    ) -> (usize, f64, f64) {
        const MAX_LAYERS: usize = 30;
        let mut n_layers: usize = 1;

        loop {
            let final_layer_thickness =
                initial_layer_thickness * expansion_ratio.powf((n_layers as f64) - 1.0);
            let total_thickness =
                Self::get_total_thickness(expansion_ratio, n_layers, initial_layer_thickness);

            if total_thickness + (final_layer_thickness * expansion_ratio)
                >= turbulent_boundary_layer_to_cover
            {
                return (n_layers, total_thickness, final_layer_thickness);
            }

            if n_layers == MAX_LAYERS {
                return (n_layers, total_thickness, final_layer_thickness);
            }

            n_layers += 1;
        }
    }

    // Creates a UserInputs struct from a given reynolds number, initial layer thickness and boundary layer length
    // It uses such struct to then create the MesherParams one
    // The minimum percentage of the turbulent boundary layer covered by the layers can also be specified
    // The reynolds number, initial layer thickness, boundary layer length and tbl coverage (if provided) must all be positive finite values
    pub fn with_semi_automatic_inputs(
        reynolds_number: f64,
        initial_layer_thickness: f64,
        boundary_layer_length: f64,
        tbl_coverage: Option<f64>,
        geometry_report: &GeometryReport,
        program_inputs: &ProgramInputs,
    ) -> Result<MesherParams, EngineError> {
        const DEFAULT_TBL_COVERAGE: f64 = 0.45;

        let tbl_coverage = match tbl_coverage {
            Some(coverage) => coverage,
            None => DEFAULT_TBL_COVERAGE,
        };

        Self::check_automatic_inputs(
            reynolds_number,
            initial_layer_thickness,
            boundary_layer_length,
            tbl_coverage,
        )?;

        let turbulent_boundary_layer_to_cover =
            Self::get_tbl_to_cover(reynolds_number, boundary_layer_length, tbl_coverage);

        let (n_layers, expansion_ratio) = Self::get_layer_configuration(
            initial_layer_thickness,
            turbulent_boundary_layer_to_cover,
        );

        let user_inputs = UserInputs::new(
            Some(initial_layer_thickness),
            None,
            n_layers,
            expansion_ratio,
        )?;

        MesherParams::new(&user_inputs, geometry_report, program_inputs)
    }

    // Ensures the inputs provided by the user are valid
    fn check_automatic_inputs(
        reynolds_number: f64,
        initial_layer_thickness: f64,
        boundary_layer_length: f64,
        tbl_coverage: f64,
    ) -> Result<usize, EngineError> {
        reynolds_number.ensure_positive_finite("El número de Reynolds")?;
        initial_layer_thickness.ensure_positive_finite("La altura de la primera capa")?;
        boundary_layer_length.ensure_positive_finite("La longitud característica")?;
        tbl_coverage.ensure_positive_finite("La cobertura de la capa turbulenta")?;

        Ok(0)
    }

    // Calculates the height that should be covered by the layers based on the turbulent boundary layer
    fn get_tbl_to_cover(
        reynolds_number: f64,
        boundary_layer_length: f64,
        tbl_coverage: f64,
    ) -> f64 {
        const CORRELATION_COEFICIENT: f64 = 0.382;

        let turbulent_boundary_layer =
            (CORRELATION_COEFICIENT * boundary_layer_length) / (reynolds_number.powf(0.2));

        turbulent_boundary_layer * tbl_coverage
    }

    // Returns the minimum refinement level out of all regions
    fn get_min_refinement_level(regions: &Vec<RegionParams>) -> usize {
        let mut min_level = DomainParams::MAX_REFINEMENT;

        for region in regions {
            min_level = min_level.min(region.get_min_level());
        }

        min_level
    }

    // Returns the vertices of the domain in the order required by the blockMesh dictionary
    fn get_vertices_in_block_mesh_order(min: [f64; 3], max: [f64; 3]) -> [[f64; 3]; 8] {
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

    // Returns the sum of the thicknesses of all layers
    fn get_total_thickness(
        expansion_ratio: f64,
        n_layers: usize,
        initial_layer_thickness: f64,
    ) -> f64 {
        let mut total_thickness: f64 = 0.0;

        for layers in 0..n_layers {
            total_thickness += initial_layer_thickness * expansion_ratio.powf(layers as f64);
        }

        total_thickness
    }

    // Returns the bounding box minimum and maximum coordinates
    // It produces an error if the resulting bounding box is empty at any axis
    // It produces an error if the total thickness of the layers is bigger than MAX_TOTAL_THICKNESS_PERCENTAGE of the smallest axis of the bounding box
    fn get_bbox_values(
        geometry_report: &GeometryReport,
        total_thickness: f64,
    ) -> Result<([f64; 3], [f64; 3]), EngineError> {
        const MAX_TOTAL_THICKNESS_PERCENTAGE: f64 = 0.1;
        let [min, max] = geometry_report.get_bbox_extrema();

        let bbox_min = [min.x, min.y, min.z];
        let bbox_max = [max.x, max.y, max.z];

        let bbox_length = [
            bbox_max[0] - bbox_min[0],
            bbox_max[1] - bbox_min[1],
            bbox_max[2] - bbox_min[2],
        ];

        let min_length = bbox_length[0].min(bbox_length[1]).min(bbox_length[2]);

        if bbox_length.iter().any(|&length| length <= 0.0) {
            return Err(EngineError::EmptyBoundingBox);
        } else if total_thickness > MAX_TOTAL_THICKNESS_PERCENTAGE * min_length {
            return Err(EngineError::InvalidTotalThickness(
                MAX_TOTAL_THICKNESS_PERCENTAGE,
            ));
        }

        Ok((bbox_min, bbox_max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::user_inputs::UserInputs;
    use crate::surface_parser::{Point, Region, SurfaceMesh, Topology};

    const VALID_INITIAL_THICKNESS: f64 = 0.001;
    const VALID_N_LAYERS: usize = 3;
    const VALID_EXPANSION_RATIO: f64 = 1.2;

    fn create_valid_program_inputs(use_fewer_cells: bool) -> ProgramInputs {
        match ProgramInputs::new(None, 4, use_fewer_cells, None, None, None, None) {
            Ok(result) => result,
            Err(error) => {
                panic!("Could not create the program inputs needed for the test: {error}")
            }
        }
    }

    fn create_geometry_report(min: [f64; 3], max: [f64; 3]) -> GeometryReport {
        let mut mesh = SurfaceMesh::new();

        let point_a = mesh.add_vertex(Point::new(min[0], min[1], min[2]));
        let point_b = mesh.add_vertex(Point::new(max[0], min[1], min[2]));
        let point_c = mesh.add_vertex(Point::new(min[0], max[1], max[2]));
        let point_d = mesh.add_vertex(Point::new(max[0], max[1], max[2]));

        mesh.add_triangle([point_a, point_b, point_c])
            .expect("Could add the triangle needed for the test");

        mesh.add_triangle([point_b, point_a, point_d])
            .expect("Could add the triangle needed for the test");

        mesh.add_region(Region::new(&"region".to_string(), 0, 2));

        let topology = Topology::new(&mesh);

        match GeometryReport::new(&mesh, &topology) {
            Ok(result) => result,
            Err(error) => {
                panic!("Could not create the geometry report needed for the test: {error}")
            }
        }
    }

    fn create_geometry_report_with_empty_bounding_box() -> GeometryReport {
        let mut mesh = SurfaceMesh::new();

        let point_a = mesh.add_vertex(Point::new(0.0, 0.0, 0.0));
        let point_b = mesh.add_vertex(Point::new(0.0, 0.0, 1.0));
        let point_c = mesh.add_vertex(Point::new(0.0, 1.0, 0.0));
        let point_d = mesh.add_vertex(Point::new(0.0, 1.0, 1.0));

        mesh.add_triangle([point_a, point_b, point_c])
            .expect("Could add the triangle needed for the test");

        mesh.add_triangle([point_b, point_a, point_d])
            .expect("Could add the triangle needed for the test");

        mesh.add_region(Region::new(&"region".to_string(), 0, 2));

        let topology = Topology::new(&mesh);

        GeometryReport::new(&mesh, &topology)
            .expect("Could not create the geometry report needed for the test")
    }

    #[test]
    fn mesher_params_get_successfully_created() {
        let user_inputs = UserInputs::new(
            Some(VALID_INITIAL_THICKNESS),
            None,
            VALID_N_LAYERS,
            VALID_EXPANSION_RATIO,
        )
        .expect("Could not create the user inputs needed for the test");

        let geometry_report = create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let program_inputs = create_valid_program_inputs(false);

        let mesher_params = MesherParams::new(&user_inputs, &geometry_report, &program_inputs)
            .expect("Could not create the mesher params needed for the test");

        assert_eq!(mesher_params.domain.vertices.len(), 8);
        assert!(mesher_params.included_angle >= MesherParams::MIN_RESOLVE_FEATURE_ANGLE);
        assert!(mesher_params.included_angle <= MesherParams::MAX_RESOLVE_FEATURE_ANGLE);
        assert_eq!(
            mesher_params.castellated.get_resolve_feature_angle(),
            mesher_params.included_angle
        );
        assert!(mesher_params.domain.n_cells.iter().all(|&cells| cells > 0));
        assert_eq!(mesher_params.regions.len(), 1);
    }

    #[test]
    fn mesher_params_get_successfully_created_using_fewer_cells() {
        let user_inputs = UserInputs::new(
            Some(VALID_INITIAL_THICKNESS),
            None,
            VALID_N_LAYERS,
            VALID_EXPANSION_RATIO,
        )
        .expect("Could not create the user inputs needed for the test");

        let geometry_report = create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let program_inputs = create_valid_program_inputs(true);

        let mesher_params = MesherParams::new(&user_inputs, &geometry_report, &program_inputs)
            .expect("Could not create the mesher params needed for the test");

        assert_eq!(mesher_params.regions.len(), 1);
        assert!(
            mesher_params
                .castellated
                .get_refinement_surfaces_min_level()
                <= mesher_params
                    .castellated
                    .get_refinement_surfaces_max_level()
        );
    }

    #[test]
    fn mesher_params_gets_created_with_semi_automatic_inputs() {
        let geometry_report = create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let program_inputs = create_valid_program_inputs(false);

        let mesher_params = MesherParams::with_semi_automatic_inputs(
            1_000_000.0,
            0.002,
            1.0,
            Some(0.8),
            &geometry_report,
            &program_inputs,
        )
        .expect("Could not create the mesher params needed for the test");

        assert_eq!(mesher_params.domain.vertices.len(), 8);
        assert!(mesher_params.domain.n_cells.iter().all(|&cells| cells > 0));
        assert_eq!(mesher_params.regions.len(), 1);
    }

    #[test]
    fn mesher_params_gets_created_with_semi_automatic_inputs_without_a_tbl_coverage() {
        let geometry_report = create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let program_inputs = create_valid_program_inputs(false);

        let mesher_params = MesherParams::with_semi_automatic_inputs(
            1_000_000.0,
            0.002,
            1.0,
            None,
            &geometry_report,
            &program_inputs,
        )
        .expect("Could not create the mesher params needed for the test");

        assert_eq!(mesher_params.domain.vertices.len(), 8);
        assert!(mesher_params.domain.n_cells.iter().all(|&cells| cells > 0));
        assert_eq!(mesher_params.regions.len(), 1);
    }

    #[test]
    fn mesher_params_does_not_fail_when_it_can_not_cover_the_tbl() {
        let geometry_report = create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let program_inputs = create_valid_program_inputs(false);

        let mesher_params = MesherParams::with_semi_automatic_inputs(
            1_000_000.0,
            1e-4,
            1.0,
            Some(0.8),
            &geometry_report,
            &program_inputs,
        )
        .expect("Could not create the mesher params needed for the test");

        assert_eq!(mesher_params.regions.len(), 1);
        assert!(mesher_params.regions[0].get_n_layers() > 1);
    }

    #[test]
    fn can_not_create_with_invalid_automatic_inputs() {
        let geometry_report = create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let program_inputs = create_valid_program_inputs(false);

        for invalid in [0.0, -1.0, f64::INFINITY, f64::NAN] {
            let invalid_reynolds = MesherParams::with_semi_automatic_inputs(
                invalid,
                0.002,
                1.0,
                Some(0.8),
                &geometry_report,
                &program_inputs,
            );
            assert!(matches!(
                invalid_reynolds,
                Err(EngineError::NonPositiveFiniteFloat(..))
            ));

            let invalid_initial_layer = MesherParams::with_semi_automatic_inputs(
                1e6,
                invalid,
                1.0,
                Some(0.8),
                &geometry_report,
                &program_inputs,
            );
            assert!(matches!(
                invalid_initial_layer,
                Err(EngineError::NonPositiveFiniteFloat(..))
            ));

            let invalid_boundary_layer = MesherParams::with_semi_automatic_inputs(
                1e6,
                0.002,
                invalid,
                Some(0.8),
                &geometry_report,
                &program_inputs,
            );
            assert!(matches!(
                invalid_boundary_layer,
                Err(EngineError::NonPositiveFiniteFloat(..))
            ));

            let invalid_coverage = MesherParams::with_semi_automatic_inputs(
                1e6,
                0.002,
                1.0,
                Some(invalid),
                &geometry_report,
                &program_inputs,
            );
            assert!(matches!(
                invalid_coverage,
                Err(EngineError::NonPositiveFiniteFloat(..))
            ));
        }
    }

    #[test]
    fn can_not_create_with_an_empty_bounding_box() {
        let user_inputs = UserInputs::new(
            Some(VALID_INITIAL_THICKNESS),
            None,
            VALID_N_LAYERS,
            VALID_EXPANSION_RATIO,
        )
        .expect("Could not create the user inputs needed for the test");

        let geometry_report = create_geometry_report_with_empty_bounding_box();
        let program_inputs = create_valid_program_inputs(false);

        let result = MesherParams::new(&user_inputs, &geometry_report, &program_inputs);
        assert!(matches!(result, Err(EngineError::EmptyBoundingBox)));
    }

    #[test]
    fn can_not_create_with_invalid_total_thickness() {
        let user_inputs = UserInputs::new(Some(0.2), None, 10, 1.5)
            .expect("Could not create the user inputs needed for the test");

        let geometry_report = create_geometry_report([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
        let program_inputs = create_valid_program_inputs(false);

        let result = MesherParams::new(&user_inputs, &geometry_report, &program_inputs);
        assert!(matches!(
            result,
            Err(EngineError::InvalidTotalThickness(..))
        ));
    }

    #[test]
    fn vertices_follow_block_mesh_order() {
        let vertices =
            MesherParams::get_vertices_in_block_mesh_order([0.0, 1.0, 2.0], [3.0, 4.0, 5.0]);
        assert_eq!(
            vertices,
            [
                [0.0, 1.0, 2.0],
                [3.0, 1.0, 2.0],
                [3.0, 4.0, 2.0],
                [0.0, 4.0, 2.0],
                [0.0, 1.0, 5.0],
                [3.0, 1.0, 5.0],
                [3.0, 4.0, 5.0],
                [0.0, 4.0, 5.0],
            ]
        );
    }
}
