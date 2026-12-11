use crate::MyApp;
use crate::gui::advanced_settings::{AdvancedForm, AdvancedSettings};
use crate::gui::app::StatusMessage;
use crate::gui::buttons;
use crate::gui::parameters::{ParamMode, Parameters, Thickness};
use eframe::egui;
use egui::{Color32, RichText, TextEdit, Ui};
use rfd::FileDialog;

#[derive(Clone, Copy)]
enum Filter {
    Digits,
    Float,
}

const FILES_COLOR: Color32 = egui::Color32::from_rgb(10, 70, 170);

/// ------------------------------------------------------------------------------
///                                 Helpers
/// ------------------------------------------------------------------------------

fn add_label_with_text(ui: &mut Ui, text: &str, hover: Option<&str>) {
    let resp = ui.label(RichText::new(text).color(egui::Color32::WHITE));
    if let Some(hover_value) = hover {
        resp.on_hover_text(hover_value);
    }
}

fn add_text_field(ui: &mut Ui, text_to_edit: &mut String, hint: &str) -> bool {
    ui.add(
        TextEdit::singleline(text_to_edit)
            .hint_text(hint)
            .desired_width(100.0),
    )
    .changed()
}

fn add_filtered_field(ui: &mut Ui, text: &mut String, hint: &str, filter: Filter) -> bool {
    let changed = add_text_field(ui, text, hint);
    match filter {
        Filter::Digits => text.retain(|c| c.is_ascii_digit()),
        Filter::Float => {
            text.retain(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))
        }
    }
    changed
}

fn toggle_button(ui: &mut Ui, selected: &mut bool, label: &str) {
    let button = egui::Button::new(label).selected(*selected);

    if ui.add(button).clicked() {
        *selected = !*selected;
    }
}

fn zoom_selector(ui: &mut Ui) -> Option<f32> {
    let mut zoom = ui.ctx().zoom_factor();
    let prev_zoom = zoom;
    egui::ComboBox::from_id_salt("zoom_selector")
        .selected_text(format!("🔍 {:.0}%", zoom * 100.0))
        .width(80.0)
        .show_ui(ui, |ui| {
            for percent in [60, 70, 80, 90, 100, 110, 125, 150] {
                let factor = percent as f32 / 100.0;
                ui.selectable_value(&mut zoom, factor, format!("{percent}%"));
            }
        });

    if (zoom - prev_zoom).abs() > f32::EPSILON {
        ui.ctx().set_zoom_factor(zoom);
        return Some(zoom);
    }

    None
}

pub fn heading(ui: &mut Ui, show_debug: &mut bool, show_advanced: &mut bool) -> Option<f32> {
    let mut zoom = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Configuración del Mallado OpenFOAM")
                .heading()
                .color(Color32::from_rgb(255, 255, 255)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.scope(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(10.0, 6.0);

                buttons::set_heading_buttons_style(ui);

                toggle_button(ui, show_advanced, "⚙ Avanzada");
                toggle_button(ui, show_debug, "🛠 Debug");
                zoom = zoom_selector(ui);
            });
        });
    });

    zoom
}

pub fn busy_indicator(ui: &mut egui::Ui, msg: &str) {
    ui.spinner();
    ui.label(egui::RichText::new(msg).color(Color32::LIGHT_BLUE));
}

/// ------------------------------------------------------------------------------
///                         Selectors
/// ------------------------------------------------------------------------------

pub fn case_directory_selector(ui: &mut Ui, app: &mut MyApp) {
    ui.label(RichText::new("Carpeta de Caso Actual:").strong().size(16.0));

    let mut directory_string = app.current_case_directory.display().to_string();
    let font_id = egui::TextStyle::Body.resolve(ui.style());

    let path_width = ui.fonts_mut(|font| {
        font.layout_no_wrap(directory_string.clone(), font_id, egui::Color32::WHITE)
            .size()
            .x
    });

    let path_button_width = 80.0;
    let spacing = ui.spacing().item_spacing.x;

    let max_text_width = (ui.available_width() - path_button_width - spacing - 40.0).max(100.0);
    let text_width = (path_width + 30.0).clamp(100.0, max_text_width);

    ui.horizontal(|ui| {
        ui.add_sized(
            [text_width, 28.0],
            egui::TextEdit::singleline(&mut directory_string).interactive(false),
        );

        if ui
            .add_sized([path_button_width, 28.0], egui::Button::new("Cambiar"))
            .clicked()
        {
            if let Some(folder) = rfd::FileDialog::new()
                .set_title("Especificar Carpeta de Caso")
                .set_directory(&app.current_case_directory)
                .pick_folder()
            {
                if MyApp::path_does_not_contain_spaces(&folder) {
                    app.try_to_update_current_case_directory(folder);
                } else {
                    app.set_status(StatusMessage::Error(
                        "La ruta de la carpeta de caso no puede contener espacios en blanco"
                            .to_string(),
                    ));
                }
            }
        }
    });
}

