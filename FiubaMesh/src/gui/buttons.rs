use egui::{Button, RichText, Ui, Color32};
use rfd::FileDialog;
use std::path::PathBuf;

const EXECUTE_COLOR: Color32 = egui::Color32::from_rgb(10, 120, 90);
pub const FILES_COLOR: Color32 = egui::Color32::from_rgb(10, 70, 170);
const CHANGE_COLOR: Color32 = egui::Color32::from_rgb(60, 60, 60);

// Sets the style used for heading buttons.
pub fn set_heading_buttons_style(ui: &mut Ui) {
    let subtle_border = egui::Stroke::new(1.0, Color32::GRAY);
    let active_border = egui::Stroke::new(1.0, Color32::WHITE);
    let visuals = ui.visuals_mut();

    visuals.widgets.inactive.weak_bg_fill = Color32::BLACK;
    visuals.widgets.inactive.bg_fill = Color32::BLACK;
    visuals.widgets.inactive.bg_stroke = subtle_border;
    visuals.widgets.inactive.expansion = 0.0;

    visuals.widgets.hovered.weak_bg_fill = Color32::from_gray(45);
    visuals.widgets.hovered.bg_fill = Color32::from_gray(45);
    visuals.widgets.hovered.bg_stroke = active_border;
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_stroke = active_border;
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.weak_bg_fill = FILES_COLOR;
    visuals.widgets.open.bg_fill = FILES_COLOR;
    visuals.widgets.open.bg_stroke = active_border;
    visuals.widgets.open.fg_stroke = active_border;
    visuals.widgets.open.expansion = 0.0;

    visuals.selection.bg_fill = FILES_COLOR;
    visuals.selection.stroke = active_border;
}

// Shows the advanced settings button and returns true if pressed.
pub fn is_advanced_settings_button_pressed(ui: &mut Ui, show_advanced: bool) -> bool {
    let button = egui::Button::new("⚙ Avanzada").selected(show_advanced);
    
    ui.add(button)
    .on_hover_text(
    "Abrir la configuración avanzada del programa.")
    .clicked()
}

// Shows the diagnosis button and returns true if pressed.
pub fn is_debug_button_pressed(ui: &mut Ui, show_debug: bool) -> bool {
    let button = egui::Button::new("🛠 Diagnóstico").selected(show_debug);
    
    ui.add(button)
    .on_hover_text(
    "Abrir la consola informativa del programa.")
    .clicked()
}

// Shows the zoom button and returns the selected zoom if pressed.
pub fn get_selected_number_from_zoom_button(ui: &mut Ui) -> Option<f32> {
    let mut zoom = ui.ctx().zoom_factor();
    let prev_zoom = zoom;
    egui::ComboBox::from_id_salt("zoom_selector")
        .selected_text(format!("🔍 {:.0}%", zoom * 100.0))
        .width(80.0)
        .show_ui(ui, |ui| {
            for percent in [60, 65, 70, 75, 80, 85, 90, 100] {
                let factor = percent as f32 / 100.0;
                ui.selectable_value(&mut zoom, factor, format!("{percent}%"));
            }
        })
        .response
        .on_hover_text(
            "Modificar el zoom del programa.\nEquivalente a 'ctrl +' o 'ctrl -'");

    if (zoom - prev_zoom).abs() > f32::EPSILON {
        ui.ctx().set_zoom_factor(zoom);
        return Some(zoom);
    }

    None
}

// Shows the button to select an STL path and returns the path if any is chosen.
pub fn get_selected_path_from_stl_button(ui: &mut Ui, path_stl: &mut String, is_enabled: bool) -> Option<String> {
    let stl_text = RichText::new("Seleccionar STL")
        .size(16.0)
        .color(Color32::WHITE)
        .strong();
        
    let mut stl_file = None;

    ui.horizontal(|ui| {
        let stl_button = Button::new(stl_text).fill(FILES_COLOR);

        if ui.add_enabled(is_enabled, stl_button).clicked()
            && let Some(ruta) = FileDialog::new().add_filter("STL", &["stl"]).pick_file()
        {
            stl_file = Some(ruta.display().to_string());
        }

        ui.label(if path_stl.is_empty() {
            "Ningún archivo seleccionado"
        } else {
            path_stl.as_str()
        });
    });
    
    stl_file
}

// Shows the button to generate an OpenFOAM case and returns true if pressed.
pub fn is_case_generation_button_pressed(
    ui: &mut Ui,
    is_processing: bool,
    can_generate: bool,
) -> bool {
    let disabled_reason = get_disabled_reason_for_generation_button(is_processing, can_generate);

    let generate_button = Button::new("📝  Generar Caso").fill(FILES_COLOR);

    let mut response = ui.add_enabled(disabled_reason.is_none(), generate_button)
                        .on_hover_text(
                        "Generar los directorios 'system' y 'constant' con los archivos necesarios para mallar /
                        en la carpeta de caso actual.");

    if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }

    response.clicked()
}

