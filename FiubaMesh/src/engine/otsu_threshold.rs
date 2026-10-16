
use crate::analysis::geometry_report::GeometryReport;



// Agarra cada bin y se fija cual sería la varianza entre los dos grupos si divide el histograma ahi.
// Se queda con el bin que produzca la mayor varianza.
pub fn get_otsu_threshold(geometry_report: &GeometryReport) -> usize {
    let total_sum: f64 = get_total_sum(&geometry_report);
    let total_weighted_sum = get_total_weighted_sum(&geometry_report);
    
    let mut inferior_group_weight: f64 = 0.0;
    let mut inferior_group_weighted_sum: f64 = 0.0;
    
    let mut max_variance: f64 = 0.0;
    let mut best_bin_position: usize = 0;
    
    let bin_width = geometry_report.get_dihedral_bin();
    
    for position in 0..(180 / bin_width) {
        let frequency = geometry_report.get_dihedral_frequency(position * bin_width);
        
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

fn get_bin_center_in_degrees(position: usize, bin_width: usize) -> f64 {
    ((position * bin_width) + (bin_width / 2)) as f64
}

fn get_total_weighted_sum(geometry_report: &GeometryReport) -> f64 {
    let mut total_sum = 0.0;
    let bin_width = geometry_report.get_dihedral_bin();
    
    for position in 0..(180 / bin_width) {
        total_sum += get_bin_center_in_degrees(position, bin_width) * geometry_report.get_dihedral_frequency(position * bin_width);
    }
    
    total_sum
}

fn get_variance_between_groups(inferior_group_weight: f64, inferior_group_weighted_sum: f64, total_sum: f64, total_weighted_sum: f64) -> f64 {
    let superior_group_weight = total_sum - inferior_group_weight;
    
    let inferior_group_mean = inferior_group_weighted_sum / inferior_group_weight;
    let superior_group_mean = (total_weighted_sum - inferior_group_weighted_sum) / superior_group_weight;
    
    inferior_group_weight * superior_group_weight * 
                                    (inferior_group_mean - superior_group_mean).powi(2)
}

fn get_total_sum(geometry_report: &GeometryReport) -> f64 {
    let mut total_sum: f64 = 0.0;
    let dihedral_bin_degrees = geometry_report.get_dihedral_bin();
    
    for position in 0..(180/dihedral_bin_degrees) {
        total_sum += geometry_report.get_dihedral_frequency(position * dihedral_bin_degrees);
    }
    
    total_sum
}