pub fn selector_mode(ui: &mut Ui, mode: &mut ParamMode) {
    ui.label(RichText::new("Tipo de parámetros:").strong().size(16.0));
    egui::Frame::group(ui.style())
        .corner_radius(egui::CornerRadius::same(5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(mode, ParamMode::Manual, "Modo manual");
                ui.selectable_value(mode, ParamMode::SemiAutomatic, "Modo semi automático");
            });
        });
}

pub fn selector_thickness(ui: &mut Ui, thicktype: &mut Thickness) {
    ui.label(
        RichText::new("Definir espesor de capa límite por:")
            .strong()
            .size(16.0),
    );
    egui::Frame::group(ui.style())
        .corner_radius(egui::CornerRadius::same(5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(thicktype, Thickness::Inicial, "Espesor Inicial");
                ui.selectable_value(thicktype, Thickness::Final, "Espesor Final");
            });
        });
}

/// ------------------------------------------------------------------------------
///                           Panels
/// ------------------------------------------------------------------------------

pub fn panel_parameters(ui: &mut egui::Ui, parameters: &mut Parameters) {
    match parameters.mode {
        ParamMode::Manual => panel_manual(ui, parameters),
        ParamMode::SemiAutomatic => panel_semiautomatic(ui, parameters),
    }
}

/// ------------------------------------------------------------------------------

/// ------------------------------------------------------------------------------
///                           Panel Semiautomatico
/// ------------------------------------------------------------------------------

fn semiautomatic_labels(ui: &mut Ui) {
    add_label_with_text(
        ui,
        "Espesor primera capa(m):",
        Some("Ingresar en METROS. Ej: 0.00001 equivale a 0.01 mm"),
    );

    add_label_with_text(
        ui,
        "Número de Reynolds:",
        Some("Admite notación científica(1e6)."),
    );
    add_label_with_text(
        ui,
        "Longitud característica(m):",
        Some("Ingresar en Metros. Ej: 0.00001 equivale a 0.01 mm"),
    );
    ui.end_row();
}

fn semiautomatic_inputs(ui: &mut Ui, parameters: &mut Parameters) {
    add_filtered_field(
        ui,
        &mut parameters.first_layer_str,
        "0.00001",
        Filter::Float,
    );
    add_filtered_field(ui, &mut parameters.reynolds_str, "1e6", Filter::Float);
    add_filtered_field(
        ui,
        &mut parameters.characteristic_length_str,
        "1.0",
        Filter::Float,
    );

    ui.end_row();
}

fn panel_semiautomatic(ui: &mut Ui, parameters: &mut Parameters) {
    ui.label(RichText::new("Parámetros:").strong().size(16.0));
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .show(ui, |ui| {
            ui.add_space(5.0);

            egui::Grid::new("Reynolds_grid")
                .num_columns(3)
                .spacing([25.0, 8.0])
                .show(ui, |ui| {
                    semiautomatic_labels(ui);
                    semiautomatic_inputs(ui, parameters);
                });
        });
}

/// ------------------------------------------------------------------------------

/// ------------------------------------------------------------------------------
///                           Panel Manual
/// ------------------------------------------------------------------------------

fn manual_labels(ui: &mut Ui) {
    add_label_with_text(
        ui,
        "Valor del espesor(m):",
        Some("Ingresar en METROS. Ej: 0.00005 equivale a 0.05 mm"),
    );
    add_label_with_text(ui, "Expansion ratio:", None);
    add_label_with_text(ui, "Numero de capas:", None);
    ui.end_row();
}

fn manual_inputs(ui: &mut Ui, parameters: &mut Parameters) {
    add_filtered_field(
        ui,
        &mut parameters.thickness_value_str,
        "0.00005",
        Filter::Float,
    );
    add_filtered_field(
        ui,
        &mut parameters.expansion_ratio_str,
        "1.2",
        Filter::Float,
    );
    add_filtered_field(ui, &mut parameters.n_layers_str, "8", Filter::Digits);
    ui.end_row();
}

pub fn panel_manual(ui: &mut Ui, parameters: &mut Parameters) {
    ui.label(egui::RichText::new("Parámetros:").strong().size(16.0));
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .show(ui, |ui| {
            ui.add_space(5.0);

            egui::Grid::new("Parameters_grid")
                .num_columns(3)
                .spacing([25.0, 8.0])
                .show(ui, |ui| {
                    manual_labels(ui);

                    manual_inputs(ui, parameters);
                });
        });
}

/// ------------------------------------------------------------------------------
///                           Advanced parameters
/// ------------------------------------------------------------------------------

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