// Returns the reason for wich the case generation button was disabled.
fn get_disabled_reason_for_generation_button(
    is_processing: bool,
    can_generate: bool,
) -> Option<String> {
    if is_processing {
        return Some("El programa se encuentra procesando, aguarde un momento.".to_string());
    } else if !can_generate {
        return Some(
            "Es necesario seleccionar un STL válido y esperar a que finalice de analizarse."
                .to_string(),
        );
    }

    None
}

// Shows the mesh button and retuns true if pressed.
pub fn is_mesh_button_pressed(ui: &mut Ui, is_processing: bool, is_case_ready: bool) -> bool {
    let disabled_reason =
        get_disabled_reason_for_mesh_and_save_as_button(is_processing, is_case_ready);

    let mesh_button = Button::new("▶  Ejecutar Mallado").fill(EXECUTE_COLOR);

    let mut response = ui.add_enabled(disabled_reason.is_none(), mesh_button)
                        .on_hover_text(
                        "Ejecutar el mallado en función de los archivos presentes en la carpeta de caso actual.");

    if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }

    response.clicked()
}

// Shows the save as button and retuns a path if selected.
pub fn get_selected_path_from_save_as_button(
    ui: &mut egui::Ui,
    workspace_directory: PathBuf,
    case_name: String,
    is_processing: bool,
    is_case_ready: bool,
) -> Option<PathBuf> {
    let disabled_reason =
        get_disabled_reason_for_mesh_and_save_as_button(is_processing, is_case_ready);

    let save_as_button = egui::Button::new("📂  Guardar Como").fill(CHANGE_COLOR);

    let mut response = ui.add_enabled(disabled_reason.is_none(), save_as_button)
                        .on_hover_text(
                        "Mover la carpeta de caso a otro lugar y/o renombrarla");

    if let Some(reason) = disabled_reason {
        response = response.on_disabled_hover_text(reason);
    }

    if response.clicked() {
        return rfd::FileDialog::new()
            .set_directory(workspace_directory)
            .set_title("Guardar Carpeta de Caso Como")
            .set_file_name(case_name)
            .save_file();
    }

    None
}

// Returns the reason for wich the mesh / save_as button was disabled.
fn get_disabled_reason_for_mesh_and_save_as_button(
    is_processing: bool,
    is_case_ready: bool,
) -> Option<String> {
    if is_processing {
        return Some("El programa se encuentra procesando, aguarde un momento.".to_string());
    } else if !is_case_ready {
        return Some(
            "No se encontró la configuración. Primero generá los archivos de configuración."
                .to_string(),
        );
    }

    None
}

// Shows the open paraview button and returns true if pressed.
pub fn is_paraview_button_pressed(ui: &mut Ui) -> bool {
    let paraview_button = Button::new("👁  Abrir ParaView").fill(CHANGE_COLOR);

    ui.add(paraview_button)
        .on_hover_text(
        "Abrir paraview sobre la malla actual (en caso de haberla)")
        .clicked()
}

// Shows the batch mesh button and returns a path if selected.
pub fn get_selected_path_from_batch_button(ui: &mut egui::Ui, is_enabled: bool) -> Option<PathBuf> {
    let queue_mesh_button = egui::Button::new("▶  Mallar en Cola").fill(EXECUTE_COLOR);

    let response = ui
        .add_enabled(is_enabled, queue_mesh_button)
        .on_hover_text(
            "Selecciona una carpeta cuyas subcarpetas sean casos de OpenFOAM ya configurados. \
         Se mallará cada una.",
        )
        .on_disabled_hover_text("El programa se encuentra procesando, aguarde un momento.");

    if response.clicked() {
        return rfd::FileDialog::new().pick_folder();
    }

    None
}

// Shows the base directory button and returns true if pressed.
pub fn is_base_directory_button_pressed(ui: &mut egui::Ui, is_in_base_directory: bool) -> bool {
    let base_directory_button = egui::Button::new("🏠  Directorio Base").fill(FILES_COLOR);

    let response = ui
        .add_enabled(!is_in_base_directory, base_directory_button)
        .on_hover_text(
        "Abrir un caso en el directorio de trabajo elegido. El nombre por defecto será 'case_openfoam'.")
        .on_disabled_hover_text("Ya se encuentra en el directorio base.");

    response.clicked()
}

// Shows the change path button and returns a path if selected.
pub fn get_selected_path_from_change_button(
    ui: &mut egui::Ui,
    path_button_width: f32,
    workspace: PathBuf,
) -> Option<PathBuf> {
    if ui
        .add_sized([path_button_width, 28.0], egui::Button::new("Cambiar"))
        .clicked()
    {
        return rfd::FileDialog::new()
            .set_title("Especificar Carpeta de Caso")
            .set_directory(&workspace)
            .pick_folder();
    }

    None
}

// Shows the continue button and returns true if pressed.
pub fn is_continue_button_pressed(ui: &mut egui::Ui) -> bool {
    let continue_button = egui::Button::new("Continuar con esta carpeta")
        .min_size(egui::vec2(230.0, 36.0))
        .fill(FILES_COLOR);

    ui.add(continue_button).clicked()
}
