
use crate::gui::widgets;
use crate::gui::widgets::Filter;
use crate::gui::parameters::Parameters;
use crate::gui::parameters::ParamMode;
use egui::{RichText, Ui};

// Shows either the manual or semi-automatic parameters panel based on the current mode.
pub fn panel_parameters(ui: &mut egui::Ui, parameters: &mut Parameters) {
    match parameters.mode {
        ParamMode::Manual => panel_manual(ui, parameters),
        ParamMode::SemiAutomatic => panel_semiautomatic(ui, parameters),
    }
}

// Shows the manual parameters panel and stores the inputs from the user.
fn panel_manual(ui: &mut Ui, parameters: &mut Parameters) {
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

// Shows the label specifiers for the manual parameters.
fn manual_labels(ui: &mut Ui) {
    widgets::add_label_with_text(
        ui,
        "Valor del espesor(m):",
        Some("Ingresar en METROS. Ej: 0.00005 equivale a 0.05 mm"),
    );
    widgets::add_label_with_text(ui, "Ratio de expansión:", None);
    widgets::add_label_with_text(ui, "Número de capas:", None);
    ui.end_row();
}

// Adds the fields for the manual parameters and stores the values from the user inputs.
fn manual_inputs(ui: &mut Ui, parameters: &mut Parameters) {
    widgets::add_filtered_field(
        ui,
        &mut parameters.thickness_value_str,
        "0.00005",
        Filter::Float,
    );
    widgets::add_filtered_field(
        ui,
        &mut parameters.expansion_ratio_str,
        "1.2",
        Filter::Float,
    );
    widgets::add_filtered_field(ui, &mut parameters.n_layers_str, "8", Filter::Digits);
    ui.end_row();
}

// Shows the semi-automatic parameters panel and stores the inputs from the user.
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

// Shows the label specifiers for the semi-automatic parameters.
fn semiautomatic_labels(ui: &mut Ui) {
    widgets::add_label_with_text(
        ui,
        "Espesor primera capa(m):",
        Some("Ingresar en METROS. Ej: 0.00001 equivale a 0.01 mm"),
    );

    widgets::add_label_with_text(
        ui,
        "Número de Reynolds:",
        Some("Admite notación científica(1e6)."),
    );
    widgets::add_label_with_text(
        ui,
        "Longitud característica(m):",
        Some("Ingresar en Metros. Ej: 0.00001 equivale a 0.01 mm"),
    );
    ui.end_row();
}

// Adds the fields for the semi-automatic parameters and stores the values from the user inputs.
fn semiautomatic_inputs(ui: &mut Ui, parameters: &mut Parameters) {
    widgets::add_filtered_field(
        ui,
        &mut parameters.first_layer_str,
        "0.00001",
        Filter::Float,
    );
    widgets::add_filtered_field(ui, &mut parameters.reynolds_str, "1e6", Filter::Float);
    widgets::add_filtered_field(
        ui,
        &mut parameters.characteristic_length_str,
        "1.0",
        Filter::Float,
    );

    ui.end_row();
}