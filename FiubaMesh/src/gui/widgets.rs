use eframe::egui;
use rfd::FileDialog;
use std::path::PathBuf;
use egui::{Color32, RichText, os::OperatingSystem};

#[derive(PartialEq, Clone)]
pub enum Thickness {
    Inicial,
    Final,
}

#[derive(PartialEq, Clone, Copy)]
pub enum ParamMode {
    Manual,
    SemiAutomatic,
}

pub struct Parameters {
    pub mode: ParamMode,
    pub thickness: Thickness,
    pub thickness_value: f64,
    pub thickness_value_str: String,
    pub expansion_ratio: f64,
    pub expansion_ratio_str: String,
    pub n_layers: usize,
    pub n_layers_str: String,
    pub first_layer: f64,
    pub first_layer_str: String,
    pub reynolds: f64,
    pub reynolds_str: String,
    pub characteristic_length: f64,
    pub characteristic_length_str: String,
    pub tbl_coverage: Option<f64>,
    pub tbl_coverage_str: String,
}
pub struct AdvancedSettings {
    pub cores: usize,
    pub max_cores: usize,
    pub max_cells_str: String,
    pub max_cells: Option<usize>,
    pub domain_min_str: [String; 3],
    pub domain_max_str: [String; 3],
    pub domain_min: Option<[f64; 3]>,
    pub domain_max: Option<[f64; 3]>,
    pub high_quality_mesh: bool,
    pub min_cells_axis_str: String,
    pub min_cells_axis: Option<usize>,
    pub base_cell_size_str: String,
    pub base_cell_size: Option<f64>,
    pub refined_cell_size_str: String,
    pub refined_cell_size: Option<f64>,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            mode: ParamMode::Manual,
            thickness: Thickness::Inicial,
            thickness_value: 0.00005,
            thickness_value_str: String::new(),
            expansion_ratio: 1.2,
            expansion_ratio_str: String::new(),
            n_layers: 8,
            n_layers_str: String::new(),
            first_layer: 0.00001,
            first_layer_str: String::new(),
            reynolds: 1.0e6,
            reynolds_str: String::new(),
            characteristic_length: 1.0,
            characteristic_length_str: String::new(),
            tbl_coverage: None,
            tbl_coverage_str: String::new(),
        }
    }
}
impl Default for AdvancedSettings {
    fn default() -> Self {
        let max_cores = num_cpus::get_physical().max(1);
        Self {
            cores: max_cores,
            max_cores,
            max_cells_str: String::new(),
            max_cells: None,
            domain_min_str: Default::default(),
            domain_min: None,
            domain_max_str: Default::default(),
            domain_max: None,
            high_quality_mesh: true,
            min_cells_axis_str: String::new(),
            min_cells_axis: None,
            base_cell_size_str: String::new(),
            base_cell_size: None,
            refined_cell_size_str: String::new(),
            refined_cell_size: None,
        }
    }
}
pub enum Action {
    Generate,
    Mesh,
    OpenParaview,
}
pub fn title(ui: &mut egui::Ui, show_debug: &mut bool, show_advanced: &mut bool) {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new("Configuración del Mallado OpenFOAM")
                .heading()
                .color(egui::Color32::from_rgb(255, 255, 255)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.toggle_value(show_debug, "🛠Debug");
            ui.toggle_value(show_advanced, "⚙ Avanzada");
        });
    });
}
pub fn stl_selector(ui: &mut egui::Ui, path_stl: &mut String) {
    let stl_text = egui::RichText::new("Seleccionar STL...")
        .size(18.0)
        .color(egui::Color32::WHITE)
        .strong();
    ui.horizontal(|ui| {
        let stl_button = egui::Button::new(stl_text).fill(egui::Color32::from_rgb(43, 111, 185));
        if ui.add(stl_button).clicked()
            && let Some(ruta) = FileDialog::new().add_filter("STL", &["stl"]).pick_file() {
                *path_stl = ruta.display().to_string();
            }
        ui.label(if path_stl.is_empty() {
            "Ningún archivo seleccionado"
        } else {
            path_stl.as_str()
        });
    });
}

