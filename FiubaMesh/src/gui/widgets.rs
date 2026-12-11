use crate::gui::app::StatusMessage;
use crate::MyApp;
use crate::gui::advanced_settings::{AdvancedForm, AdvancedSettings};
use crate::gui::parameters::{ParamMode, Parameters, Thickness};
use eframe::egui;
use egui::{Button, Color32, RichText, TextEdit, Ui};
use rfd::FileDialog;
use std::path::PathBuf;

#[derive(Clone, Copy)]
enum Filter {
    Digits,
    Float,
}

const EXECUTE_COLOR: Color32 = egui::Color32::from_rgb(10, 120, 90);
const FILES_COLOR: Color32 = egui::Color32::from_rgb(10, 70, 170);
const CHANGE_COLOR: Color32 = egui::Color32::from_rgb(60, 60, 60);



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
    ).changed()    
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

fn get_disabled_reason_for_mesh_and_save_as_button(is_processing: bool, is_case_ready: bool) -> Option<String> {
    if is_processing {
        return Some("El programa se encuentra procesando, aguarde un momento.".to_string());
    } else if !is_case_ready {
        return Some("No se encontró la configuración. Primero generá los archivos de configuración.".to_string());
    }
    
    None
}

fn get_disabled_reason_for_generation_button(is_processing: bool, can_generate: bool) -> Option<String> {
    if is_processing {
        return Some("El programa se encuentra procesando, aguarde un momento.".to_string());
    } else if !can_generate {
        return Some("Es necesario seleccionar un STL válido y esperar a que finalice de analizarse.".to_string());
    }
    
    None
}

/// ------------------------------------------------------------------------------
fn toggle_button(ui: &mut Ui, selected: &mut bool, label: &str) {
    let button = egui::Button::new(label)
        .selected(*selected);

    if ui.add(button).clicked() {
        *selected = !*selected;
    }
}

pub fn title(ui: &mut Ui, show_debug: &mut bool, show_advanced: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Configuración del Mallado OpenFOAM")
                .heading()
                .color(Color32::from_rgb(255, 255, 255)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.scope(|ui| {
ui.spacing_mut().button_padding = egui::vec2(10.0, 6.0);

                let subtle_border = egui::Stroke::new(0.7, Color32::GRAY);
                let active_border = egui::Stroke::new(1.0, Color32::WHITE);
                let visuals = ui.visuals_mut();

                // Estado normal
                visuals.widgets.inactive.weak_bg_fill = Color32::BLACK;
                visuals.widgets.inactive.bg_fill = Color32::BLACK;
                visuals.widgets.inactive.bg_stroke = subtle_border;

                // Hover
                visuals.widgets.hovered.weak_bg_fill = Color32::from_gray(45);
                visuals.widgets.hovered.bg_fill = Color32::from_gray(45);
                visuals.widgets.hovered.bg_stroke = active_border;

                visuals.widgets.active.bg_stroke = active_border;

                // Desplegable de Zoom abierto
                visuals.widgets.open.weak_bg_fill = FILES_COLOR;
                visuals.widgets.open.bg_fill = FILES_COLOR;
                visuals.widgets.open.bg_stroke = active_border;
                visuals.widgets.open.fg_stroke = active_border;

                // Botones Avanzada / Debug activos
                visuals.selection.bg_fill = FILES_COLOR;
                visuals.selection.stroke = active_border;

                let mut zoom = ui.ctx().zoom_factor();
                let prev_zoom = zoom;

                toggle_button(ui, show_advanced, "⚙ Avanzada");
                toggle_button(ui, show_debug, "🛠 Debug");
                
                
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
                }

            });
        });
    });
}


/// ------------------------------------------------------------------------------
///                         Selectors
/// ------------------------------------------------------------------------------


