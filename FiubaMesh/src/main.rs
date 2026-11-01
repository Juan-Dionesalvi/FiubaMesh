mod mesh;
mod analysis;
mod engine;
mod generic_error;
mod foam;


use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;

use eframe::egui;
use rfd::FileDialog;
use std::thread;
use std::sync::mpsc;

use crate::analysis::geometry_report::{GeometryReport};
use crate::engine::mesher_params::MesherParams;
use crate::foam::writer::write_case;
use crate::foam::runner::run_case;
use crate::mesh::stl_parser::{StlParser};
use crate::mesh::{LoadReport, SurfaceMesh, Topology};
use crate::engine::user_inputs::{UserInputs};
use generic_error::GenericError;

#[derive(PartialEq)]
enum AppState {
    Configurando,
    Procesando,
    ConfirmarMallado,
    Terminado(String),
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
    expansion_ratio: f64,
    n_layers: usize,
    
    estado: AppState,
    mensaje_actual: String,
    
    receptor_mensajes: mpsc::Receiver<String>,
    emisor_mensajes: mpsc::Sender<String>,
}

impl Default for MiApp {
    fn default() -> Self {
        let (emisor, receptor) = mpsc::channel();
        Self {
            ruta_stl: String::new(),
            tipo_espesor: TipoEspesor::Inicial, 
            valor_espesor: 0.00005,
            expansion_ratio: 1.2,
            n_layers: 8,
            estado: AppState::Configurando,
            mensaje_actual: String::new(),
            receptor_mensajes: receptor,
            emisor_mensajes: emisor,
        }
    }
}

impl eframe::App for MiApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame){
            ui.ctx().set_visuals(egui::Visuals::dark());
            ui.style_mut().spacing.item_spacing = egui::vec2(10.0, 15.0);
            ui.style_mut().spacing.button_padding = egui::vec2(15.0, 8.0);
            
            
            match self.estado {
                AppState::Configurando => {

                    ui.label( egui::RichText::new("Configuración del Mallado OpenFOAM").heading().color(egui::Color32::from_rgb(255, 255, 255)));
                        
        
                    ui.separator();

                    let stl_boton = egui::RichText::new("Seleccionar STL...")
                        .size(16.0)
                        .color(egui::Color32::from_rgb(100, 255, 100))
                        .strong();
                    ui.horizontal(|ui| {
                        if ui.button(stl_boton).clicked() {
                            if let Some(ruta) = FileDialog::new().add_filter("STL", &["stl"]).pick_file() {
                                self.ruta_stl = ruta.display().to_string();
                            }
                        }
                        ui.label(if self.ruta_stl.is_empty() { "Ningún archivo seleccionado" } else { &self.ruta_stl });
                    });
                    ui.add_space(10.0);

                    
                    ui.label("Definir espesor de capa límite por:");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.tipo_espesor, TipoEspesor::Inicial, "Espesor Inicial");
                        ui.radio_value(&mut self.tipo_espesor, TipoEspesor::Final, "Espesor Final");
                    });
                    
                    ui.add(egui::DragValue::new(&mut self.valor_espesor)
                        .speed(0.00001) // Velocidad al arrastrar con el mouse
                        .prefix("Valor del espesor: "));
                        
                    ui.add(egui::DragValue::new(&mut self.expansion_ratio)
                        .speed(0.01)
                        .prefix("Expansion ratio: "));
                        
                    ui.add(egui::DragValue::new(&mut self.n_layers)
                        .speed(1)
                        .prefix("Número de capas: "));
                        
                    ui.add_space(20.0);

                    // --- 4. BOTÓN DE INICIO ---
                    if ui.button("▶ Generar Archivos de Configuración").clicked() {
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
                            let geometry_report = create_geometry_report(&surface_mesh, topology)
                                .map_err(|e| format!("Error en geometry_report: {:?}", e))?;
                            let user_inputs = UserInputs::new(final_thick, initial_thick, n_layers, exp_ratio)
                                .map_err(|e| format!("Error en UserInputs: {:?}", e))?;
                            let mesher_params = get_mesher_params(&user_inputs, &geometry_report)
                                .map_err(|e| format!("Error en MesherParams: {:?}", e))?;

                            emisor.send("Escribiendo el caso de OpenFOAM...".to_string()).unwrap();
                            let out_dir = PathBuf::from("./case_openfoam");
                            write_case(&mesher_params, &stl_path, &out_dir, &surface_mesh)
                                .map_err(|e| format!("Error escribiendo el caso: {:?}", e))?;
                                
                            Ok(())
                        };

                        match preparar() {
                            // En lugar de decir "DONE", mandamos una señal específica
                            Ok(_) => emisor.send("FASE1_LISTA".to_string()).unwrap(),
                            Err(e) => emisor.send(format!("ERROR:{}", e)).unwrap(),
                        }
                        });
                    }
                    
                    // Mostrar mensaje de error si lo hay (ej. olvidó poner el archivo)
                    if !self.mensaje_actual.is_empty() {
                        ui.colored_label(egui::Color32::RED, &self.mensaje_actual);
                    }
                },
                AppState::Procesando => {
                    ui.heading("Procesando...");
                    ui.spinner();
                    ui.label(&self.mensaje_actual);

                    if let Ok(mensaje) = self.receptor_mensajes.try_recv() {
                    if mensaje == "FASE1_LISTA" {
                        self.estado = AppState::ConfirmarMallado; // Cambiamos al estado de pausa
                    } else if mensaje.starts_with("DONE:") {
                        self.estado = AppState::Terminado(mensaje.replace("DONE:", ""));
                    } else if mensaje.starts_with("ERROR:") {
                        self.estado = AppState::Terminado(mensaje.replace("ERROR:", ""));
                    } else {
                        self.mensaje_actual = mensaje;
                    }
                }
            },

                AppState::ConfirmarMallado => {
                ui.heading("Archivos Generados Exitosamente");
                ui.label("Los archivos de configuración se encuentran en la carpeta 'case_openfoam'.");
                ui.add_space(10.0);
                ui.label("¿Deseas ejecutar OpenFOAM ahora?");
                
                ui.horizontal(|ui| {
                    if ui.button("▶ Sí, ejecutar OpenFOAM").clicked() {
                        self.estado = AppState::Procesando;
                        self.mensaje_actual = "Ejecutando OpenFOAM (esto tardará unos minutos)...".to_string();
                        
                        let emisor = self.emisor_mensajes.clone();
                        
                        // HILO 2: Solo se encarga de OpenFOAM
                        thread::spawn(move || {
                            let out_dir = PathBuf::from("./case_openfoam");
                            match run_case(&out_dir) {
                                Ok(_) => emisor.send("DONE:¡Mallado completado exitosamente!".to_string()).unwrap(),
                                Err(e) => emisor.send(format!("ERROR:Error ejecutando OpenFOAM: {:?}", e)).unwrap(),
                            }
                        });
                    }
                    
                    if ui.button("No, salir").clicked() {
                        self.estado = AppState::Terminado("Proceso cancelado por el usuario. Archivos guardados.".to_string());
                    }
                });
            },
                AppState::Terminado(ref msj) => {
                ui.heading("Proceso Finalizado");
                ui.label(msj);
                if ui.button("Volver al inicio").clicked() {
                    self.estado = AppState::Configurando;
                    self.mensaje_actual = String::new();
                }
            }
        }
        
        // El request_repaint ahora se hace a través de `ui.ctx()`
        if self.estado == AppState::Procesando {
            ui.ctx().request_repaint();
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([500.0, 400.0])
            .with_min_inner_size([450.0, 350.0])
            .with_resizable(true),
        
        ..Default::default()
    };
    eframe::run_native(
        "Generador de Mallas OpenFOAM",
        options,
        Box::new(|_cc| Ok(Box::new(MiApp::default()))),
    )
}