pub fn selector_mode(ui: &mut egui::Ui, mode: &mut ParamMode) {
    ui.label(
        egui::RichText::new("Tipo de parámetros:")
            .strong()
            .size(16.0),
    );
    egui::Frame::group(ui.style())
        .corner_radius(egui::CornerRadius::same(5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(mode, ParamMode::Manual, "Modo manual");
                ui.selectable_value(mode, ParamMode::SemiAutomatic, "Modo semi automático");
            });
        });
}

pub fn selector_thickness(ui: &mut egui::Ui, thicktype: &mut Thickness) {
    ui.label(
        egui::RichText::new("Definir espesor de capa límite por:")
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

pub fn panel_parameters(ui: &mut egui::Ui, p: &mut Parameters) {
    match p.mode {
        ParamMode::Manual => panel_automatic(ui, p),
        ParamMode::SemiAutomatic => panel_reynolds(ui, p),
    }
}

fn panel_reynolds(ui: &mut egui::Ui, p: &mut Parameters) {
    ui.label(egui::RichText::new("Parámetros").strong().size(16.0));
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .show(ui, |ui| {
            ui.add_space(5.0);

            egui::Grid::new("Reynolds_grid")
                .num_columns(3)
                .spacing([25.0, 8.0])
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Espesor primera capa(m):").color(egui::Color32::WHITE),
                    )
                    .on_hover_text("Ingresar en METROS. Ej: 0.00001 equivale a 0.01 mm");
                    ui.label(
                        egui::RichText::new("Número de Reynolds:").color(egui::Color32::WHITE),
                    )
                    .on_hover_text("Admite notación científica. Ej: 1e6");
                    ui.label(
                        egui::RichText::new("Longitud característica(m):")
                            .color(egui::Color32::WHITE),
                    );
                    ui.label(
                        egui::RichText::new("Cobertura de capa turbulenta:")
                            .color(egui::Color32::WHITE),
                    );
                    ui.end_row();

                    ui.add(
                        egui::TextEdit::singleline(&mut p.first_layer_str)
                            .hint_text("0.00001")
                            .desired_width(100.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut p.reynolds_str)
                            .hint_text("1e6")
                            .desired_width(100.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut p.characteristic_length_str)
                            .hint_text("1.0")
                            .desired_width(100.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut p.tbl_coverage_str)
                            .hint_text("1.0")
                            .desired_width(100.0),
                    );
                    ui.end_row();
                });

            p.first_layer_str.retain(|c| c.is_ascii_digit() || c == '.');
            if let Ok(valor) = p.first_layer_str.parse::<f64>() {
                p.first_layer = valor;
            }

            p.reynolds_str
                .retain(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'));
            if let Ok(valor) = p.reynolds_str.parse::<f64>() {
                p.reynolds = valor;
            }

            p.characteristic_length_str.retain(|c| c.is_ascii_digit() || c == '.');
            if let Ok(valor) = p.characteristic_length_str.parse::<f64>() {
                p.characteristic_length = valor;
            }

            p.tbl_coverage_str.retain(|c| c.is_ascii_digit() || c == '.');
            p.tbl_coverage = p.tbl_coverage_str.parse::<f64>().ok();
        });
}

