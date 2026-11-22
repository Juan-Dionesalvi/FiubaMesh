use std::path::PathBuf;
use std::sync::mpsc;

use eframe::egui;
use rfd::FileDialog;

use crate::foam::runner::{detener_mallado, open_paraview};
use super::threads;


#[derive(PartialEq)]
enum AppState {
    Configurando,
    Procesando,
    ConfirmarMallado,
    Mallando,
}

#[derive(PartialEq, Clone)]
enum TipoEspesor {
    Inicial,
    Final,
}

pub struct MiApp {
    ruta_stl: String,
    tipo_espesor: TipoEspesor,
    valor_espesor: f64, // en METROS
    valor_espesor_str: String,
    expansion_ratio: f64,
    expansion_ratio_str: String,
    n_layers: usize,
    n_layers_str: String,

    estado: AppState,
    mensaje_actual: String,

    receptor_mensajes: mpsc::Receiver<String>,
    emisor_mensajes: mpsc::Sender<String>,

    mostrar_debug: bool,
    historial_debug: Vec<String>,
}

impl Default for MiApp {
    fn default() -> Self {
        let (emisor, receptor) = mpsc::channel();
        Self {
            ruta_stl: String::new(),
            tipo_espesor: TipoEspesor::Inicial,
            valor_espesor: 0.00005,
            expansion_ratio: 1.2,
            expansion_ratio_str: String::new(),
            valor_espesor_str: String::new(),
            n_layers_str: String::new(),
            n_layers: 8,
            estado: AppState::Configurando,
            mensaje_actual: String::new(),
            receptor_mensajes: receptor,
            emisor_mensajes: emisor,
            mostrar_debug: false,
            historial_debug: Vec::new(),
        }
    }
}
impl MiApp {
    
