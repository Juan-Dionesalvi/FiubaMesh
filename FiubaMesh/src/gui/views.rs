use crate::gui::buttons;
use eframe::egui::Layout;
use eframe::egui::{self, Color32};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::path::PathBuf;

use crate::core::kernel::KernelState;

use super::app::{MyApp, StatusMessage};
use super::parameters::ParamMode;
use super::widgets::{self};

const TOAST_INFO: Color32 = Color32::from_rgb(70, 80, 95);
const TOAST_SUCCESS: Color32 = Color32::from_rgb(66, 145, 100);
const TOAST_ERROR: Color32 = Color32::from_rgb(160, 60, 60);
const TOAST_DURATION: f32 = 8.0;
const COLOR_STOP: Color32 = Color32::from_rgb(200, 50, 50);

impl MyApp {
    pub(super) fn configuration_view(&mut self, ui: &mut egui::Ui) {
        let is_meshing = self.is_meshing();
        let is_processing = self.is_processing();

        if let Some(new_zoom) = widgets::heading(ui, &mut self.show_debug, &mut self.show_advanced)
        {
            self.handle_new_zoom(new_zoom);
        }

        ui.separator();

        ui.add_enabled_ui(!is_meshing, |ui| {
            if buttons::is_stl_selector_pressed(ui, &mut self.path_stl, !is_processing) {
                self.stl_loaded = false;
                self.check_stl_parsing();
            }
            ui.add_space(10.0);

            widgets::selector_mode(ui, &mut self.parameters.mode);

            if self.parameters.mode == ParamMode::Manual {
                widgets::selector_thickness(ui, &mut self.parameters.thickness);
            }

            widgets::panel_parameters(ui, &mut self.parameters);
            ui.add_space(10.0);

            widgets::case_directory_selector(ui, self);
            ui.add_space(20.0);

            self.add_buttons(ui);
        });

        self.status_bar(ui);
    }

    fn add_buttons(&mut self, ui: &mut egui::Ui) {
        let is_processing = self.is_processing();
        let is_case_ready = Self::case_generated(&self.current_case_directory);

        ui.scope(|ui| {
            ui.set_max_width(480.0);
            let button_layout = egui::Layout::top_down_justified(egui::Align::Center);

            ui.columns(3, |columns| {
                self.add_first_row_of_buttons(button_layout, columns, is_processing, is_case_ready);
            });

            ui.columns(3, |columns| {
                self.add_second_row_of_buttons(
                    button_layout,
                    columns,
                    is_processing,
                    is_case_ready,
                );
            });
        });
    }

    fn add_first_row_of_buttons(
        &mut self,
        button_layout: Layout,
        columns: &mut [egui::Ui],
        is_processing: bool,
        is_case_ready: bool,
    ) {
        columns[0].with_layout(button_layout, |ui| {
            if buttons::is_case_generation_button_pressed(ui, is_processing, self.stl_loaded)
                && !self.has_to_show_confirmation_popup()
            {
                self.generate_case();
            }
        });

        columns[1].with_layout(button_layout, |ui| {
            if buttons::is_mesh_button_pressed(ui, is_processing, is_case_ready) {
                self.start_meshing_in_current_case_directory();
            }
        });

        columns[2].with_layout(button_layout, |ui| {
            if let Some(folder) = buttons::is_batch_button_pressed(ui, !self.is_processing()) {
                self.start_batch_meshing(folder);
            }
        });
    }

    fn add_second_row_of_buttons(
        &mut self,
        button_layout: Layout,
        columns: &mut [egui::Ui],
        is_processing: bool,
        is_case_ready: bool,
    ) {
        columns[0].with_layout(button_layout, |ui| {
            if buttons::is_base_directory_button_pressed(ui, self.is_in_base_directory()) {
                self.try_to_update_current_case_directory(
                    self.configuration
                        .get_workspace_directory()
                        .join("case_openfoam"),
                );
            }
        });

        columns[1].with_layout(button_layout, |ui| {
            if let Some(folder) = buttons::is_save_as_button_pressed(
                ui,
                self.configuration.get_workspace_directory(),
                self.get_current_case_directory_name(),
                is_processing,
                is_case_ready,
            ) {
                self.save_case_as(folder);
            }
        });

        columns[2].with_layout(button_layout, |ui| {
            if buttons::is_paraview_button_pressed(ui) {
                self.open_paraview();
            }
        });
    }

    fn handle_new_zoom(&mut self, new_zoom: f32) {
        self.configuration.zoom = Some(new_zoom);
        match self.configuration.save_configuration() {
            Ok(_) => self.set_status(StatusMessage::Success(
                "Configuración de zoom almacenada correctamente.".to_string(),
            )),
            Err(error) => self.set_status(StatusMessage::Error(format!(
                "No fue posible almacenar la configuración de zoom: {error}"
            ))),
        }
    }