pub fn panel_automatic(ui: &mut egui::Ui, p: &mut Parameters) {
    ui.label(egui::RichText::new("Parámetros").strong().size(16.0));
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .show(ui, |ui| {
            ui.add_space(5.0);

            egui::Grid::new("Parameters_grid")
                .num_columns(3)
                .spacing([25.0, 8.0])
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Valor del espesor(m):").color(egui::Color32::WHITE),
                    )
                    .on_hover_text("Ingresar en METROS. Ej: 0.00005 equivale a 0.05 mm");
                    ui.label(egui::RichText::new("Expansion ratio:").color(egui::Color32::WHITE));
                    ui.label(egui::RichText::new("Número de capas:").color(egui::Color32::WHITE));
                    ui.end_row();

                    ui.add(
                        egui::TextEdit::singleline(&mut p.thickness_value_str)
                            .hint_text("0.00005")
                            .desired_width(100.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut p.expansion_ratio_str)
                            .hint_text("1.2")
                            .desired_width(100.0),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut p.n_layers_str)
                            .hint_text("8")
                            .desired_width(100.0),
                    );
                    ui.end_row();
                });

            p.thickness_value_str.retain(|c| c.is_numeric() || c == '.');
            if let Ok(valor) = p.thickness_value_str.parse::<f64>() {
                p.thickness_value = valor; // metros, sin conversión
            }

            p.expansion_ratio_str.retain(|c| c.is_numeric() || c == '.');
            if let Ok(valor) = p.expansion_ratio_str.parse::<f64>() {
                p.expansion_ratio = valor;
            }

            p.n_layers_str.retain(|c| c.is_numeric());
            if let Ok(valor) = p.n_layers_str.parse::<usize>() {
                p.n_layers = valor;
            }
        });
}
pub fn buttons_action(ui: &mut egui::Ui, is_busy: bool, case_ready: bool) -> Option<Action> {
    let mut action = None;

    ui.horizontal(|ui| {
        let button_generate = egui::Button::new("▶ Generar Archivos de Configuración y Mesh")
            .min_size(egui::vec2(250.0, 30.0))
            .fill(egui::Color32::from_rgb(43, 111, 185));
        if ui.add_enabled(!is_busy, button_generate).clicked() {
            action = Some(Action::Generate);
        }

        ui.add_space(15.0);

        let button_mesh =
            egui::Button::new("▶ Ejecutar Mallado").fill(egui::Color32::from_rgb(43, 151, 115));
        if ui
            .add_enabled(case_ready, button_mesh)
            .on_disabled_hover_text(
                "⚠️ No se encontró la configuración. Primero generá los archivos de configuración.",
            )
            .clicked()
        {
            action = Some(Action::Mesh);
        }

        let button_paraview =
            egui::Button::new("👁 Abrir ParaView").fill(egui::Color32::from_rgb(60, 60, 60));
        if ui.add_enabled(!is_busy, button_paraview).clicked() {
            action = Some(Action::OpenParaview);
        }
    });

    action
}
pub fn batch_button(ui: &mut egui::Ui) -> Option<PathBuf> {
    let button = egui::Button::new("📂 Mallar en Cola").fill(egui::Color32::from_rgb(43, 151, 115));
    let response = ui.add(button).on_hover_text(
        "Selecciona una carpeta cuyas subcarpetas sean casos de OpenFOAM ya configurados. \
         Se mallará cada una.",
    );

    if response.clicked() {
        return rfd::FileDialog::new().pick_folder();
    }
    None
}

pub fn domain_bounds(a: &mut AdvancedSettings) -> Result<(), String> {
    a.domain_min = None;
    a.domain_max = None;
    if a.domain_min_str
        .iter()
        .chain(a.domain_max_str.iter())
        .all(|s| s.trim().is_empty())
    {
        return Ok(());
    }

    let parse = |strs: &[String; 3]| -> Result<[f64; 3], String> {
        let mut out = [0.0; 3];
        for (i, s) in strs.iter().enumerate() {
            out[i] = s
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| {
                    "Completá las seis coordenadas del dominio (o dejalas todas vacías)".to_string()
                })?;
        }
        Ok(out)
    };

    let min = parse(&a.domain_min_str)?;
    let max = parse(&a.domain_max_str)?;
    if (0..3).any(|i| min[i] >= max[i]) {
        return Err(
            "Cada coordenada del punto mínimo debe ser menor que la del máximo".to_string(),
        );
    }
    a.domain_min = Some(min);
    a.domain_max = Some(max);
    Ok(())
}


fn row_label(ui: &mut egui::Ui, text: &str, hover: Option<&str>) {
    let resp = ui.label(RichText::new(text).color(Color32::WHITE));
    if let Some(h) = hover {
        resp.on_hover_text(h);
    }
}

fn row(
    ui: &mut egui::Ui,
    label: &str,
    hover: Option<&str>,
    add_widget: impl FnOnce(&mut egui::Ui),
) {
    row_label(ui, label, hover);
    add_widget(ui);
    ui.end_row();
}

