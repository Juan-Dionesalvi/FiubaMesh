use crate::analysis::geometry_report::GeometryReport;
use crate::engine::engine_errors::EngineError;
use crate::engine::program_inputs::ProgramInputs;
use crate::engine::region_params::RegionParams;
use crate::engine::validators::ValidateFloat;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
pub struct LayerSettings {
    pub final_layer_thickness: f64,
    pub total_thickness: f64,
    pub n_layers: usize,
}

#[derive(Debug, Clone, Copy)]
struct CellEstimationParams {
    refined_cell_size: f64,
    n_layers: usize,
    stl_area: f64,
    max_cells: usize,
    n_cells_between_levels: usize,
}

#[derive(Debug, Clone, Copy)]
struct DomainLayout {
    domain_min: [f64; 3],
    domain_max: [f64; 3],
    n_cells: [usize; 3],
    base_cell_size: f64,
    max_refinement_level: usize,
}

#[derive(Debug, Clone)]
pub struct DomainParams {
    base_cell_size: f64,
    max_refinement_level: usize,
    n_cells_between_levels: usize,
    domain_min: [f64; 3],
    domain_max: [f64; 3],
    n_cells: [usize; 3],
}

impl DomainParams {
    const HIGH_REFINEMENT_REWARD: f64 = 100.0;
    const BBOX_LOW_RESOLUTION_PUNISHMENT: f64 = 50.0;

    pub const MIN_REFINEMENT: usize = 3;
    pub const MAX_REFINEMENT: usize = 7;

    // Returns a struct with the characteristics of the meshing domain
    // The final layer thickness, total thickness, amount of layers and maximum amount of cells have to be positive
    // The extrema of the bounding box must have finite values
    pub fn new(
        layer_settings: LayerSettings,
        max_cells: usize,
        bbox_max: [f64; 3],
        bbox_min: [f64; 3],
        geometry_report: &GeometryReport,
        program_inputs: &ProgramInputs,
    ) -> Result<DomainParams, EngineError> {
        let LayerSettings {
            final_layer_thickness,
            total_thickness,
            n_layers,
        } = layer_settings;

        Self::check_valid_parameters(
            final_layer_thickness,
            total_thickness,
            n_layers,
            max_cells,
            bbox_max,
            bbox_min,
        )?;

        let refined_cell_size = Self::calculate_refined_cell_size(
            final_layer_thickness,
            total_thickness,
            n_layers,
            max_cells,
            geometry_report,
            program_inputs,
        )?;

        let n_cells_between_levels =
            Self::calculate_n_cells_between_levels(total_thickness, refined_cell_size);

        let estimation = CellEstimationParams {
            refined_cell_size,
            n_layers,
            stl_area: geometry_report.get_total_area(),
            max_cells,
            n_cells_between_levels,
        };

        let DomainLayout {
            domain_min,
            domain_max,
            n_cells,
            base_cell_size,
            max_refinement_level,
        } = Self::build_domain(bbox_min, bbox_max, estimation, program_inputs)?;

        Ok(DomainParams {
            base_cell_size,
            max_refinement_level,
            n_cells_between_levels,
            domain_min,
            domain_max,
            n_cells,
        })
    }