pub fn case_directory_selector(ui: &mut Ui, app: &mut MyApp) {
    ui.label(RichText::new("Carpeta de Caso Actual:").strong().size(16.0));
    
    let mut directory_string = app.current_case_directory.display().to_string();
    let font_id = egui::TextStyle::Body.resolve(ui.style());
            
    let path_width = ui.fonts_mut(|font| {
        font.layout_no_wrap(directory_string.clone(), font_id, egui::Color32::WHITE).size().x
    });
        
    let path_button_width = 80.0;
    let spacing = ui.spacing().item_spacing.x;
    
    let max_text_width = (ui.available_width() - path_button_width - spacing - 40.0).max(100.0);
    let text_width = (path_width + 30.0).clamp(100.0, max_text_width);
            
    ui.horizontal(|ui| {
        ui.add_sized([text_width, 28.0], egui::TextEdit::singleline(&mut directory_string).interactive(false));
        
        if ui.add_sized([path_button_width, 28.0], egui::Button::new("Cambiar")).clicked() {
            if let Some(folder) = rfd::FileDialog::new()
                .set_title("Especificar Carpeta de Caso")
                .set_directory(&app.current_case_directory)
                .pick_folder() {
                    if MyApp::path_does_not_contain_spaces(&folder) {
                        app.try_to_update_current_case_directory(folder);
                    } else {
                        app.set_status(StatusMessage::Error("La ruta de la carpeta de caso no puede contener espacios en blanco".to_string()));
                    }
            }
        }
    });
}


pub fn stl_selector(ui: &mut Ui, path_stl: &mut String, is_enabled: bool) -> bool {
    let mut changed = false;
    let stl_text = RichText::new("Seleccionar STL")
        .size(16.0)
        .color(Color32::WHITE)
        .strong();
    
    ui.horizontal(|ui| {
        let stl_button = Button::new(stl_text).fill(FILES_COLOR);
        
        if ui.add_enabled(is_enabled, stl_button).clicked() 
            && let Some(ruta) = FileDialog::new().add_filter("STL", &["stl"]).pick_file()
        {
            *path_stl = ruta.display().to_string();
            changed = true;
        }
        
        ui.label(if path_stl.is_empty() {
            "Ningún archivo seleccionado"
        } else {
            path_stl.as_str()
        });
    });
    changed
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
    add_filtered_field(ui, &mut parameters.first_layer_str, "0.00001", Filter::Float);
    add_filtered_field(ui, &mut parameters.reynolds_str, "1e6", Filter::Float);
    add_filtered_field(ui, &mut parameters.characteristic_length_str, "1.0", Filter::Float);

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
    add_filtered_field(ui, &mut parameters.thickness_value_str, "0.00005", Filter::Float);
    add_filtered_field(ui, &mut parameters.expansion_ratio_str, "1.2", Filter::Float);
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

/// ------------------------------------------------------------------------------
///                         Buttons
/// ------------------------------------------------------------------------------ 

pub fn is_case_generation_button_pressed(ui: &mut Ui, is_processing: bool, can_generate: bool) -> bool {
    let disabled_reason = get_disabled_reason_for_generation_button(is_processing, can_generate);
    
    let generate_button = Button::new("📝  Generar Caso")
        .fill(FILES_COLOR);

    let mut response = ui.add_enabled(disabled_reason.is_none(), generate_button);
    
    if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }

    response.clicked()
}

pub fn is_mesh_button_pressed(ui: &mut Ui, is_processing: bool, is_case_ready: bool) -> bool {
    let disabled_reason = get_disabled_reason_for_mesh_and_save_as_button(is_processing, is_case_ready);

    let mesh_button = Button::new("▶  Ejecutar Mallado")
        .fill(EXECUTE_COLOR);
    
    let mut response = ui.add_enabled(disabled_reason.is_none(), mesh_button);

    if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }

    response.clicked()
}

pub fn is_paraview_button_pressed(ui: &mut Ui) -> bool {
    let paraview_button = Button::new("👁  Abrir ParaView").fill(CHANGE_COLOR);
    
    ui.add(paraview_button).clicked()
}

pub fn is_batch_button_pressed(ui: &mut egui::Ui, is_enabled: bool) -> Option<PathBuf> {
    let queue_mesh_button = egui::Button::new("▶  Mallar en Cola").fill(EXECUTE_COLOR);
    
    let response = ui.add_enabled(is_enabled, queue_mesh_button)
        .on_hover_text(
        "Selecciona una carpeta cuyas subcarpetas sean casos de OpenFOAM ya configurados. \
         Se mallará cada una.")
        .on_disabled_hover_text(
        "El programa se encuentra procesando, aguarde un momento."
        );

    if response.clicked() {
        return rfd::FileDialog::new().pick_folder();
    }
    
    None
}