fn text_field(ui: &mut egui::Ui, value: &mut String, hint: &str, width: f32) {
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(width),
    );
}

fn xyz_fields(ui: &mut egui::Ui, values: &mut [String; 3]) {
    ui.horizontal(|ui| {
        for (axis, s) in ["x", "y", "z"].into_iter().zip(values.iter_mut()) {
            text_field(ui, s, axis, 110.0);
        }
    });
}

fn keep_digits(s: &mut String) {
    s.retain(|c| c.is_ascii_digit());
}

fn keep_float_chars(s: &mut String) {
    s.retain(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'));
}

fn parse_usize(s: &str) -> Option<usize> {
    s.parse::<usize>().ok().filter(|&v| v > 0)
}

fn parse_positive_f64(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0)
}

fn sync_advanced(a: &mut AdvancedSettings) {
    keep_digits(&mut a.max_cells_str);
    a.max_cells = parse_usize(&a.max_cells_str);

    keep_digits(&mut a.min_cells_axis_str);
    a.min_cells_axis = parse_usize(&a.min_cells_axis_str);

    for s in a.domain_min_str.iter_mut().chain(a.domain_max_str.iter_mut()) {
        keep_float_chars(s);
    }

    keep_float_chars(&mut a.base_cell_size_str);
    a.base_cell_size = parse_positive_f64(&a.base_cell_size_str);

    keep_float_chars(&mut a.refined_cell_size_str);
    a.refined_cell_size = parse_positive_f64(&a.refined_cell_size_str);
}

pub fn advanced_panel(ui: &mut egui::Ui, a: &mut AdvancedSettings) {
    egui::Grid::new("advanced_grid")
        .num_columns(2)
        .spacing([25.0, 8.0])
        .show(ui, |ui| {
            let max_cores = a.max_cores;
            row(
                ui,
                "Procesadores:",
                Some(&format!(
                    "Procesadores para el mallado (máximo {max_cores} físicos). \
                     Con 1 se ejecuta snappyHexMesh en serie, sin decomposePar."
                )),
                |ui| {
                    ui.add(egui::Slider::new(&mut a.cores, 1..=max_cores));
                },
            );

            row(
                ui,
                "Máximo de celdas:",
                Some("Tope de celdas del refinamiento (maxGlobalCells). Vacío = valor automático."),
                |ui| text_field(ui, &mut a.max_cells_str, "automático", 100.0),
            );

            row(
                ui,
                "Dominio, punto mínimo (m):",
                Some(
                    "Esquina mínima (x, y, z) del dominio. Dejá los seis campos \
                     del dominio vacíos para usar el dominio automático.",
                ),
                |ui| xyz_fields(ui, &mut a.domain_min_str),
            );

            row(
                ui,
                "Dominio, punto máximo (m):",
                Some("Esquina máxima (x, y, z) del dominio."),
                |ui| xyz_fields(ui, &mut a.domain_max_str),
            );

            row(ui, "Malla de alta definición:", None, |ui| {
                ui.checkbox(&mut a.high_quality_mesh, "Activar");
            });

            row(
                ui,
                "Mínimo celdas por eje:",
                Some("Cantidad mínima de celdas de la malla base en CADA eje de la bounding box."),
                |ui| text_field(ui, &mut a.min_cells_axis_str, "automático", 100.0),
            );

            row(
                ui,
                "Tamaño de celda base (m):",
                Some("Tamaño de las celdas de la malla base."),
                |ui| text_field(ui, &mut a.base_cell_size_str, "automático", 100.0),
            );

            row(
                ui,
                "Tamaño de celda refinada (m):",
                Some("Tamaño de las celdas en la superficie, al máximo nivel de refinamiento."),
                |ui| text_field(ui, &mut a.refined_cell_size_str, "automático", 100.0),
            );
        });

    if let Err(e) = domain_bounds(a) {
        ui.label(RichText::new(format!("⚠ {e}")).color(Color32::LIGHT_RED));
    }

    sync_advanced(a);
}