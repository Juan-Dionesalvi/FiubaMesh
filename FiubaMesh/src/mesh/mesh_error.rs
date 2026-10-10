use std::fmt;

#[derive(Debug)]
pub enum MeshError {
    IndexOutOfBounds {
        triangle: [u32; 3],
        total_vertices: u32,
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
        }
    }
}

impl std::error::Error for MeshError {}