    fn get_current_case_directory_name(&mut self) -> String {
        match self
            .current_case_directory
            .file_name()
            .and_then(|name| name.to_str())
        {
            Some(name) => name.to_string(),
            None => "case_openfoam".to_string(),
        }
    }

    fn save_case_as(&mut self, new_path: PathBuf) {
        match fs::rename(&self.current_case_directory, &new_path) {
            Ok(_) => {
                self.set_status(StatusMessage::Success(
                    "Caso guardado con éxito.".to_string(),
                ));
            }
            Err(error) => {
                self.set_status(StatusMessage::Error(format!(
                    "Error: No fue posible guardar el caso: {error}"
                )));
            }
        }
    }

    fn has_to_show_confirmation_popup(&mut self) -> bool {
        if self.current_case_directory.join("system").is_dir()
            || self.current_case_directory.join("constant").is_dir()
        {
            self.show_confirmation_popup = true;
            return true;
        }

        false
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        match self.state {
            KernelState::Meshing => {
                ui.horizontal(|ui| {
                    widgets::busy_indicator(
                        ui,
                        "Mallado en ejecución, esto puede tomar unos minutos...",
                    );
                    ui.add_space(10.0);
                    if ui
                        .add(egui::Button::new("⏹  ABORTAR").fill(COLOR_STOP))
                        .clicked()
                    {
                        self.stop_meshing();
                    }
                });
            }
            KernelState::GeneratingCase => {
                ui.horizontal(|ui| {
                    widgets::busy_indicator(ui, "Generando los archivos de caso...")
                });
            }
            KernelState::LoadingStl => {
                ui.horizontal(|ui| widgets::busy_indicator(ui, "Analizando STL..."));
            }
            _ => {}
        }
    }