pub fn advanced_panel(ui: &mut egui::Ui, app: &mut MyApp) -> Option<Result<(), String>> {
    let grid_width = egui::Grid::new("advanced_grid")
        .num_columns(2)
        .spacing([25.0, 8.0])
        .show(ui, |ui| {
            add_workspace_selector_to_advanced_panel(ui, app);
            add_openfoam_environment_selector_to_advanced_panel(ui, app);

            app.advanced.has_changes |=
                add_cores_row(ui, &mut app.advanced.form, app.advanced.max_cores);
            app.advanced.has_changes |= add_max_cells_row(ui, &mut app.advanced.form);
            app.advanced.has_changes |= add_min_domain_row(ui, &mut app.advanced.form);
            app.advanced.has_changes |= add_max_domain_row(ui, &mut app.advanced.form);
            app.advanced.has_changes |= add_high_quality_row(ui, &mut app.advanced.form);
            app.advanced.has_changes |= add_min_cells_axis_row(ui, &mut app.advanced.form);
            app.advanced.has_changes |= add_base_cell_size_row(ui, &mut app.advanced.form);
            app.advanced.has_changes |= add_refined_cell_size_row(ui, &mut app.advanced.form);
            app.advanced.has_changes |= add_tbl_coverage_row(ui, &mut app.advanced.form);
        })
        .response
        .rect
        .width();

    add_save_advanced_settings_button(ui, &mut app.advanced, grid_width)
}

fn add_openfoam_environment_selector_to_advanced_panel(ui: &mut egui::Ui, app: &mut MyApp) {
    add_label_with_text(
        ui,
        "Entorno de OpenFOAM:",
        Some("Carpeta donde se encuentra instalado OpenFOAM V14."),
    );

    ui.horizontal(|ui| {
        let text = app
            .configuration
            .get_openfoam_environment()
            .display()
            .to_string();

        ui.label(text);
        if ui.button("Cambiar").clicked() {
            match FileDialog::new().pick_file() {
                Some(directory) => {
                    app.try_to_update_openfoam_environment(directory);
                }
                None => {}
            }
        }
    });

    ui.end_row();
}

fn add_workspace_selector_to_advanced_panel(ui: &mut egui::Ui, app: &mut MyApp) {
    add_label_with_text(
        ui,
        "Directorio base:",
        Some("Carpeta donde se crea 'case_openfoam'."),
    );

    ui.horizontal(|ui| {
        let text = app
            .configuration
            .get_workspace_directory()
            .display()
            .to_string();

        ui.label(text);
        if ui.button("Cambiar").clicked() {
            match FileDialog::new().pick_folder() {
                Some(directory) => {
                    if MyApp::path_does_not_contain_spaces(&directory) {
                        app.try_to_update_workspace_directory(directory);
                    } else {
                        app.set_status(StatusMessage::Error(
                            "La ruta del directorio base no puede contener espacios en blanco"
                                .to_string(),
                        ));
                    }
                }
                None => {}
            }
        }
    });

    ui.end_row();
}

fn add_save_advanced_settings_button(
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

fn add_cores_row(ui: &mut egui::Ui, form: &mut AdvancedForm, max_cores: usize) -> bool {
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

fn add_max_cells_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Máximo de celdas:",
        Some("Tope de celdas del refinamiento (maxGlobalCells). Vacío = valor automático."),
        |ui| add_filtered_field(ui, &mut form.max_cells, "automático", Filter::Digits),
    )
}

fn xyz_fields(ui: &mut egui::Ui, values: &mut [String; 3]) -> bool {
    ui.horizontal(|ui| {
        let mut changed = false;
        for (axis, text) in ["x", "y", "z"].into_iter().zip(values.iter_mut()) {
            changed |= add_filtered_field(ui, text, axis, Filter::Float);
        }
        changed
    })
    .inner
}

fn add_min_domain_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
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

fn add_max_domain_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Dominio, punto máximo (m):",
        Some("Esquina máxima (x, y, z) del dominio."),
        |ui| xyz_fields(ui, &mut form.domain_max),
    )
}

fn add_high_quality_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(ui, "Malla de alta definición:", None, |ui| {
        ui.checkbox(&mut form.high_quality_mesh, "Activar")
            .changed()
    })
}

fn add_min_cells_axis_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Mínimo celdas por eje:",
        Some("Cantidad mínima de celdas de la malla base en CADA eje de la bounding box."),
        |ui| add_filtered_field(ui, &mut form.min_cells_axis, "automático", Filter::Digits),
    )
}

fn add_base_cell_size_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Tamaño de celda base (m):",
        Some("Tamaño de las celdas de la malla base."),
        |ui| add_filtered_field(ui, &mut form.base_cell_size, "automático", Filter::Float),
    )
}

fn add_refined_cell_size_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Tamaño de celda refinada (m):",
        Some("Tamaño de las celdas en la superficie, al máximo nivel de refinamiento."),
        |ui| add_filtered_field(ui, &mut form.refined_cell_size, "automático", Filter::Float),
    )
}

fn add_tbl_coverage_row(ui: &mut egui::Ui, form: &mut AdvancedForm) -> bool {
    add_advanced_parameter_row(
        ui,
        "Cobertura de capa turbulenta (%):",
        Some("Porcentaje a cubrir de la capa turbulenta."),
        |ui| add_filtered_field(ui, &mut form.tbl_coverage, "automático", Filter::Float),
    )
}
