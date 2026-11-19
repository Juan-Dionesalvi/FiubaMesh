mod mesh;
mod analysis;
mod engine;
mod generic_error;
mod foam;


use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;

use eframe::egui;
use egui::UiKind::CentralPanel;
use rfd::FileDialog;
use std::thread;
use std::sync::mpsc;

use crate::analysis::geometry_report::{GeometryReport};
use crate::engine::mesher_params::MesherParams;
use crate::foam::writer::write_case;
use crate::foam::runner::run_case;
use crate::foam::runner::open_paraview;
use crate::foam::runner::detener_mallado;
use crate::mesh::stl_parser::{StlParser};
use crate::mesh::{LoadReport, SurfaceMesh, Topology};
use crate::engine::user_inputs::{UserInputs};
use generic_error::GenericError;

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
struct MiApp {
    ruta_stl: String,
    tipo_espesor: TipoEspesor,
    valor_espesor: f64,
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

impl eframe::App for MiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame){


            let rect = ui.max_rect();
        egui::Image::new(egui::include_image!("../assets/BackgroundGui.jpeg"))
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

                    let esta_procesando = matches!(self.estado, AppState::Procesando);
                    let esta_ocupado = matches!(self.estado, AppState::Procesando | AppState::Mallando);
                    ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label( egui::RichText::new("Configuración del Mallado OpenFOAM").heading().color(egui::Color32::from_rgb(255, 255, 255)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| 
                    {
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
                        let stl_boton = egui::Button::new(stl_texto)
                            .fill(egui::Color32::from_rgb(43, 111, 185));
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
                                
                                ui.label(egui::RichText::new("Valor del espesor(m):").color(egui::Color32::WHITE));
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
                            self.valor_espesor = valor / 1000.0;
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
                            return;
                        }
                        
                        
                        self.estado = AppState::Procesando;
                        self.mensaje_actual = "Iniciando...".to_string();

                        let emisor = self.emisor_mensajes.clone();
                        let stl_path = PathBuf::from(&self.ruta_stl);
                        let (initial_thick, final_thick) = match self.tipo_espesor {
                            TipoEspesor::Inicial => (Some(self.valor_espesor), None),
                            TipoEspesor::Final => (None, Some(self.valor_espesor)),
                        };
                        let exp_ratio = self.expansion_ratio;
                        let n_layers = self.n_layers;

                        thread::spawn(move || {
                        let mut preparar = || -> Result<(), String> {
                            emisor.send("Parseando STL...".to_string()).unwrap();
                            let (surface_mesh, topology, _) = parse_stl(&stl_path)
                                .map_err(|e| format!("Error en parse_stl: {:?}", e))?;
                            
                            emisor.send("Calculando parámetros...".to_string()).unwrap();
                            let geometry_report = create_geometry_report(&surface_mesh, &topology)
                                .map_err(|e| format!("Error en geometry_report: {:?}", e))?;
                            let user_inputs = UserInputs::new(final_thick, initial_thick, n_layers, exp_ratio)
                                .map_err(|e| format!("Error en UserInputs: {:?}", e))?;
                            let mesher_params = get_mesher_params(&user_inputs, &geometry_report)
                                .map_err(|e| format!("Error en MesherParams: {:?}", e))?;

                            emisor.send("Escribiendo el caso de OpenFOAM...".to_string()).unwrap();
                            let out_dir = PathBuf::from("./case_openfoam");
                            write_case(&mesher_params, &stl_path, &out_dir, &surface_mesh)
                                .map_err(|e| format!("Error escribiendo el caso: {:?}", e))?;

                            print_mesher_params(&mesher_params);
                            drop(surface_mesh);
                            drop(topology);
                            drop(geometry_report);

                                
                            Ok(())
                        };

                        match preparar() {
                            
                            Ok(_) => emisor.send("FASE1_LISTA".to_string()).unwrap(),
                            Err(e) => emisor.send(format!("ERROR:{}", e)).unwrap(),
                        }
                        });
                    }
                    ui.add_space(15.0);
                    let ruta_caso = PathBuf::from("./case_openfoam/system");
                    let caso_listo = ruta_caso.exists();
                    let boton_mallar = egui::Button::new("▶ Ejecutar Mallado")
                    .fill(egui::Color32::from_rgb(43, 151, 115));
                    if ui.add_enabled(caso_listo, boton_mallar)
                    .on_disabled_hover_text("⚠️ No se encontró la configuración. Debes generar los archivos de configuracion primero.")
                    .clicked(){
                        self.estado = AppState::Mallando;
                        self.mensaje_actual = "Ejecutando OpenFOAM (esto tardará unos minutos)...".to_string();
                        
                        let emisor = self.emisor_mensajes.clone();
                        
                        
                        
                        thread::spawn(move || {
                            let out_dir = PathBuf::from("./case_openfoam");
                            match run_case(&out_dir,&emisor) {
                                Ok(_) => emisor.send("DONE:¡Mallado completado exitosamente!".to_string()).unwrap(),
                                Err(e) => emisor.send(format!("ERROR:Error ejecutando OpenFOAM: {:?}", e)).unwrap(),
                            }
                        });
                    }
                    
                    let boton_paraview = egui::Button::new("👁 Abrir ParaView")
                    .fill(egui::Color32::from_rgb(60, 60, 60));

                    if ui.add_enabled(!esta_ocupado, boton_paraview).clicked() {
                        
                        let out_dir = PathBuf::from("./case_openfoam");
                        
                        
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
                } 
                
                else if matches!(self.estado, AppState::Procesando) {
                    ui.spinner();
                    ui.label(egui::RichText::new(&self.mensaje_actual).color(egui::Color32::LIGHT_BLUE));
                } 
                
                else if !self.mensaje_actual.is_empty() {
                    let color = if self.mensaje_actual.to_lowercase().contains("error") {
                        egui::Color32::RED
                    } else {
                        egui::Color32::GREEN
                    };
                    ui.label(egui::RichText::new(&self.mensaje_actual).color(color));
                }
                
               
                if esta_ocupado {
                

                if let Ok(mensaje) = self.receptor_mensajes.try_recv() {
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
                 
                ui.ctx().request_repaint();
            }
            });
            },

                AppState::ConfirmarMallado => {
                ui.heading("Archivos Generados Exitosamente");
                ui.label("Los archivos de configuración se encuentran en la carpeta 'case_openfoam'.");
                ui.add_space(10.0);
                ui.label("¿Deseas ejecutar OpenFOAM ahora?");
                
                ui.horizontal(|ui| {
                    if ui.button("▶ Sí, ejecutar OpenFOAM").clicked() {
                        self.estado = AppState::Mallando;
                        self.mensaje_actual = "Ejecutando OpenFOAM (esto tardará unos minutos)...".to_string();
                        
                        let emisor = self.emisor_mensajes.clone();
                        
                        
                        
                        thread::spawn(move || {
                            let out_dir = PathBuf::from("./case_openfoam");
                            match run_case(&out_dir,&emisor) {
                                Ok(_) => emisor.send("DONE:¡Mallado completado exitosamente!".to_string()).unwrap(),
                                Err(e) => emisor.send(format!("ERROR:Error ejecutando OpenFOAM: {:?}", e)).unwrap(),
                            }
                        });
                    }
                    
                    if ui.button("No, salir").clicked() {
                        self.estado = AppState::Configurando;
                        self.mensaje_actual = "Proceso cancelado por el usuario. Archivos guardados.".to_string();
                    }
                });
            }
        }
        
        if self.estado == AppState::Procesando {
            ui.ctx().request_repaint();
        }
    });
    

    if self.mostrar_debug {
    
        egui::Window::new("Consola de Comandos")
            .open(&mut self.mostrar_debug)
            .resizable(true)
            .default_width(500.0)
            .default_height(300.0)
            .default_pos(egui::pos2(15.0, 15.0))
            .show(ui.ctx(), |ui| {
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

}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([700.0, 400.0])
            .with_min_inner_size([600.0, 400.0])
            .with_resizable(true),
        
        ..Default::default()
    };
    eframe::run_native(
        "Generador de Mallas OpenFOAM",
        options,
        Box::new(|cc| {
        
        egui_extras::install_image_loaders(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        cc.egui_ctx.set_pixels_per_point(1.2);
        
       
        Ok(Box::new(MiApp::default())) 
    }),
    )
}


fn parse_stl(path: &Path) -> Result<(SurfaceMesh, Topology, LoadReport), GenericError> {
    println!("Parsing stl");
    match StlParser::load_stl(path, None) {
        Ok(res) => return Ok(res),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string()))
    }
} 