/*
fn get_path_from_user_input() -> PathBuf {
    print!("Ingrese la ruta del archivo STL del objeto a mallar: ");
    let _ = io::stdout().flush();

    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();

    PathBuf::from(input.trim())
}
*/
fn parse_stl(path: &Path) -> Result<(SurfaceMesh, Topology, LoadReport), GenericError> {
    println!("Parsing stl");
    match StlParser::load_stl(path, None) {
        Ok(res) => return Ok(res),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string()))
    }
} 

fn create_geometry_report(surface_mesh: &SurfaceMesh, topology: Topology) -> Result<GeometryReport, GenericError> {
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
/*
fn get_user_inputs() -> Result<UserInputs, GenericError> {
    let (initial_layer_thickness, final_layer_thickness, expansion_ratio, n_layers) = pedir_parametros()?;
    match UserInputs::new(final_layer_thickness, initial_layer_thickness, n_layers, expansion_ratio) {
        Ok(user_inputs) => return Ok(user_inputs),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string())),
    }
}
*/
fn get_mesher_params(user_inputs: &UserInputs, geometry_report: &GeometryReport) -> Result<MesherParams, GenericError> {
    println!("Calculating mesher parameters");
    match MesherParams::new(user_inputs, geometry_report) {
        Ok(mesher_params) => return Ok(mesher_params),
        Err(e) => return Err(GenericError::SystemFailureError(e.to_string())),
    }
}
/*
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
    let (inside_point, max_local_cells, max_global_cells, resolve_feature_angle) =
        mesher_params.castellated.get_values();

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
    let (expansion_ratio, final_layer_thickness, min_thickness, layer_feature_angle) =
        mesher_params.layers.get_values();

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
        let (name, min_level, max_level, n_layers) = region.get_values();
        println!("Region '{}':", name);
        println!("  refinamiento (level):  ({} {})", min_level, max_level);
        println!("  nSurfaceLayers:        {}", n_layers);
    }

    println!();
    println!("==================================================================");
}

fn preguntar_mallado() -> Result<bool,GenericError> {
    loop {
        let respuesta = read_line("¿Desea ejecutar OpenFOAM para generar la malla? (y/n): ")?;
        match respuesta.to_lowercase().as_str() {
            "y" => return Ok(true),
            "n" => return Ok(false),
            _ => println!("Respuesta inválida. Por favor, ingrese 'y' o 'n'."),
        }
    }
}

fn main() -> Result<(), GenericError> {
    let path = get_path_from_user_input();
    
    let (surface_mesh, topology, load_report) = parse_stl(&path)?;

    let geometry_report = create_geometry_report(&surface_mesh, topology)?;
    
    let user_inputs = get_user_inputs()?;

    let mesher_params = get_mesher_params(&user_inputs, &geometry_report)?;

    print_mesher_params(&mesher_params);

    let out_dir = PathBuf::from("./case_openfoam");
    write_case(&mesher_params, &path, &out_dir, &surface_mesh)
    .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;

    
    if preguntar_mallado()? {
        println!("Iniciando OpenFOAM...");
        run_case(&out_dir)
        .map_err(|e| GenericError::SystemFailureError(e.to_string()))?;
    } else {
        println!("Ejecución cancelada. Los archivos de configuración se encuentran en la carpeta 'case_openfoam'.");
    }
    Ok(())
}
 */