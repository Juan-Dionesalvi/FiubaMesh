
use std::path::PathBuf;
use crate::gui::buttons::FILES_COLOR;
use crate::gui::widgets::Filter;
use crate::gui::widgets::add_filtered_field;
use crate::gui::widgets::add_label_with_text;
use crate::gui::advanced_settings::{AdvancedForm, AdvancedSettings};
use rfd::FileDialog;
use egui::{RichText, Ui, Color32};

// Shows the current workspace and returns the new path if one is choosen.
pub fn get_selected_workspace(ui: &mut egui::Ui, workspace: PathBuf) -> Option<PathBuf> {
    add_label_with_text(
        ui,
        "Directorio base:",
        Some("Carpeta donde se crea 'case_openfoam'."),
    );

    let mut folder = None;

    ui.horizontal(|ui| {
        let text = workspace.display().to_string();

        ui.label(text);
        if ui.button("Cambiar").clicked() {
            folder =  rfd::FileDialog::new()
                .set_title("Especificar Carpeta de Trabajo")
                .set_directory(&workspace)
                .pick_folder();
        }
    });
    ui.end_row();

    folder
}

// Shows the current OpenFOAM environment and returns the new path if one is choosen.
pub fn get_selected_openfoam_environment(ui: &mut egui::Ui, openfoam_environment: PathBuf) -> Option<PathBuf> {
    add_label_with_text(
        ui,
        "Entorno de OpenFOAM:",
        Some("Carpeta donde se encuentra instalado OpenFOAM V14."),
    );
    
    let mut file = None;
    
    ui.horizontal(|ui| {
        let text = openfoam_environment.display().to_string();

        ui.label(text);
        if ui.button("Cambiar").clicked() {
            file = FileDialog::new()
                .set_title("Especificar Entorno de OpenFOAM")
                .pick_file();
        }
    });
    ui.end_row();
    
    file
}

// Shows the save advanced settings button and returns the result of saving if pressed.
pub fn add_save_advanced_settings_button(
    ui: &mut Ui,
    advanced_settings: &mut AdvancedSettings,
    grid_width: f32,
) -> Option<Result<(), String>> {
    ui.add_space(20.0);

    ui.scope(|ui| {
        ui.set_max_width(grid_width);
        ui.vertical_centered(|ui| {
            let text = RichText::new("Guardar cambios")
                .size(13.0)
                .color(Color32::WHITE)
                .strong();

            let save_button = egui::Button::new(text)
                .fill(FILES_COLOR)
                .min_size(egui::vec2(100.0, 25.0));

            if ui
                .add_enabled(advanced_settings.has_changes, save_button)
                .clicked()
            {
                Some(advanced_settings.save())
            } else {
                None
            }
        })
        .inner
    })
    .inner
}

// Adds the used cores selector and returns true if changed.
pub fn add_cores_row(ui: &mut egui::Ui, form: &mut AdvancedForm, max_cores: usize) -> bool {
    add_advanced_parameter_row(
        ui,
        "Procesadores:",
        Some(&format!(
            "Procesadores para el mallado (máximo {max_cores} físicos). \
             Con 1 se ejecuta snappyHexMesh en serie, sin decomposePar."
        )),
        |ui| {
            ui.add(egui::Slider::new(&mut form.cores, 1..=max_cores))
                .changed()
        },
    )
}

// Adds the coordinates selectors for a point and returns true if any is changed.
pub fn xyz_fields(ui: &mut egui::Ui, values: &mut [String; 3]) -> bool {
    ui.horizontal(|ui| {
        let mut changed = false;
        for (axis, text) in ["x", "y", "z"].into_iter().zip(values.iter_mut()) {
            changed |= add_filtered_field(ui, text, axis, Filter::Float);
        }
        changed
    })
    .inner
}

// Adds a row to the advanced parameters section with a numeric input.
fn add_advanced_parameter_row(
    ui: &mut egui::Ui,
    label: &str,
    hover: Option<&str>,
    add_widget: impl FnOnce(&mut egui::Ui) -> bool,
) -> bool {
    add_label_with_text(ui, label, hover);
    let changed = add_widget(ui);

    ui.end_row();
    changed
}

// Adds the maximum cells specifier and returns true if changed.
pub fn add_max_cells_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Máximo de celdas:",
        Some("Tope de celdas del refinamiento (maxGlobalCells). Vacío = valor automático."),
        |ui| add_filtered_field(ui, &mut form.max_cells, "automático", Filter::Digits),
    )
}

// Adds the minimum domain point specifier and returns true if changed.
pub fn add_min_domain_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Dominio, punto mínimo (m):",
        Some(
            "Esquina mínima (x, y, z) del dominio. Dejá los seis campos \
             del dominio vacíos para usar el dominio automático.",
        ),
        |ui| xyz_fields(ui, &mut form.domain_min),
    )
}

// Adds the maximum domain point specifier and returns true if changed.
pub fn add_max_domain_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Dominio, punto máximo (m):",
        Some("Esquina máxima (x, y, z) del dominio."),
        |ui| xyz_fields(ui, &mut form.domain_max),
    )
}

// Adds the high quality mesh selector and returns true if changed.
pub fn add_high_quality_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(ui, "Malla de alta definición:", None, |ui| {
        ui.checkbox(&mut form.high_quality_mesh, "Activar")
            .changed()
    })
}


// Adds the minimum cells at any bbox axis specifier and returns true if changed.
pub fn add_min_cells_axis_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Mínimo de celdas por eje:",
        Some("Cantidad mínima de celdas de la malla base en CADA eje de la bounding box."),
        |ui| add_filtered_field(ui, &mut form.min_cells_axis, "automático", Filter::Digits),
    )
}

// Adds the base cell size specifier and returns true if changed.
pub fn add_base_cell_size_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Tamaño de celda base (m):",
        Some("Tamaño de las celdas de la malla base."),
        |ui| add_filtered_field(ui, &mut form.base_cell_size, "automático", Filter::Float),
    )
}

// Adds the refined cell size specifier and returns true if changed.
pub fn add_refined_cell_size_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Tamaño de celda refinada (m):",
        Some("Tamaño de las celdas en la superficie, al máximo nivel de refinamiento."),
        |ui| add_filtered_field(ui, &mut form.refined_cell_size, "automático", Filter::Float),
    )
}

// Adds the tbl coverage specifier and returns true if changed.
pub fn add_tbl_coverage_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Cobertura de capa turbulenta (%):",
        Some("Porcentaje a cubrir de la capa turbulenta."),
        |ui| add_filtered_field(ui, &mut form.tbl_coverage, "automático", Filter::Float),
    )
}
