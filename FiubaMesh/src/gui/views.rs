use crate::gui::configuration_window::{
    add_base_cell_size_row, add_cores_row, add_high_quality_row, add_max_cells_row,
    add_max_domain_row, add_min_cells_axis_row, add_min_domain_row, add_refined_cell_size_row,
    add_save_advanced_settings_button, add_tbl_coverage_row, get_selected_openfoam_environment,
    get_selected_workspace,
};

use crate::gui::buttons;
use crate::gui::panels;
use eframe::egui::Layout;
use eframe::egui::{self, Color32};
use std::fs::{self, File};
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
const TOAST_DURATION: f32 = 5.0;
const COLOR_STOP: Color32 = Color32::from_rgb(200, 50, 50);

impl MyApp {
    // Shows the main configuration view
    pub(super) fn configuration_view(&mut self, ui: &mut egui::Ui) {
        let is_meshing = self.is_meshing();
        let is_processing = self.is_processing();

        if let Some(new_zoom) =
            widgets::heading(ui, &mut self.show_diagnosis, &mut self.show_advanced)
        {
            self.configuration.zoom = Some(new_zoom);
        }

        ui.separator();

        ui.add_enabled_ui(!is_meshing, |ui| {
            if let Some(file) = buttons::get_selected_path_from_stl_button(
                ui,
                &mut self.configuration.get_stl_path(),
                !is_processing,
            ) {
                self.configuration.stl_path = Some(file);
                self.load_stl_file();
            }
            ui.add_space(10.0);

            widgets::selector_mode(ui, &mut self.configuration.parameters.mode);

            if self.configuration.parameters.mode == ParamMode::Manual {
                widgets::selector_thickness(ui, &mut self.configuration.parameters.thickness);
            }

            panels::panel_parameters(ui, &mut self.configuration.parameters);
            ui.add_space(10.0);

            self.case_directory_selector(ui);
            ui.add_space(20.0);

            self.add_buttons(ui);
        });

        self.status_bar(ui);
    }

    // Shows the case directory selector, making sure that the path is valid before changing it.
    fn case_directory_selector(&mut self, ui: &mut egui::Ui) {
        if let Some(folder) =
            widgets::case_directory_selector(ui, self.configuration.get_case_directory().clone())
        {
            if MyApp::path_does_not_contain_spaces(&folder) {
                if Self::has_write_permissions(&folder) {
                    self.set_case_directory(folder);
                } else {
                    self.set_status(StatusMessage::Error(
                        "No se puede escribir en la carpeta seleccionada, seleccione otra carpeta"
                            .to_string(),
                    ));
                }
            } else {
                self.set_status(StatusMessage::Error(
                    "La ruta de la carpeta de caso no puede contener espacios en blanco"
                        .to_string(),
                ));
            }
        }
    }

