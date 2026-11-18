use std::fs::{self, File};
use std::sync::mpsc::Sender;
use std::path::Path;
use std::process::{Command, Stdio};
use std::io::Error;
extern crate num_cpus;


#[cfg(test)]
const CMD_SHELL: &str = "echo";

#[cfg(not(test))]
const CMD_SHELL: &str = "bash";


fn ejecutar_comando_openfoam(comando: &str, dir_case: &Path, nombre_log: &str) -> Result<(), Error> {
    println!("Ejecutando {}...", comando);

    
    let ruta_log = dir_case.join(nombre_log);
    let log_file = File::create(ruta_log)?;

    
    let instruccion_bash = format!("source /opt/openfoam14/etc/bashrc && {}", comando);

    let stdout_log = log_file.try_clone()?;
    let stderr_log = log_file;

    let status = Command::new(CMD_SHELL)
        .arg("-c")
        .arg(&instruccion_bash)
        .current_dir(dir_case) // dir de donde openFoam agarra el case
        .stdout(Stdio::from(stdout_log)) 
        .stderr(Stdio::from(stderr_log))              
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


#[cfg(test)]
pub fn verificar_entorno_openfoam() -> Result<(), std::io::Error> {
    Ok(())
}

#[cfg(not(test))]
pub fn verificar_entorno_openfoam() -> Result<(), std::io::Error> {

    
    let instruccion = "source /opt/openfoam14/etc/bashrc && echo $WM_PROJECT_VERSION";
    
    
    let output = Command::new("bash")
        .arg("-c")
        .arg(instruccion)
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
    let archivo_foam = dir_case.join("malla.foam");
    if let Err(e) = File::create(&archivo_foam) {
        return Err(format!("No se pudo crear el archivo malla.foam: {}", e));
    }


    let resultado_paraview = std::process::Command::new("paraview")
        .arg("malla.foam")
        .current_dir(dir_case) 
        .spawn();

    match resultado_paraview {
        Ok(_) => Ok(()), 
        Err(e) => {
            
            Err(format!(
                "No se pudo iniciar ParaView automáticamente (Error: {}). Ábrelo manualmente desde la carpeta del caso.", e
            ))
        }
    }
}

pub fn detener_mallado() {
    let _ = std::process::Command::new("killall")
        .arg("-9") 
        .arg("mpirun")
        .arg("snappyHexMesh")
        .arg("blockMesh")
        .output();
}

pub fn run_case(dir_case: &Path,sender: &Sender<String>) -> Result<(), Error> {
    
    verificar_entorno_openfoam()?;

    let polymesh_dir = dir_case.join("constant").join("polyMesh");
    if polymesh_dir.exists() {
        println!("Preparando entorno de openFOAM...");
        fs::remove_dir_all(&polymesh_dir)?;
    }

    //let inicio_timer = Instant::now(); 
    let _ = sender.send("CMD: blockMesh".to_string());  
    ejecutar_comando_openfoam("blockMesh", dir_case, "blockMesh.log")?;
    
    let _ = sender.send("CMD: surfaceFeatures".to_string());
    ejecutar_comando_openfoam("surfaceFeatures", dir_case, "surfaceFeature.log")?;

    let _ = sender.send("CMD: decomposePar -force".to_string());
    ejecutar_comando_openfoam("decomposePar -force", dir_case, "decomposePar.log")?;
    
    let num_cores = num_cpus::get_physical();
    
    
    let comando_snappy = format!("mpirun -np {} --bind-to core --map-by core --report-bindings -mca orte_base_help_aggregate 0 snappyHexMesh -overwrite -parallel", num_cores);
    
    let _ = sender.send(format!("CMD: {}", comando_snappy));
    //let _ = sender.send("CMD: #  mpirun divide la malla entre varios procesadores".to_string());
    ejecutar_comando_openfoam(&comando_snappy, dir_case, "snappyHexMesh.log")?;

    let _ = sender.send("CMD: reconstructPar -constant".to_string());
    
    ejecutar_comando_openfoam("reconstructPar -withZero", dir_case, "reconstructPar.log")?;

    limpiar_carpetas_procesadores(dir_case)?;
    
    let _ = sender.send("CMD: checkMesh".to_string());
    ejecutar_comando_openfoam("checkMesh", dir_case, "checkMesh.log")?;
    
    let _ = sender.send("CMD: # Mallado finalizado exitosamente. Logs guardados.".to_string());
    println!("Mallado finalizado exitosamente. Logs guardados.");
    //println!("✅ snappyHexMesh terminó en {:.2} segundos.", duracion_snappy.as_secs_f64());
    //println!("✅ Tiempo total de ejecución: {:.2} segundos.", duracion_total.as_secs_f64());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::run_case;
    use super::ejecutar_comando_openfoam;
    use super::limpiar_carpetas_procesadores;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn test_ejecutar_comando_crea_el_log() {
        let dir_prueba = PathBuf::from("./test_comando_runner");
        fs::create_dir_all(&dir_prueba).expect("Fallo el test test_ejecutar_comando_crea_el_log");

        
        let resultado = ejecutar_comando_openfoam("blockMesh", &dir_prueba, "blockMesh.log");
        
        assert!(resultado.is_ok());
        assert!(dir_prueba.join("blockMesh.log").exists());

        fs::remove_dir_all(dir_prueba).expect("Fallo el test test_ejecutar_comando_crea_el_log");
    }

    #[test]
    fn test_run_case_limpia_polymesh_y_crea_logs() {
        let dir_prueba = PathBuf::from("./test_run_case");
        let polymesh_dir = dir_prueba.join("constant").join("polyMesh");
        
        
        fs::create_dir_all(&polymesh_dir).expect("Fallo el test test_run_case_limpia_polymesh_y_crea_logs");
        assert!(polymesh_dir.exists());

        
        let resultado = run_case(&dir_prueba, &std::sync::mpsc::channel().0);
        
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

        
        let resultado = limpiar_carpetas_procesadores(&dir_prueba);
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

    

    
    let (sender, receiver) = std::sync::mpsc::channel::<String>();
    let resultado = run_case(&dir_prueba, &sender);
    assert!(resultado.is_ok());

    let log_content = fs::read_to_string(dir_prueba.join("snappyHexMesh.log")).expect("Fallo el test: No se pudo leer el archivo snappyHexMesh.log");
    assert!(log_content.contains("nProcs : 8"));

    // Limpieza
    fs::remove_dir_all(dir_prueba).expect("Fallo el test test_integracion_multithread_real");
}
}