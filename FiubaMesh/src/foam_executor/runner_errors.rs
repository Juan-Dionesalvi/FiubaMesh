use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum RunnerError {
    Io(io::Error),

    CommandFailed(String),

    StoppedByUser,

    OpenFoamNotFound,

    UnsupportedOpenFoamVersion(String),

    TooManyCores { requested: usize, physical: usize },

    InvalidDecomposeParDict(PathBuf),

    ParaviewNotFound,

    CannotLaunchParaview(io::Error),

    MissingDictionary(String),
}

impl fmt::Display for RunnerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunnerError::Io(e) => {
                write!(f, "Error de entrada/salida: {}", e)
            }
            RunnerError::CommandFailed(command) => {
                write!(f, "Falló la ejecución del comando {}", command)
            }
            RunnerError::StoppedByUser => {
                write!(f, "Mallado detenido por el usuario")
            }
            RunnerError::OpenFoamNotFound => {
                write!(
                    f,
                    "No se detectó OpenFOAM, por favor indique dónde se encuentra en la configuración avanzada"
                )
            }
            RunnerError::UnsupportedOpenFoamVersion(found) => {
                write!(
                    f,
                    "Se esperaba OpenFOAM versión 14, pero se encontró: '{}'.",
                    found
                )
            }
            RunnerError::TooManyCores {
                requested,
                physical,
            } => {
                write!(
                    f,
                    "El caso se generó para {} procesadores y esta máquina tiene {} físicos. Vuelve a generar los archivos con menos procesadores.",
                    requested, physical
                )
            }
            RunnerError::InvalidDecomposeParDict(path) => {
                write!(
                    f,
                    "No se pudo leer numberOfSubdomains en {}",
                    path.display()
                )
            }
            RunnerError::ParaviewNotFound => {
                write!(f, "No se encontró paraview en ninguna dirección")
            }
            RunnerError::CannotLaunchParaview(e) => {
                write!(
                    f,
                    "No se pudo iniciar ParaView automáticamente (Error: {}). Ábrelo manualmente desde la carpeta del caso.",
                    e
                )
            }
            RunnerError::MissingDictionary(p) => {
                write!(f, "No se encontró el diccionario requerido: {}", p)
            }
        }
    }
}

impl Error for RunnerError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            RunnerError::Io(e) | RunnerError::CannotLaunchParaview(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for RunnerError {
    fn from(e: io::Error) -> Self {
        RunnerError::Io(e)
    }
}
