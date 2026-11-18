
use crate::analysis::geometry_report::GeometryReport;

// Takes each bin and calculates the variance between the groups created from it
// Returns the bin that yields the biggest variance
pub fn get_otsu_threshold(geometry_report: &GeometryReport) -> usize {
    let total_sum: f64 = get_total_sum(&geometry_report);
    let total_weighted_sum = get_total_weighted_sum(&geometry_report);
    
    let mut inferior_group_weight: f64 = 0.0;
    let mut inferior_group_weighted_sum: f64 = 0.0;
    
    let mut max_variance: f64 = 0.0;
    let mut best_bin_position: usize = 0;
    
    let bin_width = geometry_report.get_dihedral_deg().get_bin();
    
    for position in 0..(180 / bin_width) {
        let frequency = geometry_report.get_dihedral_deg().get_frequency(position * bin_width);
        
        inferior_group_weight += frequency;
        if inferior_group_weight == 0.0 { continue; }
        
        inferior_group_weighted_sum += get_bin_center_in_degrees(position, bin_width) * frequency;
        
        let variance_between_groups = get_variance_between_groups(inferior_group_weight, inferior_group_weighted_sum, total_sum, total_weighted_sum);
                                        
        if variance_between_groups > max_variance {
            max_variance = variance_between_groups;
            best_bin_position = position;
        }
    }
    
    (best_bin_position + 1) * bin_width
}

// Returnes the center of the bin
fn get_bin_center_in_degrees(position: usize, bin_width: usize) -> f64 {
    ((position * bin_width) + (bin_width / 2)) as f64
}

// Returns the sum of all the frequencies multiplied by their respective bin center
fn get_total_weighted_sum(geometry_report: &GeometryReport) -> f64 {
    let mut total_sum = 0.0;
    let bin_width = geometry_report.get_dihedral_deg().get_bin();
    
    for position in 0..(180 / bin_width) {
        total_sum += get_bin_center_in_degrees(position, bin_width) * geometry_report.get_dihedral_deg().get_frequency(position * bin_width);
    }
    
    total_sum
}

// Returns the variance between the groups provided
fn get_variance_between_groups(inferior_group_weight: f64, inferior_group_weighted_sum: f64, total_sum: f64, total_weighted_sum: f64) -> f64 {
    let superior_group_weight = total_sum - inferior_group_weight;
    
    let inferior_group_mean = inferior_group_weighted_sum / inferior_group_weight;
    let superior_group_mean = (total_weighted_sum - inferior_group_weighted_sum) / superior_group_weight;
    
    inferior_group_weight * superior_group_weight * 
                                    (inferior_group_mean - superior_group_mean).powi(2)
}

// Returns the sum of all frequencies in the histogram
fn get_total_sum(geometry_report: &GeometryReport) -> f64 {
    let mut total_sum: f64 = 0.0;
    let dihedral_bin_degrees = geometry_report.get_dihedral_deg().get_bin();
    
    for position in 0..(180/dihedral_bin_degrees) {
        total_sum += geometry_report.get_dihedral_deg().get_frequency(position * dihedral_bin_degrees);
    }
    
    total_sum
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate:: {
        analysis::geometry_report::GeometryReport,
        mesh::{Point, Region, SurfaceMesh, Topology, MeshError},
    };
    use std::f64::consts::PI;
    
    const EPSILON: f64 = 1e-8;
    
    fn add_pair_of_triangles(mesh: &mut SurfaceMesh, x_offset: f64, edge_length: f64, dihedral_degrees: f64) -> Result<u32, MeshError> {
        let theta = dihedral_degrees * PI / 180.0;
        
        let point_a = mesh.add_vertex(Point::new(x_offset, 0.0, 0.0));
        let point_b = mesh.add_vertex(Point::new(x_offset + edge_length, 0.0, 0.0));
        let point_c = mesh.add_vertex(Point::new(x_offset, 1.0, 0.0));
        let point_d = mesh.add_vertex(Point::new(x_offset, -theta.cos(), theta.sin()));
        
        mesh.add_triangle([point_a, point_b, point_c])?;
        mesh.add_triangle([point_b, point_a, point_d])
    }
    
    fn create_geometry_report_with_two_pairs_of_triangles(first_edge_length: f64, first_angle: f64, second_edge_length: f64, second_angle: f64) -> Result<GeometryReport, MeshError> {
        let mut mesh = SurfaceMesh::new();
        
        add_pair_of_triangles(&mut mesh, 0.0, first_edge_length, first_angle)?;
        add_pair_of_triangles(&mut mesh, 10.0, second_edge_length, second_angle)?;

        mesh.add_region(Region::new(&"test".to_string(), 0, 4));
        
        let topology = Topology::new(&mesh);
        match GeometryReport::new(&mesh, &topology) {
            Ok(report) => Ok(report),
            Err(error) => panic!("Could not create the geometry report: {error}")
        }  
    }
    
    #[test]
    fn otsu_returns_boundary_between_two_dihedral_groups() {
        let geometry_report = match create_geometry_report_with_two_pairs_of_triangles(1.0, 0.0, 3.0, 90.0) {
            Ok(report) => report,
            Err(error) => panic!("The test could not be executed because of an error: {error}"),
        };
        
        assert_eq!(get_otsu_threshold(&geometry_report), 5);
    }
    
    #[test]
    fn longer_shared_edge_has_greater_weight_in_histogram() {
        let geometry_report = match create_geometry_report_with_two_pairs_of_triangles(2.0, 0.0, 7.0, 90.0) {
            Ok(report) => report,
            Err(error) => panic!("The test could not be executed because of an error: {error}"),
        };
        
        assert!((geometry_report.get_dihedral_deg().get_frequency(0) - 2.0).abs() < EPSILON);
        assert!((geometry_report.get_dihedral_deg().get_frequency(90) - 7.0).abs() < EPSILON);
    }
    
    #[test]
    fn otsu_threshold_does_not_change_when_all_edge_lengths_are_scaled() {
        let geometry_report = match create_geometry_report_with_two_pairs_of_triangles(1.0, 0.0, 3.0, 90.0) {
            Ok(report) => report,
            Err(error) => panic!("The test could not be executed because of an error: {error}"),
        };
    
        let scaled_geometry_report = match create_geometry_report_with_two_pairs_of_triangles(10.0, 0.0, 30.0, 90.0) {
            Ok(report) => report,
            Err(error) => panic!("The test could not be executed because of an error: {error}"),
        };
    
        assert_eq!(get_otsu_threshold(&geometry_report), get_otsu_threshold(&scaled_geometry_report));   
    }
    
    #[test]
    fn otsu_threshold_is_multiple_of_histogram_bin_width() {
        let geometry_report = match create_geometry_report_with_two_pairs_of_triangles(1.0, 15.0, 2.0, 115.0) {
            Ok(report) => report,
            Err(error) => panic!("The test could not be executed because of an error: {error}"),
        };
        
        let threshold = get_otsu_threshold(&geometry_report);
        
        assert_eq!(threshold % geometry_report.get_dihedral_deg().get_bin(), 0);
        assert!(threshold > 0);
        assert!(threshold <= 180);
    }
    
}