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

use crate::run_report::SnappyReport;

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
