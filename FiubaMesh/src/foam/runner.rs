use std::fs::{self, File};
use std::sync::mpsc::Sender;
use crate::gui::threads::Message;
use std::path::Path;
use std::process::{Command, Stdio};
use std::io::Error;
use std::io::ErrorKind;
use std::sync::atomic::{AtomicBool, Ordering};
extern crate num_cpus;


const CMD_SHELL: &str = "bash";

fn execute_openfoam_command(command: &str, dir_case: &Path, log_name: &str) -> Result<(), Error> {
    println!("Ejecutando {}...", command);

    
    let log_path = dir_case.join(log_name);
    let log_file = File::create(log_path)?;

    
    let bash_instruction = format!("source /opt/openfoam14/etc/bashrc && {}", command);

    let stdout_log = log_file.try_clone()?;
    let stderr_log = log_file;

    let status = Command::new(CMD_SHELL)
        .arg("-c")
        .arg(&bash_instruction)
        .current_dir(dir_case) 
        .stdout(Stdio::from(stdout_log)) 
        .stderr(Stdio::from(stderr_log))              
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::new(std::io::ErrorKind::Other, format!("Falló la ejecución de {}", command)))
    }
}

fn clean_processors_directories(dir_case: &Path) -> Result<(), std::io::Error> {
    
    for entry in fs::read_dir(dir_case)? {
        let entry = entry?;
        let path = entry.path();
        
        if path.is_dir() {
            
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                
                if name.starts_with("processor") {
                    fs::remove_dir_all(&path)?;
                }
            }
        }
    }
    Ok(())
}

pub fn verify_openfoam_environment() -> Result<(), std::io::Error> {
    let instruction = "source /opt/openfoam14/etc/bashrc && echo $WM_PROJECT_VERSION";
    
    let output = Command::new("bash")
        .arg("-c")
        .arg(instruction)
        .output()?; 

    
    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();

    if version == "14" || version.starts_with("14.") {
        Ok(())
    } else if version.is_empty() {
        Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "No se detectó OpenFOAM. Verifique la instalación en /opt/openfoam14."
        ))
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("Se esperaba OpenFOAM versión 14, pero se encontró: '{}'.", version)
        ))
    }
}

pub fn open_paraview(dir_case: &Path) -> Result<(), String> {
    let foam_file = dir_case.join("malla.foam");
    if let Err(e) = File::create(&foam_file) {
        return Err(format!("No se pudo crear el archivo malla.foam: {}", e));
    }

    let paraview_result = std::process::Command::new("paraview")
        .arg("malla.foam")
        .current_dir(dir_case) 
        .spawn();

    match paraview_result {
        Ok(_) => Ok(()), 
        Err(e) => {
            
            Err(format!(
                "No se pudo iniciar ParaView automáticamente (Error: {}). Ábrelo manualmente desde la carpeta del caso.", e
            ))
        }
    }
}

pub fn stop_meshing() {
    let _ = std::process::Command::new("killall")
        .arg("-9") 
        .arg("blockMesh")
        .arg("surfaceFeatures")
        .arg("decomposePar")
        .arg("mpirun")
        .arg("snappyHexMesh")
        .arg("reconstructPar")
        .arg("checkMesh")
        .output();
}

fn check_stop(stop: &AtomicBool) -> Result<(), Error> {
    if stop.load(Ordering::SeqCst) {
        return Err(Error::new(ErrorKind::Interrupted, "Mallado detenido por el usuario"));
    }
    Ok(())
}

fn read_cores_from_case(dir_case: &Path) -> Result<usize, Error> {
    let dict_path = dir_case.join("system").join("decomposeParDict");

    let text = match fs::read_to_string(&dict_path) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(1),
        Err(e) => return Err(e),
    };

    for line in text.lines() {
        
        if let Some(rest) = line.trim().strip_prefix("numberOfSubdomains") {
            let value = rest.split("//").next().unwrap_or("").trim().trim_end_matches(';').trim();
            if let Ok(n) = value.parse::<usize>() {
                return Ok(n.max(1));
            }
        }
    }

    Err(Error::new(
        ErrorKind::InvalidData,
        format!("No se pudo leer numberOfSubdomains en {}", dict_path.display()),
    ))
}

fn execute_command(stop: &AtomicBool, sender: &Sender<Message>, dir_case: &Path, command: &str, log_name: &str) -> Result<(), Error> {
    check_stop(stop)?;
    let _ = sender.send(Message::Command(command.to_string()));
    execute_openfoam_command(command, dir_case, log_name)?;
    Ok(())
}

