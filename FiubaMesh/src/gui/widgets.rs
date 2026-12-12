use std::path::PathBuf;
use egui::Context;
use crate::gui::buttons;
use crate::gui::parameters::{ParamMode, Thickness};
use eframe::egui;
use egui::{Color32, RichText, TextEdit, Ui};


#[derive(Clone, Copy)]
pub enum Filter {
    Digits,
    Float,
}

pub fn add_label_with_text(ui: &mut Ui, text: &str, hover: Option<&str>) {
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

pub fn add_filtered_field(ui: &mut Ui, text: &mut String, hint: &str, filter: Filter) -> bool {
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
            for percent in [60, 65, 70, 75, 80, 85, 90, 100] {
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

pub fn case_directory_selector(ui: &mut Ui, current_case_directory: PathBuf) -> Option<PathBuf> {
    ui.label(RichText::new("Carpeta de Caso Actual:").strong().size(16.0));

    let mut directory_string = current_case_directory.display().to_string();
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

    let mut folder = None;

    ui.horizontal(|ui| {
        ui.add_sized(
            [text_width, 28.0],
            egui::TextEdit::singleline(&mut directory_string).interactive(false),
        );

        if ui
            .add_sized([path_button_width, 28.0], egui::Button::new("Cambiar"))
            .clicked()
        {
            folder = rfd::FileDialog::new()
                .set_title("Especificar Carpeta de Caso")
                .set_directory(&current_case_directory)
                .pick_folder();
        }
    });
    
    return folder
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

pub fn is_toast_dismissed(text: String, color: Color32, context: &Context) -> bool {
    let mut clicked = false;
    
    egui::Area::new(egui::Id::unique("toast"))
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(15.0, -15.0))
        .order(egui::Order::Foreground)
        .show(context, |ui| {
            egui::Frame::NONE
                .fill(color)
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_max_width(350.0);
                    ui.horizontal_top(|ui| {
                        ui.label(egui::RichText::new(&text).color(Color32::WHITE));
                        ui.add_space(6.0);
                        
                        let close =
                            egui::Button::new(egui::RichText::new("✕").color(Color32::WHITE))
                                .frame(false);
                        if ui.add(close).clicked() {
                            clicked = true;
                        }
                    });
                });
        });
    
    clicked
}