    // Returns a domain with the final base cell size and maximum refinement level to accomodate the given bounding box and other parameters received
    fn build_domain(
        bbox_min: [f64; 3],
        bbox_max: [f64; 3],
        estimation: CellEstimationParams,
        program_inputs: &ProgramInputs,
    ) -> Result<DomainLayout, EngineError> {
        let given_domain_min = program_inputs.get_domain_min();
        let given_domain_max = program_inputs.get_domain_max();
        let given_base_cell_size = program_inputs.get_base_cell_size();
        let given_refined_cell_size = program_inputs.get_refined_cell_size();

        let mut domain_min: [f64; 3];
        let mut domain_max: [f64; 3];
        let n_cells: [usize; 3];

        (domain_min, domain_max) = match (given_domain_min, given_domain_max) {
            (Some(min), Some(max)) => (min, max),
            (_, _) => Self::get_domain_points_from_bbox(bbox_min, bbox_max),
        };

        match given_base_cell_size {
            Some(base_cell_size) => {
                (domain_min, domain_max, n_cells, _) =
                    Self::get_adjusted_domain_values(domain_min, domain_max, base_cell_size);

                let max_refinement_level = Self::calculate_max_refinement_level(
                    base_cell_size,
                    given_refined_cell_size,
                    estimation.refined_cell_size,
                );

                Ok(DomainLayout {
                    domain_min,
                    domain_max,
                    n_cells,
                    base_cell_size,
                    max_refinement_level,
                })
            }
            None => Self::build_domain_from_refined_cell_size(
                domain_min,
                domain_max,
                Self::get_axes_lengths(bbox_min, bbox_max),
                estimation,
                program_inputs.get_min_cells_at_bbox_axis(),
            ),
        }
    }

    // Ensures the struct parameters are valid
    fn check_valid_parameters(
        final_layer_thickness: f64,
        total_thickness: f64,
        n_layers: usize,
        max_cells: usize,
        bbox_max: [f64; 3],
        bbox_min: [f64; 3],
    ) -> Result<usize, EngineError> {
        final_layer_thickness.ensure_positive_finite("La altura de la última capa")?;
        total_thickness.ensure_positive_finite("La pila de capas")?;

        for axis in 0..3 {
            if !bbox_max[axis].is_finite() || !bbox_min[axis].is_finite() {
                return Err(EngineError::NonFiniteFloat(
                    "coordenadas de la bounding box".into(),
                ));
            }

            if bbox_max[axis] < bbox_min[axis] || bbox_max[axis] - bbox_min[axis] <= 0.0 {
                return Err(EngineError::EmptyBoundingBox);
            }
        }

        if n_layers < 1 {
            return Err(EngineError::InvalidAmountOfLayers);
        } else if max_cells < 1 {
            return Err(EngineError::ValueSmallerThan(
                "límite de celdas".into(),
                "0".into(),
            ));
        }

        Ok(0)
    }

    // Returns the maximum refinement level based on the definitive base cell size and the wanted refined cell size
    fn calculate_max_refinement_level(
        base_cell_size: f64,
        given_refined_cell_size: Option<f64>,
        refined_cell_size: f64,
    ) -> usize {
        if base_cell_size <= refined_cell_size {
            return 0;
        }

        match given_refined_cell_size {
            Some(_) => (base_cell_size / refined_cell_size).log2().round() as usize,
            None => {
                let mut max_refinement_level: usize = 0;
                let mut current_cell_size = base_cell_size;

                while current_cell_size > refined_cell_size {
                    max_refinement_level += 1;
                    current_cell_size /= 2.0;
                }

                max_refinement_level.saturating_sub(1)
            }
        }
    }

    fn calculate_n_cells_between_levels(total_thickness: f64, refined_cell_size: f64) -> usize {
        (total_thickness / refined_cell_size).ceil() as usize
    }

    // Returns the smallest refined cell size for the mesh, based on the geometry of the stl, the amount of cells available and the program inputs
    fn calculate_refined_cell_size(
        final_layer_thickness: f64,
        total_thickness: f64,
        n_layers: usize,
        max_cells: usize,
        geometry_report: &GeometryReport,
        program_inputs: &ProgramInputs,
    ) -> Result<f64, EngineError> {
        let refined_cell_size_per_region = RegionParams::get_cell_size_per_region(
            final_layer_thickness,
            total_thickness,
            geometry_report,
            true,
        );

        let min_cell_size_in_regions =
            Self::get_min_cell_size_in_regions(refined_cell_size_per_region);

        let min_cell_size_allowed = Self::get_min_cell_size_allowed(
            n_layers,
            max_cells,
            geometry_report.get_total_area(),
            total_thickness,
            min_cell_size_in_regions,
        );

        if program_inputs
            .get_refined_cell_size()
            .is_some_and(|wanted_size| wanted_size < min_cell_size_allowed)
        {
            return Err(EngineError::InvalidRefinedCellSize);
        }

        let wanted_refined_cell_size = match program_inputs.get_refined_cell_size() {
            Some(size) => size,
            None => min_cell_size_allowed,
        };

        Ok(wanted_refined_cell_size.max(min_cell_size_allowed.max(min_cell_size_in_regions)))
    }