    fn procesar_mensajes(&mut self) {
        while let Ok(mensaje) = self.receptor_mensajes.try_recv() {
            if mensaje.starts_with("CMD:") {
                let comando = mensaje.replace("CMD:", "").trim().to_string();
                self.historial_debug.push(format!("$ {}", comando));
            } else if mensaje == "FASE1_LISTA" {
                self.estado = AppState::ConfirmarMallado;
            } else if mensaje.starts_with("DONE:") {
                self.estado = AppState::Configurando;
                self.mensaje_actual = "✅ Proceso finalizado con éxito.".to_string();
            } else if mensaje.starts_with("ERROR:") {
                self.estado = AppState::Configurando;
                self.mensaje_actual = mensaje;
            } else {
                self.mensaje_actual = mensaje;
            }
        }
    }

    
    fn vista_configuracion(&mut self, ui: &mut egui::Ui) {
        let esta_ocupado = matches!(self.estado, AppState::Procesando | AppState::Mallando);

        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Configuración del Mallado OpenFOAM")
                    .heading()
                    .color(egui::Color32::from_rgb(255, 255, 255)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.toggle_value(&mut self.mostrar_debug, "🛠Debug");
            });
        });

        ui.separator();

        
        ui.add_enabled_ui(!esta_ocupado, |ui| {
            let stl_texto = egui::RichText::new("Seleccionar STL...")
                .size(18.0)
                .color(egui::Color32::WHITE)
                .strong();
            ui.horizontal(|ui| {
                let stl_boton = egui::Button::new(stl_texto).fill(egui::Color32::from_rgb(43, 111, 185));
                if ui.add(stl_boton).clicked() {
                    if let Some(ruta) = FileDialog::new().add_filter("STL", &["stl"]).pick_file() {
                        self.ruta_stl = ruta.display().to_string();
                    }
                }
                ui.label(if self.ruta_stl.is_empty() { "Ningún archivo seleccionado" } else { &self.ruta_stl });
            });
            ui.add_space(10.0);

            ui.label(egui::RichText::new("Definir espesor de capa límite por:").strong().size(16.0));
            egui::Frame::group(ui.style())
                .corner_radius(egui::CornerRadius::same(5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.tipo_espesor, TipoEspesor::Inicial, "Espesor Inicial");
                        ui.selectable_value(&mut self.tipo_espesor, TipoEspesor::Final, "Espesor Final");
                    });
                });

            ui.label(egui::RichText::new("Parámetros").strong().size(16.0));
            egui::Frame::group(ui.style())
                .fill(ui.visuals().faint_bg_color)
                .show(ui, |ui| {
                    ui.add_space(5.0);

                    egui::Grid::new("parametros_grid")
                        .num_columns(3)
                        .spacing([25.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Valor del espesor(m):").color(egui::Color32::WHITE))
                                .on_hover_text("Ingresar en METROS. Ej: 0.00005 equivale a 0.05 mm");
                            ui.label(egui::RichText::new("Expansion ratio:").color(egui::Color32::WHITE));
                            ui.label(egui::RichText::new("Número de capas:").color(egui::Color32::WHITE));
                            ui.end_row();

                            ui.add(egui::TextEdit::singleline(&mut self.valor_espesor_str)
                                .hint_text("0.00005")
                                .desired_width(100.0));
                            ui.add(egui::TextEdit::singleline(&mut self.expansion_ratio_str)
                                .hint_text("1.2")
                                .desired_width(100.0));
                            ui.add(egui::TextEdit::singleline(&mut self.n_layers_str)
                                .hint_text("8")
                                .desired_width(100.0));
                            ui.end_row();
                        });

                    self.valor_espesor_str.retain(|c| c.is_numeric() || c == '.');
                    if let Ok(valor) = self.valor_espesor_str.parse::<f64>() {
                        self.valor_espesor = valor; // metros, sin conversión
                    }

                    self.expansion_ratio_str.retain(|c| c.is_numeric() || c == '.');
                    if let Ok(valor) = self.expansion_ratio_str.parse::<f64>() {
                        self.expansion_ratio = valor;
                    }

                    self.n_layers_str.retain(|c| c.is_numeric());
                    if let Ok(valor) = self.n_layers_str.parse::<usize>() {
                        self.n_layers = valor;
                    }
                });

            ui.add_space(20.0);

            ui.horizontal(|ui| {
                let boton_generar = egui::Button::new("▶ Generar Archivos de Configuración y Mallar")
                    .min_size(egui::vec2(250.0, 30.0))
                    .fill(egui::Color32::from_rgb(43, 111, 185));

                if ui.add_enabled(!esta_ocupado, boton_generar).clicked() {
                    if self.ruta_stl.is_empty() {
                        self.mensaje_actual = "Error: Debes seleccionar un archivo STL.".to_string();
                    } else {
                        self.estado = AppState::Procesando;
                        self.mensaje_actual = "Iniciando...".to_string();

                        let (initial_thick, final_thick) = match self.tipo_espesor {
                            TipoEspesor::Inicial => (Some(self.valor_espesor), None),
                            TipoEspesor::Final => (None, Some(self.valor_espesor)),
                        };
                        threads::iniciar_preparacion(
                            self.emisor_mensajes.clone(),
                            PathBuf::from(&self.ruta_stl),
                            initial_thick,
                            final_thick,
                            self.n_layers,
                            self.expansion_ratio,
                        );
                    }
                }
                ui.add_space(15.0);

                let ruta_caso = PathBuf::from(threads::CARPETA_CASO).join("system");
                let caso_listo = ruta_caso.exists();
                let boton_mallar = egui::Button::new("▶ Ejecutar Mallado")
                    .fill(egui::Color32::from_rgb(43, 151, 115));
                if ui.add_enabled(caso_listo, boton_mallar)
                    .on_disabled_hover_text("⚠️ No se encontró la configuración. Primero generá los archivos de configuración.")
                    .clicked()
                {
                    self.estado = AppState::Mallando;
                    self.mensaje_actual = "Ejecutando OpenFOAM (esto tardará unos minutos)...".to_string();
                    threads::iniciar_mallado(self.emisor_mensajes.clone());
                }

                let boton_paraview = egui::Button::new("👁 Abrir ParaView")
                    .fill(egui::Color32::from_rgb(60, 60, 60));
                if ui.add_enabled(!esta_ocupado, boton_paraview).clicked() {
                    let out_dir = PathBuf::from(threads::CARPETA_CASO);
                    match open_paraview(&out_dir) {
                        Ok(_) => {
                            self.mensaje_actual = " ParaView ejecutándose.".to_string();
                        }
                        Err(mensaje_error) => {
                            self.mensaje_actual = format!("Error: {}", mensaje_error);
                        }
                    }
                }
            });
        });

        ui.horizontal(|ui| {
            if matches!(self.estado, AppState::Mallando) {
                ui.spinner();
                ui.label(egui::RichText::new(&self.mensaje_actual).color(egui::Color32::LIGHT_BLUE));
                ui.add_space(10.0);

                let boton_detener = egui::Button::new("⏹ STOP").fill(egui::Color32::from_rgb(200, 50, 50));
                if ui.add(boton_detener).clicked() {
                    detener_mallado();
                    self.mensaje_actual = "Deteniendo procesos...".to_string();
                }
            } else if matches!(self.estado, AppState::Procesando) {
                ui.spinner();
                ui.label(egui::RichText::new(&self.mensaje_actual).color(egui::Color32::LIGHT_BLUE));
            } else if !self.mensaje_actual.is_empty() {
                let color = if self.mensaje_actual.to_lowercase().contains("error") {
                    egui::Color32::RED
                } else {
                    egui::Color32::GREEN
                };
                ui.label(egui::RichText::new(&self.mensaje_actual).color(color));
            }
        });
    }

    fn vista_confirmar(&mut self, ui: &mut egui::Ui) {
        ui.heading("Archivos Generados Exitosamente");
        ui.label("Los archivos de configuración se encuentran en la carpeta 'case_openfoam'.");
        ui.add_space(10.0);
        ui.label("¿Deseas ejecutar OpenFOAM ahora?");

        ui.horizontal(|ui| {
            if ui.button("▶ Sí, ejecutar OpenFOAM").clicked() {
                self.estado = AppState::Mallando;
                self.mensaje_actual = "Ejecutando OpenFOAM (esto tardará unos minutos)...".to_string();
                threads::iniciar_mallado(self.emisor_mensajes.clone());
            }

            if ui.button("No, salir").clicked() {
                self.estado = AppState::Configurando;
                self.mensaje_actual = "Proceso cancelado por el usuario. Archivos guardados.".to_string();
            }
        });
    }

    fn ventana_debug(&mut self, ctx: &egui::Context) {
        egui::Window::new("Consola de Comandos")
            .open(&mut self.mostrar_debug)
            .resizable(true)
            .default_width(500.0)
            .default_height(300.0)
            .default_pos(egui::pos2(15.0, 15.0))
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("Comandos OpenFOAM")
                    .italics()
                    .color(egui::Color32::GRAY));

                ui.add_space(10.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for linea in &self.historial_debug {
                            ui.label(egui::RichText::new(linea)
                                .family(egui::FontFamily::Monospace)
                                .color(egui::Color32::from_rgb(100, 255, 100)));
                        }
                    });
            });
    }
}

impl eframe::App for MiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        
        self.procesar_mensajes();

        let rect = ui.max_rect();
        egui::Image::new(egui::include_image!("../../assets/BackgroundGui.jpeg"))
            .fit_to_exact_size(rect.size())
            .maintain_aspect_ratio(false)
            .tint(egui::Color32::from_gray(140))
            .paint_at(ui, rect);

        let mi_frame = egui::Frame::NONE
            .inner_margin(25.0)
            .fill(egui::Color32::TRANSPARENT);
        mi_frame.show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.style_mut().spacing.item_spacing = egui::vec2(10.0, 15.0);
            ui.style_mut().spacing.button_padding = egui::vec2(15.0, 8.0);

            match self.estado {
                AppState::Configurando | AppState::Procesando | AppState::Mallando => {
                    self.vista_configuracion(ui)
                }
                AppState::ConfirmarMallado => self.vista_confirmar(ui),
            }
        });

        if self.mostrar_debug {
            self.ventana_debug(ui.ctx());
        }

        if matches!(self.estado, AppState::Procesando | AppState::Mallando) {
            ui.ctx().request_repaint();
        }
    }
}