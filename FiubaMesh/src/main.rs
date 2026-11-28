mod mesh;
mod analysis;
mod engine;
mod generic_error;
mod foam;
mod gui;

use eframe::egui;
use gui::app::MyApp;
mod meshing_queue;
mod run_report;

use crate::engine::user_inputs::{UserInputs};
use crate::mesh::LoadReport;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 560.0])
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
        
       
        Ok(Box::new(MyApp::default())) 
    }),
    )
}

fn print_load_report_information(load_report: LoadReport){
    let triangles_removed = load_report.degenerate_removed();
    
    let orientation_corrected = load_report.orientation_fixed();

    let vertex_welded = load_report.welded_with_tolerance();

    println!("");

    println!("Se soldaron {} vértices", vertex_welded);

    println!("Se eliminaron {} triángulos durante la soldadura", triangles_removed);

    if orientation_corrected {
        println!("Se corrigió la orientación de algunos triángulos");
    } else {
        println!("No se corrigió la orientación de ningún triángulo");
    }
} 