pub fn is_base_directory_button_pressed(ui: &mut egui::Ui, is_in_base_directory: bool) -> bool {
    let base_directory_button = egui::Button::new("🏠  Directorio Base").fill(FILES_COLOR);

    let response = ui
        .add_enabled(!is_in_base_directory, base_directory_button)
        .on_hover_text(
        "Ir al directorio de trabajo especificado, en el caso por defecto (case_openfoam)",
        )
        .on_disabled_hover_text(
        "Ya se encuentra en el directorio base."
        );

    response.clicked()
}

pub fn is_save_as_button_pressed(ui: &mut egui::Ui, workspace_directory: PathBuf, case_name: String, is_processing: bool, is_case_ready: bool) -> Option<PathBuf> {
    let disabled_reason = get_disabled_reason_for_mesh_and_save_as_button(is_processing, is_case_ready);
    
    let save_as_button = egui::Button::new("📂  Guardar Como").fill(CHANGE_COLOR);
    
    let mut response = ui.add_enabled(disabled_reason.is_none(), save_as_button);

    if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }

    if response.clicked() {
        return rfd::FileDialog::new()
            .set_directory(workspace_directory)
            .set_title("Guardar Carpeta de Caso Como")
            .set_file_name(case_name)
            .save_file()
    }
    
    None
}

pub fn continue_button(ui: &mut egui::Ui, app: &mut MyApp) {
        let continue_button = egui::Button::new("Continuar con esta carpeta")
            .min_size(egui::vec2(230.0, 36.0))
            .fill(FILES_COLOR);
    
        if ui.add(continue_button).clicked() {
            if std::fs::create_dir_all(&app.recommended_path).is_ok() 
            {
                app.try_to_update_workspace_directory(app.recommended_path.clone());
                app.try_to_update_current_case_directory(app.recommended_path.join("case_openfoam"));
                
                app.is_case_ready = MyApp::case_generated(&app.current_case_directory);

                app.is_in_setup = false;
            }
        }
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
            
            app.advanced.has_changes |= add_cores_row(ui, &mut app.advanced.form, app.advanced.max_cores);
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
    add_label_with_text(ui, "Entorno de OpenFOAM:", Some("Carpeta donde se encuentra instalado OpenFOAM V14."));
            
    ui.horizontal(|ui| {
        let text = app.configuration.get_openfoam_environment().display().to_string();
        
        ui.label(text);
        if ui.button("Cambiar").clicked() {
            match FileDialog::new().pick_file() {
                Some(directory) => {
                    app.try_to_update_openfoam_environment(directory);
                },
                None => {},
            }
        }
    });
    
    ui.end_row();
}

fn add_workspace_selector_to_advanced_panel(ui: &mut egui::Ui, app: &mut MyApp) {
    add_label_with_text(ui, "Directorio base:", Some("Carpeta donde se crea 'case_openfoam'."));
    
    ui.horizontal(|ui| {
        let text = app.configuration.get_workspace_directory().display().to_string();
        
        ui.label(text);
        if ui.button("Cambiar").clicked() {
            match FileDialog::new().pick_folder() {
                Some(directory) => {
                    if MyApp::path_does_not_contain_spaces(&directory) {
                        app.try_to_update_workspace_directory(directory);
                    } else {
                        app.set_status(StatusMessage::Error("La ruta del directorio base no puede contener espacios en blanco".to_string()));
                    }
                    
                },
                None => {},
            }
        }
    });
    
    ui.end_row();
}

fn add_save_advanced_settings_button(
    ui: &mut Ui, 
    advanced_settings: &mut AdvancedSettings,
    grid_width: f32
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

            if ui.add_enabled(advanced_settings.has_changes, save_button).clicked() {
                Some(advanced_settings.save())
            } else {
                None
            }
        })
        .inner
    })
    .inner
}

fn add_cores_row(ui: &mut egui::Ui, form: &mut AdvancedForm, max_cores: usize) -> bool{
    add_advanced_parameter_row(
        ui,
        "Procesadores:",
        Some(&format!(
            "Procesadores para el mallado (máximo {max_cores} físicos). \
             Con 1 se ejecuta snappyHexMesh en serie, sin decomposePar."
        )),
        |ui| {
            ui.add(egui::Slider::new(&mut form.cores, 1..=max_cores)).changed()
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
        ui.checkbox(&mut form.high_quality_mesh, "Activar").changed()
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