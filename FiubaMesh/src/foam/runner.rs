use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Stdio};
use std::io::Error;
use std::thread;


#[cfg(test)]
const CMD_SHELL: &str = "echo";

#[cfg(not(test))]
const CMD_SHELL: &str = "bash";


fn ejecutar_comando_openfoam(comando: &str, dir_case: &Path, nombre_log: &str) -> Result<(), Error> {
    println!("Ejecutando {}...", comando);

    
    let ruta_log = dir_case.join(nombre_log);
    let log_file = File::create(ruta_log)?;

    
    let instruccion_bash = format!("source /opt/openfoam14/etc/bashrc && {}", comando);

    let status = Command::new(CMD_SHELL)
        .arg("-c")
        .arg(&instruccion_bash)
        .current_dir(dir_case) // dir de donde openFoam agarra el case
        .stdout(Stdio::from(log_file.try_clone()?)) 
        .stderr(Stdio::from(log_file))              
        .status()?;

    if status.success() {
        Ok(())
    } else {
        Err(Error::new(std::io::ErrorKind::Other, format!("Falló la ejecución de {}", comando)))
    }
}


fn limpiar_carpetas_procesadores(dir_case: &Path) -> Result<(), std::io::Error> {
    
    for entrada in fs::read_dir(dir_case)? {
        let entrada = entrada?;
        let ruta = entrada.path();
        
        if ruta.is_dir() {
            
            if let Some(nombre) = ruta.file_name().and_then(|n| n.to_str()) {
                
                if nombre.starts_with("processor") {
                    fs::remove_dir_all(&ruta)?;
                }
            }
        }
    }
    Ok(())
}

pub fn run_case(dir_case: &Path) -> Result<(), Error> {
    
    let polymesh_dir = dir_case.join("constant").join("polyMesh");
    if polymesh_dir.exists() {
        println!("Preparando entorno de openFOAM...");
        fs::remove_dir_all(&polymesh_dir)?;
    }

    
    ejecutar_comando_openfoam("blockMesh", dir_case, "blockMesh.log")?;

    ejecutar_comando_openfoam("decomposePar", dir_case, "decomposePar.log")?;

    let num_cores = thread::available_parallelism().unwrap().get();
    let comando_snappy = format!("mpirun -np {} snappyHexMesh -overwrite -parallel", num_cores);
    ejecutar_comando_openfoam(&comando_snappy, dir_case, "snappyHexMesh.log")?;

    
    ejecutar_comando_openfoam("reconstructParMesh -constant", dir_case, "reconstructParMesh.log")?;

    limpiar_carpetas_procesadores(dir_case)?;
    
    ejecutar_comando_openfoam("checkMesh", dir_case, "checkMesh.log")?;

    println!("Mallado finalizado exitosamente. Logs guardados.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::run_case;
    use super::ejecutar_comando_openfoam;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn test_ejecutar_comando_crea_el_log() {
        let dir_prueba = PathBuf::from("./test_comando_runner");
        fs::create_dir_all(&dir_prueba).unwrap();

        
        let resultado = ejecutar_comando_openfoam("blockMesh", &dir_prueba, "blockMesh.log");
        
        assert!(resultado.is_ok());
        assert!(dir_prueba.join("blockMesh.log").exists());

        fs::remove_dir_all(dir_prueba).unwrap();
    }

    #[test]
    fn test_run_case_limpia_polymesh_y_crea_logs() {
        let dir_prueba = PathBuf::from("./test_run_case");
        let polymesh_dir = dir_prueba.join("constant").join("polyMesh");
        
        // Preparamos el entorno: creamos la carpeta polyMesh falsa para ver si la borra
        fs::create_dir_all(&polymesh_dir).unwrap();
        assert!(polymesh_dir.exists());

        // Ejecutamos la función
        let resultado = run_case(&dir_prueba);
        
        assert!(resultado.is_ok());
        
        // Verificamos que haya borrado la malla vieja
        assert!(!polymesh_dir.exists());
        
        // Verificamos que se hayan creado los tres logs simulados
        assert!(dir_prueba.join("blockMesh.log").exists());
        assert!(dir_prueba.join("snappyHexMesh.log").exists());
        assert!(dir_prueba.join("checkMesh.log").exists());

        fs::remove_dir_all(dir_prueba).unwrap();
    }
}