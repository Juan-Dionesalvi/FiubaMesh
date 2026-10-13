use std::fmt;
use std::io;

#[derive(Debug)]
pub enum MeshError {
    Io(io::Error),
    IndexOutOfBounds {
        triangle: [u32; 3],
        total_vertices: u32,
    },
    DegenerateTriangle {
        triangle: [u32; 3],
    },
    IncorrectEdge {
        v1: u32,
        v2: u32,
        count: usize,
    },
    ParseError(String),
}

impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MeshError::Io(err) => write!(f, "Error I/O: {}", err),
            MeshError::IndexOutOfBounds {
                triangle,
                total_vertices,
            } => {
                write!(
                    f,
                    "Error de índice: el triángulo {:?} referencia vértices fuera de rango (total: {}).",
                    triangle, total_vertices
                )
            }
            MeshError::DegenerateTriangle { triangle } => {
                write!(f, "Error de geometría: triángulo degenerado {:?}", triangle)
            }
            MeshError::IncorrectEdge { v1, v2, count } => {
                write!(
                    f,
                    "Error topológico: la arista ({}, {}) es compartida por {} triángulos (se esperaban 2).",
                    v1, v2, count
                )
            }
            MeshError::ParseError(msg) => write!(f, "Error de parseo STL: {}", msg),
        }
    }
}

impl std::error::Error for MeshError {}

impl From<io::Error> for MeshError {
    fn from(err: io::Error) -> Self {
        MeshError::Io(err)
    }
}