    // Gives a partial estimation of the amount of cells the mesh will take
    fn get_partial_cells_estimation(
        n_layers: usize,
        stl_area: f64,
        total_thickness: f64,
        refined_cell_size: f64,
    ) -> f64 {
        let n_cells_between_levels =
            Self::calculate_n_cells_between_levels(total_thickness, refined_cell_size);

        (n_cells_between_levels as f64 + n_layers as f64) * (stl_area / refined_cell_size.powf(2.0))
    }

    // Returns the minimum size the surface cell of the mesh can have based on the cell budget
    // It only uses a certain percentage of the cell budget to make sure the mesh does not exceed the limit when adding the domain cells
    fn get_min_cell_size_allowed(
        n_layers: usize,
        max_cells: usize,
        stl_area: f64,
        total_thickness: f64,
        min_cell_size_in_regions: f64,
    ) -> f64 {
        const SURFACE_CELLS_PERCENTAGE: f64 = 0.85;

        let mut min_refined_cell_size: f64 = min_cell_size_in_regions;
        let mut max_refined_cell_size: f64 = min_refined_cell_size * 2.0;

        let wanted_surface_cells = (max_cells as f64) * SURFACE_CELLS_PERCENTAGE;

        while Self::get_partial_cells_estimation(
            n_layers,
            stl_area,
            total_thickness,
            max_refined_cell_size,
        ) > wanted_surface_cells
        {
            max_refined_cell_size *= 2.0;
        }

        for _ in 0..60 {
            let center = 0.5 * (min_refined_cell_size + max_refined_cell_size);

            if Self::get_partial_cells_estimation(n_layers, stl_area, total_thickness, center)
                > wanted_surface_cells
            {
                min_refined_cell_size = center;
            } else {
                max_refined_cell_size = center;
            }
        }

        max_refined_cell_size
    }

    // Returns the smallest refined cell size across all regions
    fn get_min_cell_size_in_regions(cell_size_per_region: HashMap<String, f64>) -> f64 {
        let mut min_cell_size: f64 = 0.0;

        for (_, cell_size) in cell_size_per_region {
            if min_cell_size == 0.0 {
                min_cell_size = cell_size;
            }

            min_cell_size = min_cell_size.min(cell_size);
        }

        min_cell_size
    }

    // Returns the amount of cells involved at refinement stages
    fn get_refinement_cells(
        refined_cell_size: f64,
        base_cell_size: f64,
        stl_area: f64,
        n_cells_between_levels: usize,
    ) -> f64 {
        let mut current_cell_size = refined_cell_size;
        let mut refinement_cells = 0.0;

        while current_cell_size < base_cell_size * 0.99 {
            let cells_at_level = stl_area / current_cell_size.powi(2);

            refinement_cells += (n_cells_between_levels as f64) * cells_at_level;
            current_cell_size *= 2.0;
        }

        refinement_cells
    }

    // Returns a complete estimation on the amount of cells the mesh will take
    fn get_total_cells_estimation(
        base_cell_size: f64,
        refined_cell_size: f64,
        stl_area: f64,
        domain_volume: f64,
        n_layers: usize,
        n_cells_between_levels: usize,
    ) -> f64 {
        const APPROXIMATE_LAYER_COVERAGE: f64 = 0.92;

        let base_cells = domain_volume / base_cell_size.powi(3);
        let surface_cells = stl_area / refined_cell_size.powi(2);

        let refinement_cells = Self::get_refinement_cells(
            refined_cell_size,
            base_cell_size,
            stl_area,
            n_cells_between_levels,
        );
        let layer_cells = (n_layers as f64) * surface_cells * APPROXIMATE_LAYER_COVERAGE;

        base_cells + layer_cells + refinement_cells
    }