    pub(super) fn confirmation_popup(&mut self, ui: &mut egui::Ui) {
        egui::Modal::new(egui::Id::unique("confirm_dialog")).show(ui.ctx(), |ui| {
            ui.set_width(500.0);
            ui.heading(egui::RichText::new("Atención").size(24.0));
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Al proceder se eliminarán todos los archivos de la carpeta de caso.",
                )
                .size(16.0),
            );
            ui.label(egui::RichText::new("¿Desea continuar?").size(16.0));
            ui.add_space(16.0);

            egui::Sides::new().show(
                ui,
                |_ui| {},
                |ui| {
                    if ui
                        .button(egui::RichText::new("Abortar").size(15.0))
                        .clicked()
                    {
                        self.show_confirmation_popup = false;
                    }
                    if ui
                        .button(egui::RichText::new("Continuar").size(15.0))
                        .clicked()
                    {
                        self.show_confirmation_popup = false;
                        self.generate_case();
                    }
                },
            );
        });
    }

    pub(super) fn debug_window(&mut self, context: &egui::Context) {
        egui::Window::new("Consola de Comandos")
            .open(&mut self.show_debug)
            .resizable(true)
            .default_width(500.0)
            .default_height(300.0)
            .default_pos(egui::pos2(15.0, 15.0))
            .show(context, |ui| {
                ui.label(
                    egui::RichText::new("Comandos OpenFOAM")
                        .italics()
                        .color(Color32::GRAY),
                );

                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for instruction in &self.history {
                            ui.label(
                                egui::RichText::new(instruction)
                                    .family(egui::FontFamily::Monospace)
                                    .color(Color32::from_rgb(100, 255, 100)),
                            );
                        }
                    });
            });
    }

    fn set_save_error_status(&mut self, error: String) {
        self.set_status(StatusMessage::Error(format!(
            "No fue posible guardar los cambios: {error}"
        )))
    }

    pub(super) fn advanced_window(&mut self, context: &egui::Context) {
        let is_meshing = self.is_meshing();
        let mut is_open = self.show_advanced;
        let mut save_result: Option<Result<(), String>> = None;

        egui::Window::new("⚙ Configuración avanzada")
            .open(&mut is_open)
            .resizable(false)
            .auto_sized()
            .show(context, |ui| {
                ui.add_enabled_ui(!is_meshing, |ui| {
                    save_result = widgets::advanced_panel(ui, self);
                });
            });

        match save_result {
            Some(Ok(())) => {
                self.configuration.advanced_settings = Some(self.advanced.clone());

                match self.configuration.save_configuration() {
                    Ok(_) => {
                        self.set_status(StatusMessage::Success("Cambios guardados.".to_string()))
                    }
                    Err(error) => self.set_save_error_status(error),
                }
            }
            Some(Err(error)) => self.set_save_error_status(error),
            None => {}
        }

        self.show_advanced = is_open;
    }

    fn add_initial_description(ui: &mut egui::Ui) {
        ui.add_space(60.0);
        ui.heading("Bienvenido a FiubaMesh");
        ui.add_space(10.0);
        ui.label("Antes de comenzar, elija una carpeta donde se guardarán los casos de OpenFOAM.");
        ui.label("Podrás cambiar esta ubicación más adelante desde Configuración avanzada.");
    }

    fn add_padding(ui: &mut egui::Ui, text_width: f32, spacing: f32, path_button_width: f32) {
        let total_width = text_width + spacing + path_button_width;
        let left_padding = ((ui.available_width() - total_width) / 2.0).max(0.0);
        ui.add_space(left_padding);
    }

    fn get_path_dimensions(ui: &mut egui::Ui, path_string: String) -> (f32, f32, f32) {
        let font_id = egui::TextStyle::Body.resolve(ui.style());

        let path_width = ui.fonts_mut(|font| {
            font.layout_no_wrap(path_string.clone(), font_id, egui::Color32::WHITE)
                .size()
                .x
        });

        let path_button_width = 80.0;
        let spacing = ui.spacing().item_spacing.x;

        let max_text_width = (ui.available_width() - path_button_width - spacing - 40.0).max(200.0);
        let text_width = (path_width + 30.0).clamp(200.0, max_text_width);

        (path_button_width, text_width, spacing)
    }

    pub fn path_does_not_contain_spaces(case_dir: &Path) -> bool {
        let full_path = std::fs::canonicalize(case_dir).unwrap_or_else(|_| case_dir.to_path_buf());

        if full_path.as_os_str().as_bytes().contains(&b' ') {
            return false;
        }

        true
    }

    fn add_path_selection(&mut self, ui: &mut egui::Ui) {
        let workspace = match dirs::document_dir().or_else(dirs::home_dir) {
            Some(path) => path,
            None => ".".into(),
        };

        let mut path_string = self.recommended_path.display().to_string();

        let (path_button_width, text_width, spacing) =
            Self::get_path_dimensions(ui, path_string.clone());

        ui.horizontal(|ui| {
            Self::add_padding(ui, text_width, spacing, path_button_width);

            ui.add_sized(
                [text_width, 28.0],
                egui::TextEdit::singleline(&mut path_string).interactive(false),
            );

            if let Some(folder) =
                buttons::is_change_path_button_pressed(ui, path_button_width, workspace)
            {
                if Self::path_does_not_contain_spaces(&folder) {
                    self.recommended_path = folder;
                } else {
                    self.set_status(StatusMessage::Error(
                        "La ruta de la carpeta de caso no puede contener espacios en blanco"
                            .to_string(),
                    ));
                }
            }
        });
    }

    pub(super) fn setup_workspace_view(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            Self::add_initial_description(ui);

            ui.add_space(20.0);

            self.add_path_selection(ui);

            ui.add_space(20.0);

            if buttons::is_continue_button_pressed(ui) {
                if std::fs::create_dir_all(&self.recommended_path).is_ok() {
                    self.try_to_update_workspace_directory(self.recommended_path.clone());
                    self.try_to_update_current_case_directory(
                        self.recommended_path.join("case_openfoam"),
                    );

                    self.is_case_ready = MyApp::case_generated(&self.current_case_directory);
                    self.is_in_setup = false;
                }
            }
        });
    }

    fn is_meshing(&self) -> bool {
        matches!(self.state, KernelState::Meshing)
    }

    fn is_processing(&self) -> bool {
        matches!(
            self.state,
            KernelState::LoadingStl | KernelState::GeneratingCase
        )
    }

    pub fn is_in_base_directory(&self) -> bool {
        self.current_case_directory
            == self
                .configuration
                .get_workspace_directory()
                .join("case_openfoam")
    }

    pub(super) fn toast(&mut self, context: &egui::Context) {
        if self.is_meshing() {
            return;
        }

        let (text, color) = match &self.status {
            StatusMessage::None => return,
            StatusMessage::Info(t) => (t.clone(), TOAST_INFO),
            StatusMessage::Success(t) => (t.clone(), TOAST_SUCCESS),
            StatusMessage::Error(t) => (t.clone(), TOAST_ERROR),
        };

        let elapsed = self.status_at.elapsed().as_secs_f32();
        if elapsed >= TOAST_DURATION {
            return;
        }

        context.request_repaint_after(std::time::Duration::from_secs_f32(TOAST_DURATION - elapsed));

        let mut dismissed = false;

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
                            if ui.add(close).on_hover_text("Cerrar").clicked() {
                                dismissed = true;
                            }
                        });
                    });
            });

        if dismissed {
            self.set_status(StatusMessage::None);
        }
    }
}