fn create_geometry_report(surface_mesh: &SurfaceMesh, topology: &Topology) -> Result<GeometryReport, GenericError> {
    println!("Creating geometry report");
    match GeometryReport::new(surface_mesh, topology) {
        Ok(report) => return Ok(report),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string()))
    }
}

fn read_line(mensaje: &str) -> Result<String, GenericError> {
    print!("{}", mensaje);
    io::stdout()
        .flush()
        .map_err(|_| GenericError::SystemFailureError("Error produced while flushin stdout".to_string()))?;

    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(|_| GenericError::SystemFailureError("Error produced while reading stdin".to_string()))?;

    Ok(input.trim().to_string())
}

fn read<T: FromStr>(mensaje: &str) -> Result<T, GenericError> {
    read_line(mensaje)?
        .parse::<T>()
        .map_err(|_| GenericError::SystemFailureError("Error produced casting users input".to_string()))
}

pub fn pedir_parametros() -> Result<(Option<f64>, Option<f64>, f64, usize), GenericError> {
    let opcion = read_line("Especificar espesor (1 = espesor inicial, 2 = espesor final): ")?;

    let (initial_layer_thickness, final_layer_thickness) = match opcion.as_str() {
        "1" => (Some(read::<f64>("Espesor inicial: ")?), None),
        "2" => (None, Some(read::<f64>("Espesor final: ")?)),
        _ => return Err(GenericError::SystemFailureError("Invalid option, choose 1 or 2 next time".to_string())),
    };

    let expansion_ratio = read::<f64>("Expansion ratio: ")?;
    let n_layers = read::<usize>("Número de capas: ")?;

    Ok((
        initial_layer_thickness,
        final_layer_thickness,
        expansion_ratio,
        n_layers,
    ))
}

