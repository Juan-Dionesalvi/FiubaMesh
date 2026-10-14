use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "fiuba_mesh", about = "Mallador automático para snappyHexMesh")]
pub struct Cli {
    #[command(subcommand)]
    pub comando: Comandos,
}

#[derive(Subcommand)]
pub enum Comandos {
    /// Lee un STL y exporta geometry_report.json
    Analyze {
        #[arg(short, long)]
        stl: PathBuf,
    },
    /// Usa el reporte y los datos del cliente (TOML) para exportar params.json
    Derive {
        #[arg(short, long)]
        report: PathBuf,
        #[arg(short, long)]
        client_data: PathBuf,
    },
    /// Escribe los diccionarios de OpenFOAM a partir de params.json
    Write {
        #[arg(short, long)]
        params: PathBuf,
        #[arg(short, long)]
        out_dir: PathBuf,
    },
    /// Ejecuta OpenFOAM y genera outcome.json
    Run {
        #[arg(short, long)]
        case_dir: PathBuf,
    },
    /// Ejecuta todo el flujo de principio a fin
    Auto {
        #[arg(short, long)]
        stl: PathBuf,
        #[arg(short, long)]
        client_data: PathBuf,
    },
}