    fn get_axes_lengths(min_coordinates: [f64; 3], max_coordinates: [f64; 3]) -> [f64; 3] {
        [
            max_coordinates[0] - min_coordinates[0],
            max_coordinates[1] - min_coordinates[1],
            max_coordinates[2] - min_coordinates[2],
        ]
    }

    // Produces the characteristics of the domain, based on a particular refined cell size
    // It chooses the best option by rewarding a higher level of refinement, whilst punishing low cell definition at any bounding box axis
    fn build_domain_from_refined_cell_size(
        domain_min: [f64; 3],
        domain_max: [f64; 3],
        bbox_length: [f64; 3],
        estimation: CellEstimationParams,
        min_cells_at_bbox_axis: Option<usize>,
    ) -> Result<DomainLayout, EngineError> {
        const TOTAL_CELLS_PERCENTAGE: f64 = 0.95;

        let CellEstimationParams {
            refined_cell_size,
            n_layers,
            stl_area,
            max_cells,
            n_cells_between_levels,
        } = estimation;

        let mut optimal_score = f64::NEG_INFINITY;
        let mut optimal_n_cells: [usize; 3] = [0, 0, 0];
        let mut optimal_domain_min = [0.0; 3];
        let mut optimal_domain_max = [0.0; 3];
        let mut optimal_base_cell_size = 0.0;
        let mut optimal_refinement_level: usize = Self::MIN_REFINEMENT;

        for refinement_level in Self::MIN_REFINEMENT..(Self::MAX_REFINEMENT + 1) {
            let base_cell_size = refined_cell_size * 2.0_f64.powf(refinement_level as f64);

            let score = (refinement_level as f64 * Self::HIGH_REFINEMENT_REWARD)
                - Self::get_bbox_coverage_punishment(
                    bbox_length,
                    base_cell_size,
                    min_cells_at_bbox_axis,
                );

            let (domain_min, domain_max, n_cells, domain_volume) =
                Self::get_adjusted_domain_values(domain_min, domain_max, base_cell_size);

            let total_cells = Self::get_total_cells_estimation(
                base_cell_size,
                refined_cell_size,
                stl_area,
                domain_volume,
                n_layers,
                n_cells_between_levels,
            );

            if total_cells > (max_cells as f64) * TOTAL_CELLS_PERCENTAGE {
                if refinement_level == Self::MAX_REFINEMENT {
                    return Err(EngineError::InsufficientAmountOfCells);
                }

                continue;
            }

            if score > optimal_score {
                optimal_score = score;
                optimal_n_cells = n_cells;
                optimal_domain_min = domain_min;
                optimal_domain_max = domain_max;
                optimal_base_cell_size = base_cell_size;
                optimal_refinement_level = refinement_level;
            }
        }

        Ok(DomainLayout {
            domain_min: optimal_domain_min,
            domain_max: optimal_domain_max,
            n_cells: optimal_n_cells,
            base_cell_size: optimal_base_cell_size,
            max_refinement_level: optimal_refinement_level,
        })
    }

    // Determines a domain that leaves a margin on each side of the given bounding box, relative to its largest axis
    fn get_domain_points_from_bbox(bbox_min: [f64; 3], bbox_max: [f64; 3]) -> ([f64; 3], [f64; 3]) {
        const DOMAIN_MARGIN_FACTOR: f64 = 0.75;

        let bbox_length = Self::get_axes_lengths(bbox_min, bbox_max);
        let max_length = bbox_length[0].max(bbox_length[1].max(bbox_length[2]));
        let margin = DOMAIN_MARGIN_FACTOR * max_length;

        let domain_min = [
            bbox_min[0] - margin,
            bbox_min[1] - margin,
            bbox_min[2] - margin,
        ];
        let domain_max = [
            bbox_max[0] + margin,
            bbox_max[1] + margin,
            bbox_max[2] + margin,
        ];

        (domain_min, domain_max)
    }

