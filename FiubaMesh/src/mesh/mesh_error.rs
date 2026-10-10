use std::fmt;

#[derive(Debug)]
pub enum MeshError {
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
}

impl fmt::Display for MeshError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
        }
    }
}

impl std::error::Error for MeshError {}
