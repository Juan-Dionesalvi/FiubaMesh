pub mod comandos;

use clap::Parser;
use comandos::{Cli, Comandos};

pub fn ejecutar() {
    let args = Cli::parse();

    match args.comando {
        Comandos::Analyze { stl } => {
            
            // match crate::mesh::stl_parser:StlParser::load_stl(&stl, args.tolerance) {
            // Ok((superficie, topologia)) => {
            

            // //  Le pasamos la malla a geometryReoprt
            // let geo_report = crate::analysis::geometry_report::GeometryReport::new(superficie, topologia);
            
            // // 3. Exportamos a JSON 
            // let json_out = serde_json::to_string_pretty(&geo_report).unwrap();
            // std::fs::write("geometry_report.json", json_out).unwrap();
            // println!("Reporte guardado con éxito.");
            // },
            // Err(e) => eprintln!("Error al cargar el STL: {:?}", e),
            // }
        }
        Comandos::Derive { report, client_data } => {
            println!("Ejecutando Derive con reporte {:?} y TOML {:?}", report, client_data);
        }
        Comandos::Write { params, out_dir } => {
            println!("Ejecutando Write...");
        }
        Comandos::Run { case_dir } => {
            println!("Ejecutando Run...");
        }
        Comandos::Auto { stl, client_data } => {
            println!("Ejecutando Auto...");
        }
    }
}