    // Returns an adjusted domain that produces perfectly cubic cells
    fn get_adjusted_domain_values(
        given_domain_min: [f64; 3],
        given_domain_max: [f64; 3],
        base_cell_size: f64,
    ) -> ([f64; 3], [f64; 3], [usize; 3], f64) {
        const AXIS_AMOUNT: usize = 3;

        let mut domain_min = [0.0; 3];
        let mut domain_max = [0.0; 3];
        let mut n_cells: [usize; 3] = [0, 0, 0];

        for axis_index in 0..AXIS_AMOUNT {
            let center = 0.5 * (given_domain_min[axis_index] + given_domain_max[axis_index]);
            let wanted_length = given_domain_max[axis_index] - given_domain_min[axis_index];

            // The substraction prevents an extra cell if the division is exact
            // and the floating point gives a result like 60.00000000000001
            n_cells[axis_index] = (wanted_length / base_cell_size - 1e-9).ceil() as usize;

            let length = n_cells[axis_index] as f64 * base_cell_size;

            domain_min[axis_index] = center - length / 2.0;
            domain_max[axis_index] = center + length / 2.0;
        }

        let domain_volume = (domain_max[0] - domain_min[0])
            * (domain_max[1] - domain_min[1])
            * (domain_max[2] - domain_min[2]);

        (domain_min, domain_max, n_cells, domain_volume)
    }

    // Returns the punishment for low resolution at any bounding box axis
    fn get_bbox_coverage_punishment(
        bbox_length: [f64; 3],
        base_cell_size: f64,
        min_cells_at_bbox_axis: Option<usize>,
    ) -> f64 {
        let min_cells_at_bbox_axis = match min_cells_at_bbox_axis {
            Some(cells) => cells as f64,
            None => 20.0,
        };

        let mut punishment: f64 = 0.0;

        for length in bbox_length {
            if (length / base_cell_size) < min_cells_at_bbox_axis {
                punishment += (min_cells_at_bbox_axis - (length / base_cell_size))
                    * Self::BBOX_LOW_RESOLUTION_PUNISHMENT;
            }
        }

        punishment
    }

    pub fn get_base_cell_size(&self) -> f64 {
        self.base_cell_size
    }

    pub fn get_max_refinement_level(&self) -> usize {
        self.max_refinement_level
    }

    pub fn get_n_cells_between_levels(&self) -> usize {
        self.n_cells_between_levels
    }

    pub fn get_domain_min(&self) -> [f64; 3] {
        self.domain_min
    }

    pub fn get_domain_max(&self) -> [f64; 3] {
        self.domain_max
    }

    pub fn get_n_cells(&self) -> [usize; 3] {
        self.n_cells
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface_parser::{Point, Region, SurfaceMesh, Topology};

    const EPSILON: f64 = 1e-8;
    const BBOX_MIN: [f64; 3] = [0.0, 0.0, 0.0];
    const BBOX_MAX: [f64; 3] = [10.0, 10.0, 10.0];
    const VALID_FINAL_THICKNESS: f64 = 0.0072;
    const VALID_TOTAL_THICKNESS: f64 = 0.0182;
    const VALID_N_LAYERS: usize = 3;
    const VALID_MAX_CELLS: usize = 4_000_000;

    fn create_default_program_inputs() -> ProgramInputs {
        ProgramInputs::new(Some(VALID_MAX_CELLS), 4, false, None, None, None, None)
            .expect("Could not create the program inputs needed for the test")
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

        GeometryReport::new(&mesh, &topology)
            .expect("Could not create the geometry report needed for the test")
    }

    fn valid_layers() -> LayerSettings {
        LayerSettings {
            final_layer_thickness: VALID_FINAL_THICKNESS,
            total_thickness: VALID_TOTAL_THICKNESS,
            n_layers: VALID_N_LAYERS,
        }
    }

    #[test]
    fn domain_params_gets_successfully_created_automatically() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let program_inputs = create_default_program_inputs();

        let params = DomainParams::new(
            valid_layers(),
            VALID_MAX_CELLS,
            BBOX_MAX,
            BBOX_MIN,
            &report,
            &program_inputs,
        )
        .expect("Could not create the domain params needed for the test");

        assert!(params.get_base_cell_size() > 0.0);
        assert!(params.get_max_refinement_level() >= DomainParams::MIN_REFINEMENT);
        assert!(params.get_max_refinement_level() <= DomainParams::MAX_REFINEMENT);
        assert!(params.get_n_cells_between_levels() >= 1);

        let domain_min = params.get_domain_min();
        let domain_max = params.get_domain_max();
        let n_cells = params.get_n_cells();

        for i in 0..3 {
            assert!(n_cells[i] > 0);
            assert!(domain_min[i] < BBOX_MIN[i]);
            assert!(domain_max[i] > BBOX_MAX[i]);
            let expected_length = n_cells[i] as f64 * params.get_base_cell_size();
            assert!(((domain_max[i] - domain_min[i]) - expected_length).abs() < EPSILON);
        }
    }