fn get_mesher_params(user_inputs: &UserInputs, geometry_report: &GeometryReport) -> Result<MesherParams, GenericError> {
    println!("Calculating mesher parameters");
    match MesherParams::new(user_inputs, geometry_report) {
        Ok(mesher_params) => return Ok(mesher_params),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string())),
    }
}

fn print_mesher_params(mesher_params: &MesherParams) {
    println!();
    println!("==================== PARAMETROS DEL MALLADOR ====================");

    // ---------------- Dominio ----------------
    println!();
    println!("--- DOMINIO (blockMeshDict) ---");
    println!("Vertices (en orden de blockMesh):");
    for (i, v) in mesher_params.domain.vertices.iter().enumerate() {
        println!("  {}: ({} {} {})", i, v[0], v[1], v[2]);
    }
    let [nx, ny, nz] = mesher_params.domain.n_cells;
    println!("Celdas base (nx ny nz): ({} {} {})", nx, ny, nz);
    println!("Total de celdas base: {}", nx * ny * nz);

    // ---------------- Castellated ----------------
    let inside_point = mesher_params.castellated.get_inside_point();
    let max_local_cells = mesher_params.castellated.get_max_local_cells();
    let max_global_cells = mesher_params.castellated.get_max_global_cells();
    let resolve_feature_angle = mesher_params.castellated.get_resolve_feature_angle();


    println!();
    println!("--- CASTELLATED MESH (snappyHexMeshDict) ---");
    println!(
        "locationInMesh:      ({} {} {})",
        inside_point[0], inside_point[1], inside_point[2]
    );
    println!("maxLocalCells:       {}", max_local_cells);
    println!("maxGlobalCells:      {}", max_global_cells);
    println!("resolveFeatureAngle: {}", resolve_feature_angle);

    // ---------------- Snap ----------------
    println!();
    println!("--- SNAP ---");
    println!("includedAngle:       {}", mesher_params.included_angle);

    // ---------------- Capas ----------------
    let expansion_ratio = mesher_params.layers.get_expansion_ratio();
    let final_layer_thickness = mesher_params.layers.get_final_layer_thickness();
    let min_thickness = mesher_params.layers.get_min_thickness();
    let layer_feature_angle = mesher_params.layers.get_feature_angle();

    println!();
    println!("--- CAPAS (addLayersControls) ---");
    println!("expansionRatio:      {}", expansion_ratio);
    println!("finalLayerThickness: {}", final_layer_thickness);
    println!("minThickness:        {}", min_thickness);
    println!("featureAngle:        {}", layer_feature_angle);

    // ---------------- Regiones ----------------
    println!();
    println!("--- REGIONES ({} en total) ---", mesher_params.regions.len());
    for region in &mesher_params.regions {
        let name = region.get_name();
        let min_level = region.get_min_level();
        let max_level = region.get_max_level();
        let n_layers = region.get_n_layers();
        
        println!("Region '{}':", name);
        println!("  refinamiento (level):  ({} {})", min_level, max_level);
        println!("  nSurfaceLayers:        {}", n_layers);
    }

    println!();
    println!("==================================================================");
}