pub fn run_case(dir_case: &Path, sender: &Sender<Message>, stop: &AtomicBool) -> Result<(), Error> {
    check_stop(stop)?;
    verify_openfoam_environment()?;

    let polymesh_dir = dir_case.join("constant").join("polyMesh");
    if polymesh_dir.exists() {
        println!("Preparando entorno de openFOAM...");
        fs::remove_dir_all(&polymesh_dir)?;
    }

    execute_command(stop, sender, dir_case, "blockMesh", "blockMesh.log")?;
    execute_command(stop, sender, dir_case, "surfaceFeatures", "surfaceFeatures.log")?;

    let cores = read_cores_from_case(dir_case)?;
    let physical = num_cpus::get_physical();
    if cores > physical {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            format!("El caso se generó para {} procesadores y esta máquina tiene {} físicos. Vuelve a generar los archivos con menos procesadores.", cores, physical),
        ));
    }

    if cores == 1 {
        execute_command(stop, sender, dir_case, "snappyHexMesh -overwrite", "snappyHexMesh.log")?;
    } else {
        execute_command(stop, sender, dir_case, "decomposePar -force", "decomposePar.log")?;

        let snappy_command = format!("mpirun -np {} --bind-to core --map-by core --report-bindings -mca orte_base_help_aggregate 0 snappyHexMesh -overwrite -parallel", cores);
        execute_command(stop, sender, dir_case, &snappy_command, "snappyHexMesh.log")?;

        execute_command(stop, sender, dir_case, "reconstructPar -withZero", "reconstructPar.log")?;

        clean_processors_directories(dir_case)?;
    }
    execute_command(stop, sender, dir_case, "checkMesh", "checkMesh.log")?;

    
    let _ = sender.send(Message::Progress("# Mallado finalizado exitosamente. Logs guardados.".to_string()));
    println!("Mallado finalizado exitosamente. Logs guardados.");
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::run_case;
    use super::execute_openfoam_command;
    use super::clean_processors_directories;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn test_ejecutar_comando_crea_el_log() {
        let dir_prueba = PathBuf::from("./test_comando_runner");
        fs::create_dir_all(&dir_prueba).expect("Fallo el test test_ejecutar_comando_crea_el_log");

        
        let resultado = execute_openfoam_command("blockMesh", &dir_prueba, "blockMesh.log");
        
        assert!(resultado.is_ok());
        assert!(dir_prueba.join("blockMesh.log").exists());

        fs::remove_dir_all(dir_prueba).expect("Fallo el test test_ejecutar_comando_crea_el_log");
    }

    #[test]
    fn test_run_case_limpia_polymesh_y_crea_logs() {
        use std::sync::atomic::AtomicBool;
        let dir_prueba = PathBuf::from("./test_run_case");
        let polymesh_dir = dir_prueba.join("constant").join("polyMesh");
        
        
        fs::create_dir_all(&polymesh_dir).expect("Fallo el test test_run_case_limpia_polymesh_y_crea_logs");
        assert!(polymesh_dir.exists());

        
        let resultado = run_case(&dir_prueba, &std::sync::mpsc::channel().0, &AtomicBool::new(false));
        
        assert!(resultado.is_ok());
        
        
        assert!(!polymesh_dir.exists());
        
        
        assert!(dir_prueba.join("blockMesh.log").exists());
        assert!(dir_prueba.join("snappyHexMesh.log").exists());
        assert!(dir_prueba.join("checkMesh.log").exists());

        fs::remove_dir_all(dir_prueba).expect("Fallo el test test_run_case_limpia_polymesh_y_crea_logs");
    }

    #[test]
    fn test_limpiar_carpetas_procesadores_borra_solo_lo_correcto() {
        let dir_prueba = PathBuf::from("./test_limpieza_procesadores");
        fs::create_dir_all(&dir_prueba).expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");

        
        fs::create_dir_all(dir_prueba.join("processor0")).expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");
        fs::create_dir_all(dir_prueba.join("processor1")).expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");
        fs::create_dir_all(dir_prueba.join("processor2")).expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");

        
        fs::create_dir_all(dir_prueba.join("constant")).expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");
        fs::create_dir_all(dir_prueba.join("system")).expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");
        fs::write(dir_prueba.join("snappyHexMesh.log"), "log falso").expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");

        
        let resultado = clean_processors_directories(&dir_prueba);
        assert!(resultado.is_ok());

        
        assert!(!dir_prueba.join("processor0").exists());
        assert!(!dir_prueba.join("processor1").exists());
        assert!(!dir_prueba.join("processor2").exists());
        
        assert!(dir_prueba.join("constant").exists());
        assert!(dir_prueba.join("system").exists());
        assert!(dir_prueba.join("snappyHexMesh.log").exists());

        
        fs::remove_dir_all(dir_prueba).expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");
    }


    #[test]
    #[ignore] // Usar #[ignore] para que no corra en 'cargo test' normal, sino al hacer 'cargo test -- --ignored'
    fn test_integracion_multithread_real() {
        use std::fs;
        use std::path::PathBuf;
        use crate::gui::threads::Message;
        use std::sync::atomic::AtomicBool;
        use super::run_case;

        let dir_prueba = PathBuf::from("./test_caso_paralelo");
        
        // 1. Crear directorios base de OpenFOAM
        fs::create_dir_all(dir_prueba.join("system")).expect("Fallo el test test_integracion_multithread_real");
        fs::create_dir_all(dir_prueba.join("constant/triSurface")).expect("Fallo el test test_integracion_multithread_real");

        // 2. Crear un STL ficticio (un cubo mínimo en formato ASCII)
        let stl_falso = r#"solid cube
        facet normal 0 0 -1
            outer loop
            vertex 0 0 0
            vertex 1 0 0
            vertex 1 1 0
            endloop
        endfacet
        endsolid cube"#;
        fs::write(dir_prueba.join("constant/triSurface/cube.stl"), stl_falso).expect("Fallo el test test_integracion_multithread_real");

        // 3. Escribir un decomposeParDict forzado a 2 hilos
        let decompose_dict = r#"
        FoamFile { version 2.0; format ascii; class dictionary; object decomposeParDict; }
        numberOfSubdomains 8;
        method scotch;
        "#;
        fs::write(dir_prueba.join("system/decomposeParDict"), decompose_dict).expect("Fallo el test test_integracion_multithread_real");
    
        let (sender, _) = std::sync::mpsc::channel::<Message>();
        let resultado = run_case(&dir_prueba, &sender, &AtomicBool::new(false));
        assert!(resultado.is_ok());

        let log_content = fs::read_to_string(dir_prueba.join("snappyHexMesh.log")).expect("Fallo el test: No se pudo leer el archivo snappyHexMesh.log");
        assert!(log_content.contains("nProcs : 8"));


        fs::remove_dir_all(dir_prueba).expect("Fallo el test test_integracion_multithread_real");
    }
}