    #[test]
    fn domain_params_respects_custom_domain_and_base_cell_size() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let custom_domain = [[-5.0, -5.0, -5.0], [15.0, 15.0, 15.0]];
        let program_inputs = ProgramInputs::new(
            Some(VALID_MAX_CELLS),
            4,
            false,
            None,
            Some(2.0),
            Some(0.25),
            Some(custom_domain),
        )
        .expect("Could not create the program inputs needed for the test");

        let params = DomainParams::new(
            valid_layers(),
            VALID_MAX_CELLS,
            BBOX_MAX,
            BBOX_MIN,
            &report,
            &program_inputs,
        )
        .expect("Could not create the domain params needed for the test");

        assert!((params.get_base_cell_size() - 2.0).abs() < EPSILON);
        assert_eq!(params.get_n_cells(), [10, 10, 10]);
        assert!(params.get_max_refinement_level() >= 1);

        for i in 0..3 {
            assert!((params.get_domain_min()[i] - (-5.0)).abs() < EPSILON);
            assert!((params.get_domain_max()[i] - 15.0).abs() < EPSILON);
        }
    }

    #[test]
    fn domain_params_respects_custom_refined_cell_size() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let wanted_refined = 0.1;
        let program_inputs = ProgramInputs::new(
            Some(VALID_MAX_CELLS),
            4,
            false,
            Some(10),
            None,
            Some(wanted_refined),
            None,
        )
        .expect("Could not create the program inputs needed for the test");

        let params = DomainParams::new(
            valid_layers(),
            VALID_MAX_CELLS,
            BBOX_MAX,
            BBOX_MIN,
            &report,
            &program_inputs,
        )
        .expect("Could not create the domain params needed for the test");

        let effective_refined =
            params.get_base_cell_size() / 2.0_f64.powf(params.get_max_refinement_level() as f64);
        assert!((effective_refined - wanted_refined).abs() < EPSILON);
    }

    #[test]
    fn can_not_create_with_refined_cell_size_below_budget() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let program_inputs = ProgramInputs::new(
            Some(VALID_MAX_CELLS),
            4,
            false,
            None,
            None,
            Some(1e-6),
            None,
        )
        .expect("Could not create the program inputs needed for the test");

        let result = DomainParams::new(
            valid_layers(),
            VALID_MAX_CELLS,
            BBOX_MAX,
            BBOX_MIN,
            &report,
            &program_inputs,
        );

        assert!(matches!(result, Err(EngineError::InvalidRefinedCellSize)));
    }

    #[test]
    fn can_not_create_with_insufficient_amount_of_cells() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let program_inputs = ProgramInputs::new(Some(1), 1, false, None, None, None, None)
            .expect("Could not create the program inputs needed for the test");

        let result = DomainParams::new(
            valid_layers(),
            1,
            BBOX_MAX,
            BBOX_MIN,
            &report,
            &program_inputs,
        );

        assert!(matches!(
            result,
            Err(EngineError::InsufficientAmountOfCells)
        ));
    }

    #[test]
    fn can_not_create_with_invalid_final_layer_thickness() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let program_inputs = create_default_program_inputs();

        for invalid_thickness in [0.0, -0.01, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            let result = DomainParams::new(
                LayerSettings {
                    final_layer_thickness: invalid_thickness,
                    ..valid_layers()
                },
                VALID_MAX_CELLS,
                BBOX_MAX,
                BBOX_MIN,
                &report,
                &program_inputs,
            );

            assert!(matches!(
                result,
                Err(EngineError::NonPositiveFiniteFloat(..))
            ));
        }
    }

    #[test]
    fn can_not_create_with_invalid_total_thickness() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let program_inputs = create_default_program_inputs();

        for invalid_thickness in [0.0, -0.5, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            let result = DomainParams::new(
                LayerSettings {
                    total_thickness: invalid_thickness,
                    ..valid_layers()
                },
                VALID_MAX_CELLS,
                BBOX_MAX,
                BBOX_MIN,
                &report,
                &program_inputs,
            );

            assert!(matches!(
                result,
                Err(EngineError::NonPositiveFiniteFloat(..))
            ));
        }
    }

    #[test]
    fn can_not_create_with_invalid_n_layers() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let program_inputs = create_default_program_inputs();

        let result = DomainParams::new(
            LayerSettings {
                n_layers: 0,
                ..valid_layers()
            },
            VALID_MAX_CELLS,
            BBOX_MAX,
            BBOX_MIN,
            &report,
            &program_inputs,
        );

        assert!(matches!(result, Err(EngineError::InvalidAmountOfLayers)));
    }

    #[test]
    fn can_not_create_with_zero_max_cells() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let program_inputs = create_default_program_inputs();

        let result = DomainParams::new(
            valid_layers(),
            0,
            BBOX_MAX,
            BBOX_MIN,
            &report,
            &program_inputs,
        );

        assert!(matches!(result, Err(EngineError::ValueSmallerThan(..))));
    }

    #[test]
    fn can_not_create_with_non_finite_bbox_max() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let program_inputs = create_default_program_inputs();

        let invalid_bboxes = [
            [f64::NAN, 10.0, 10.0],
            [10.0, f64::INFINITY, 10.0],
            [10.0, 10.0, f64::NEG_INFINITY],
        ];

        for invalid_bbox_max in invalid_bboxes {
            let result = DomainParams::new(
                valid_layers(),
                VALID_MAX_CELLS,
                invalid_bbox_max,
                BBOX_MIN,
                &report,
                &program_inputs,
            );

            assert!(matches!(result, Err(EngineError::NonFiniteFloat(..))));
        }
    }

    #[test]
    fn can_not_create_with_non_finite_bbox_min() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let program_inputs = create_default_program_inputs();

        let invalid_bboxes = [
            [f64::NAN, 0.0, 0.0],
            [0.0, f64::INFINITY, 0.0],
            [0.0, 0.0, f64::NEG_INFINITY],
        ];

        for invalid_bbox_min in invalid_bboxes {
            let result = DomainParams::new(
                valid_layers(),
                VALID_MAX_CELLS,
                BBOX_MAX,
                invalid_bbox_min,
                &report,
                &program_inputs,
            );

            assert!(matches!(result, Err(EngineError::NonFiniteFloat(..))));
        }
    }

    #[test]
    fn can_not_create_with_empty_or_inverted_bbox() {
        let report = create_geometry_report(BBOX_MIN, BBOX_MAX);
        let program_inputs = create_default_program_inputs();

        let invalid_pairs = [
            ([0.0, 0.0, 0.0], [0.0, 10.0, 10.0]),
            ([0.0, 10.0, 0.0], [10.0, 10.0, 10.0]),
            ([12.0, 0.0, 0.0], [10.0, 10.0, 10.0]),
            ([0.0, 0.0, 15.0], [10.0, 10.0, 10.0]),
        ];

        for (bbox_min, bbox_max) in invalid_pairs {
            let result = DomainParams::new(
                valid_layers(),
                VALID_MAX_CELLS,
                bbox_max,
                bbox_min,
                &report,
                &program_inputs,
            );

            assert!(matches!(result, Err(EngineError::EmptyBoundingBox)));
        }
    }
}