    // Adds all the buttons from the configuration view.
    fn add_buttons(&mut self, ui: &mut egui::Ui) {
        let is_processing = self.is_processing();
        let is_case_ready = Self::case_generated(&self.configuration.get_case_directory());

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

    // Adds the first row of buttons in the configuration view.
    fn add_first_row_of_buttons(
        &mut self,
        button_layout: Layout,
        columns: &mut [egui::Ui],
        is_processing: bool,
        is_case_ready: bool,
    ) {
        columns[0].with_layout(button_layout, |ui| {
            if buttons::is_case_generation_button_pressed(
                ui,
                is_processing,
                self.kernel.has_stl_loaded(),
            ) && !self.has_to_show_confirmation_popup()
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
            if let Some(folder) =
                buttons::get_selected_path_from_batch_button(ui, !self.is_processing())
            {
                self.start_batch_meshing(folder);
            }
        });
    }

    // Returns true if there are folders from a previous case in the current case directory.
    fn has_to_show_confirmation_popup(&mut self) -> bool {
        if self
            .configuration
            .get_case_directory()
            .join("system")
            .is_dir()
            || self
                .configuration
                .get_case_directory()
                .join("constant")
                .is_dir()
        {
            self.show_confirmation_popup = true;
            return true;
        }

        false
    }

    // Adds the second row of buttons in the configuration view.
    fn add_second_row_of_buttons(
        &mut self,
        button_layout: Layout,
        columns: &mut [egui::Ui],
        is_processing: bool,
        is_case_ready: bool,
    ) {
        columns[0].with_layout(button_layout, |ui| {
            if buttons::is_base_directory_button_pressed(ui, self.is_in_base_directory()) {
                self.set_case_directory(
                    self.configuration
                        .get_workspace_directory()
                        .join("case_openfoam"),
                );
            }
        });

        columns[1].with_layout(button_layout, |ui| {
            if let Some(folder) = buttons::get_selected_path_from_save_as_button(
                ui,
                self.configuration.get_workspace_directory(),
                self.get_case_directory_name(),
                is_processing,
                is_case_ready,
            ) {
                self.save_case_as(folder.clone());
                self.set_case_directory(folder);
            }
        });

        columns[2].with_layout(button_layout, |ui| {
            if buttons::is_paraview_button_pressed(ui) {
                self.open_paraview();
            }
        });
    }

    // Returns the name of the current case directory folder.
    // Returns 'case_openfoam' by default.
    fn get_case_directory_name(&mut self) -> String {
        match self
            .configuration
            .get_case_directory()
            .file_name()
            .and_then(|name| name.to_str())
        {
            Some(name) => name.to_string(),
            None => "case_openfoam".to_string(),
        }
    }

    // Tries to rename the path of the current case directory, informing the result.
    fn save_case_as(&mut self, new_path: PathBuf) {
        match fs::rename(self.configuration.get_case_directory(), &new_path) {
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

    // Shows the status bar with the appropiate message based on the kernel´s state.
    fn status_bar(&mut self, ui: &mut egui::Ui) {
        match self.kernel.get_state() {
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

    // Shows a confirmation popup telling the user that the files from the previous case will be deleted.
    pub(super) fn confirmation_popup(&mut self, ui: &mut egui::Ui) {
        egui::Modal::new(egui::Id::unique("confirm_dialog")).show(ui.ctx(), |ui| {
            ui.set_width(500.0);
            ui.heading(egui::RichText::new("Atención").size(24.0));
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Al proceder se eliminarán los archivos utilizados en el caso previo.",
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

    // Shows the diagnosis window with the meshing, proccesing and commands information.
    pub(super) fn diagnosis_window(&mut self, context: &egui::Context) {
        egui::Window::new("Panel de Diagnóstico")
            .open(&mut self.show_diagnosis)
            .resizable(true)
            .default_width(500.0)
            .default_height(300.0)
            .default_pos(egui::pos2(15.0, 15.0))
            .show(context, |ui| {
                ui.label(
                    egui::RichText::new("Diagnóstico del mallado")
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

    // Shows the window with the advanced parameters.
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
                    save_result = self.advanced_panel(ui);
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

    // Determines the behaviour of the advanced parameters panel.
    fn advanced_panel(&mut self, ui: &mut egui::Ui) -> Option<Result<(), String>> {
        let grid_width = egui::Grid::new("advanced_grid")
            .num_columns(2)
            .spacing([25.0, 8.0])
            .show(ui, |ui| {
                if let Some(folder) = get_selected_workspace(ui, self.configuration.get_workspace_directory()) {
                    if !Self::path_does_not_contain_spaces(&folder) {
                        self.set_status(StatusMessage::Error(
                            "La ruta no puede contener espacios, seleccione otra carpeta".to_string(),
                        ));
                    } else if !Self::has_write_permissions(&folder) {
                        self.set_status(StatusMessage::Error(
                            "No se puede escribir en la carpeta seleccionada, seleccione otra carpeta".to_string(),
                        ));
                    } else {
                        self.advanced.has_changes = true;
                        self.configuration.workspace_directory = Some(folder);
                    }
                }
                if let Some(folder) = get_selected_openfoam_environment(ui, self.configuration.get_openfoam_environment()) {
                    self.advanced.has_changes = true;
                    self.set_openfoam_environment(folder);
                }

                self.advanced.has_changes |=
                    add_cores_row(ui, &mut self.advanced.form, self.advanced.max_cores);
                self.advanced.has_changes |= add_max_cells_row(ui, &mut self.advanced.form);
                self.advanced.has_changes |= add_min_domain_row(ui, &mut self.advanced.form);
                self.advanced.has_changes |= add_max_domain_row(ui, &mut self.advanced.form);
                self.advanced.has_changes |= add_high_quality_row(ui, &mut self.advanced.form);
                self.advanced.has_changes |= add_min_cells_axis_row(ui, &mut self.advanced.form);
                self.advanced.has_changes |= add_base_cell_size_row(ui, &mut self.advanced.form);
                self.advanced.has_changes |= add_refined_cell_size_row(ui, &mut self.advanced.form);
                self.advanced.has_changes |= add_tbl_coverage_row(ui, &mut self.advanced.form);
            })
            .response
            .rect
            .width();

        add_save_advanced_settings_button(ui, &mut self.advanced, grid_width)
    }

    // Sets the status to inform of a save error.
    fn set_save_error_status(&mut self, error: String) {
        self.set_status(StatusMessage::Error(format!(
            "No fue posible guardar los cambios: {error}"
        )))
    }

    // Returns true if there are permissions to write in the given path.
    fn has_write_permissions(dir_case: &Path) -> bool {
        if !dir_case.is_dir() {
            return false;
        }

        let temporary_file_path = dir_case.join(format!(".write_test_{}", std::process::id()));

        match File::create(&temporary_file_path) {
            Ok(_) => {
                let _ = fs::remove_file(&temporary_file_path);
                true
            }
            Err(_) => false,
        }
    }

    // Returns true if there given path does not contain spaces.
    pub fn path_does_not_contain_spaces(case_dir: &Path) -> bool {
        let full_path = std::fs::canonicalize(case_dir).unwrap_or_else(|_| case_dir.to_path_buf());

        if full_path.as_os_str().as_bytes().contains(&b' ') {
            return false;
        }

        true
    }

    // Shows the initial view in wich to set up the workspace directory.
    pub(super) fn setup_workspace_view(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            Self::add_initial_description(ui);

            ui.add_space(20.0);

            if let Some(folder) = self.add_path_selection(ui) {
                self.configuration.workspace_directory = Some(folder.clone());
                self.set_case_directory(folder.join("case_openfoam"));
            }

            ui.add_space(20.0);

            let workspace = self.configuration.get_workspace_directory();

            if buttons::is_continue_button_pressed(ui) {
                match std::fs::create_dir_all(&workspace) {
                    Ok(_) => {
                        self.configuration.workspace_directory = Some(workspace.clone());
                        self.set_case_directory(workspace.join("case_openfoam"));

                        self.is_in_setup = false
                    }
                    Err(error) => self.set_status(StatusMessage::Error(format!(
                        "No fue posible crear la carpeta de trabajo: {error}"
                    ))),
                }
            }
        });
    }

    // Shows the initial description for the setup view.
    fn add_initial_description(ui: &mut egui::Ui) {
        ui.add_space(60.0);
        ui.heading("Bienvenido a FiubaMesh");
        ui.add_space(10.0);
        ui.label("Antes de comenzar, elija una carpeta donde se generarán los casos de OpenFOAM.");
        ui.label("Podrás cambiar esta ubicación más adelante desde Configuración avanzada.");
    }

    // Adds the text showing the current workspace and a button with the option to change it.
    // If selected, returns the chosen path.
    fn add_path_selection(&mut self, ui: &mut egui::Ui) -> Option<PathBuf> {
        let workspace = match dirs::document_dir().or_else(dirs::home_dir) {
            Some(path) => path,
            None => ".".into(),
        };

        let mut path_string = self
            .configuration
            .get_workspace_directory()
            .display()
            .to_string();

        let (path_button_width, text_width, spacing) =
            Self::get_path_dimensions(ui, path_string.clone());

        self.get_selected_workspace(
            ui,
            workspace,
            &mut path_string,
            path_button_width,
            text_width,
            spacing,
        )
    }

    // Returns the selected workspace by the user.
    fn get_selected_workspace(
        &mut self,
        ui: &mut egui::Ui,
        workspace: PathBuf,
        path_string: &mut String,
        path_button_width: f32,
        text_width: f32,
        spacing: f32,
    ) -> Option<PathBuf> {
        let mut folder = None;

        ui.horizontal(|ui| {
            Self::add_padding(ui, text_width, spacing, path_button_width);

            ui.add_sized(
                [text_width, 28.0],
                egui::TextEdit::singleline(path_string).interactive(false),
            );

            if let Some(picked_folder) =
                buttons::get_selected_path_from_change_button(ui, path_button_width, workspace)
            {
                if Self::path_does_not_contain_spaces(&picked_folder) {
                    folder = Some(picked_folder);
                } else {
                    self.set_status(StatusMessage::Error(
                        "La ruta de la carpeta de caso no puede contener espacios en blanco"
                            .to_string(),
                    ));
                    folder = None;
                }
            }
        });

        folder
    }

    // Returns the dimensions from the given path.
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

    // Adds the neccesary padding in order to center the text.
    fn add_padding(ui: &mut egui::Ui, text_width: f32, spacing: f32, path_button_width: f32) {
        let total_width = text_width + spacing + path_button_width;
        let left_padding = ((ui.available_width() - total_width) / 2.0).max(0.0);
        ui.add_space(left_padding);
    }

    // Returns true if the kernel is meshing.
    fn is_meshing(&self) -> bool {
        matches!(self.kernel.get_state(), KernelState::Meshing)
    }

    // Returns true if the kernel is loading an STL file or generating a new case.
    fn is_processing(&self) -> bool {
        matches!(
            self.kernel.get_state(),
            KernelState::LoadingStl | KernelState::GeneratingCase
        )
    }

    // Returns true if the user is already at the base directory.
    pub fn is_in_base_directory(&self) -> bool {
        self.configuration.get_case_directory()
            == self
                .configuration
                .get_workspace_directory()
                .join("case_openfoam")
    }

    // Shows a toast with the current message.
    pub(super) fn toast(&mut self, context: &egui::Context) {
        if self.is_meshing() || matches!(self.status, StatusMessage::None) {
            return;
        }

        let (text, color) = self.get_text_and_color_of_toast();

        let elapsed = self.status_at.elapsed().as_secs_f32();
        if elapsed >= TOAST_DURATION {
            return;
        }

        context.request_repaint_after(std::time::Duration::from_secs_f32(TOAST_DURATION - elapsed));

        if widgets::is_toast_dismissed(text, color, context) {
            self.set_status(StatusMessage::None);
        }
    }

    // Returns the text and color to match the type of the status message.
    fn get_text_and_color_of_toast(&mut self) -> (std::string::String, Color32) {
        match &self.status {
            StatusMessage::Info(t) => (t.clone(), TOAST_INFO),
            StatusMessage::Success(t) => (t.clone(), TOAST_SUCCESS),
            StatusMessage::Error(t) => (t.clone(), TOAST_ERROR),
            StatusMessage::None => ("".to_string(), TOAST_ERROR),
        }
    }
}
