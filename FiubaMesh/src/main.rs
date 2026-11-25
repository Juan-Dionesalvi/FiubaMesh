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
use crate::meshing_queue::queue::queue_mesh;
use crate::run_report::SnappyReport;
use generic_error::GenericError;
use std::{io, path::Path};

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


fn print_mesh_results() -> io::Result<()> {
    let path = Path::new("case_openfoam/snappyHexMesh.log");
    let report =  SnappyReport::get_log_information(path)?;

    if let Some(finished_ok) = report.get_finished_ok() {
        if finished_ok {
            println!("El mallado finalizó exitosamente");
        } else {
            println!("El mallado no finalizó exitosamente");
        }
    }

    if let Some(total_time) = report.get_total_time() {
        println!("El mallado duró: {} segundos", total_time);
    }

    if let Some(illegal_faces) = report.get_illegal_faces() {
        println!("Hubo {} caras ilegales", illegal_faces);
    }

    if let Some(layers_report) = report.get_layers_report() {
        println!("{:<10} {:<8} {:<7} {:<9} {}", "regiones", "caras", "capas", "espesor", "porcentaje del objetivo");
        for patch in layers_report {
            println!("{:<10} {:<8} {:<7} {:<9} {}",
                patch.get_patch_name(),
                patch.get_total_faces(),
                patch.get_total_layers(),
                patch.get_thickness_m(),
                patch.get_thickness_pct()
            )
        }

    }

    Ok(())
}
//queue_mesh();
