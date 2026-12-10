use std::fs::{self, File};
use std::sync::mpsc::Sender;
use crate::kernel::kernel::Message;
use crate::foam::runner_errors::RunnerError; 
use std::path::Path;
use std::process::{Command, Stdio};
use std::io::ErrorKind;
use std::sync::atomic::{AtomicBool, Ordering};
extern crate num_cpus;


const CMD_SHELL: &str = "bash";

fn verify_dictionaries(dir_case: &Path, dict_name: &str) -> Result<(), RunnerError> {
    let system_dir = dir_case.join("system");

    for name in ["controlDict", dict_name] {
        let path = system_dir.join(name);
        if !path.is_file() {
            return Err(RunnerError::MissingDictionary(name.to_string()));
        }
    }
    Ok(())
}


fn execute_openfoam_command(command: &str, dir_case: &Path, openfoam_environment: &Path, log_name: &str, dict_name: &str) -> Result<(), RunnerError> {
    println!("Ejecutando {}...", command);
    verify_dictionaries(dir_case, dict_name)?;
    
    let log_path = dir_case.join(log_name);
    let log_file = File::create(log_path)?;

    
    let bash_instruction = format!("source {} && {}", openfoam_environment.display().to_string(), command);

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
        Err(RunnerError::CommandFailed(command.to_string()))
    }
}

pub fn clean_processors_directories(dir_case: &Path) -> Result<(), RunnerError> {
    
    for entry in fs::read_dir(dir_case)? {
        let entry = entry?;
        let path = entry.path();
        
        if path.is_dir()
            
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
                
                && name.starts_with("processor") {
                    fs::remove_dir_all(&path)?;
                }
    }
    Ok(())
}

fn verify_openfoam_environment(openfoam_environment: &Path) -> Result<(), RunnerError> {
if !openfoam_environment.is_file() {
        return Err(RunnerError::OpenFoamNotFound);
    }

    let output = Command::new("bash")
        .env_remove("WM_PROJECT_VERSION")
        .arg("-c")
        .arg(r#"source "$1" >/dev/null 2>&1 && printf '%s' "$WM_PROJECT_VERSION""#)
        .arg("_")
        .arg(openfoam_environment)
        .output()?;

    if !output.status.success() {
        return Err(RunnerError::OpenFoamNotFound);
    }

    let version = String::from_utf8_lossy(&output.stdout).trim().to_string();

    if version == "14" || version.starts_with("14.") {
        Ok(())
    } else if version.is_empty() {
        Err(RunnerError::OpenFoamNotFound)
    } else {
        Err(RunnerError::UnsupportedOpenFoamVersion(version))
    }
}

fn run_sh(cmd: &str) -> Option<String> {
    let out = Command::new("sh").arg("-c").arg(cmd).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn find_paraview() -> Option<String> {
    run_sh("command -v paraview")
        .or_else(|| run_sh(r#"find / -xdev \( -path /proc -o -path /sys -o -path /dev -o -path /run -o -path /snap -o -path /tmp -o -path /home \) -prune -o -type f -ipath '*/bin/paraview' -perm -u+x -print 2>/dev/null | sort -V | tail -n 1"#))
        .or_else(|| run_sh(r#"find /home -type f -ipath '*/bin/paraview' -perm -u+x 2>/dev/null | sort -V | tail -n 1"#))
}

pub fn open_paraview(dir_case: &Path) -> Result<(), RunnerError> {
    let foam_created = File::create(dir_case.join("malla.foam")).is_ok();

    let paraview = find_paraview().ok_or(RunnerError::ParaviewNotFound)?;

    let mut cmd = Command::new(paraview);

    if foam_created {
        cmd.arg("malla.foam").current_dir(dir_case);
    }

    cmd.spawn().map_err(RunnerError::CannotLaunchParaview)?;

    Ok(())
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

fn check_stop(stop: &AtomicBool) -> Result<(), RunnerError> {
    if stop.load(Ordering::SeqCst) {
        return Err(RunnerError::StoppedByUser);
    }
    Ok(())
}

fn read_cores_from_case(dir_case: &Path) -> Result<usize, RunnerError> {
    let dict_path = dir_case.join("system").join("decomposeParDict");

    let text = match fs::read_to_string(&dict_path) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(1),
        Err(e) => return Err(e.into()),
    };

    for line in text.lines() {
        
        if let Some(rest) = line.trim().strip_prefix("numberOfSubdomains") {
            let value = rest.split("//").next().unwrap_or("").trim().trim_end_matches(';').trim();
            if let Ok(n) = value.parse::<usize>() {
                return Ok(n.max(1));
            }
        }
    }

    Err(RunnerError::InvalidDecomposeParDict(dict_path))
}

fn execute_command(
    stop: &AtomicBool, 
    sender: &Sender<Message>, 
    dir_case: &Path, 
    openfoam_environment: &Path,
    command: &str, 
    log_name: &str,
    dict_name: &str
) -> Result<(), RunnerError> {
    check_stop(stop)?;
    let _ = sender.send(Message::Command(command.to_string()));

    match execute_openfoam_command(command, dir_case, openfoam_environment, log_name, dict_name) {
        Ok(()) => Ok(()),
        Err(_) if stop.load(Ordering::SeqCst) => Err(RunnerError::StoppedByUser),
        Err(e) => Err(e),
    }
}
    
pub fn run_case(dir_case: &Path, openfoam_environment: &Path, sender: &Sender<Message>, stop: &AtomicBool) -> Result<(), RunnerError> {
    check_stop(stop)?;
    verify_openfoam_environment(openfoam_environment)?;

    let polymesh_dir = dir_case.join("constant").join("polyMesh");
    if polymesh_dir.exists() {
        println!("Preparando entorno de openFOAM...");
        fs::remove_dir_all(&polymesh_dir)?;
    }

    execute_command(stop, sender, dir_case, openfoam_environment, "blockMesh", "blockMesh.log", "blockMeshDict")?;
    execute_command(stop, sender, dir_case, openfoam_environment, "surfaceFeatures", "surfaceFeatures.log", "surfaceFeaturesDict")?;

    let cores = read_cores_from_case(dir_case)?;
    let physical = num_cpus::get_physical();
    if cores > physical {
        return Err(RunnerError::TooManyCores { requested: cores, physical });
    }

    if cores == 1 {
        execute_command(stop, sender, dir_case, openfoam_environment, "snappyHexMesh -overwrite", "snappyHexMesh.log", "snappyHexMeshDict")?;
    } else {
        execute_command(stop, sender, dir_case, openfoam_environment, "decomposePar -force", "decomposePar.log", "decomposeParDict")?;

        let snappy_command = format!("mpirun -np {} --bind-to core --map-by core --report-bindings -mca orte_base_help_aggregate 0 snappyHexMesh -overwrite -parallel", cores);
        execute_command(stop, sender, dir_case, openfoam_environment, &snappy_command, "snappyHexMesh.log", "snappyHexMeshDict")?;

        execute_command(stop, sender, dir_case, openfoam_environment, "reconstructPar -withZero", "reconstructPar.log", "decomposeParDict")?;

        clean_processors_directories(dir_case)?;
    }
    execute_command(stop, sender, dir_case, openfoam_environment, "checkMesh", "checkMesh.log", "meshQualityDict")?;
    
    let _ = sender.send(Message::Progress("# Mallado finalizado exitosamente. Logs guardados.".to_string()));
    println!("Mallado finalizado exitosamente. Logs guardados.");
    
    Ok(())
}

pub fn run_case_openfoam(dir_case: &Path, openfoam_environment: &Path) -> Result<(), RunnerError> {
    verify_openfoam_environment(openfoam_environment)?;

    let polymesh_dir = dir_case.join("constant").join("polyMesh");
    if polymesh_dir.exists() {
        fs::remove_dir_all(&polymesh_dir)?;
    }

    execute_openfoam_command("blockMesh", dir_case, openfoam_environment,"blockMesh.log", "blockMeshDict")?;
    execute_openfoam_command("surfaceFeatures", dir_case, openfoam_environment,"surfaceFeatures.log", "surfaceFeaturesDict")?;

    let cores = read_cores_from_case(dir_case)?;
    let physical = num_cpus::get_physical();
    if cores > physical {
        return Err(RunnerError::TooManyCores { requested: cores, physical });
    }

    if cores == 1 {
        execute_openfoam_command("snappyHexMesh -overwrite", dir_case, openfoam_environment, "snappyHexMesh.log", "snappyHexMeshDict")?;
    } else {
        execute_openfoam_command("decomposePar -force", dir_case, openfoam_environment,"decomposePar.log", "decomposeParDict")?;

        let snappy_command = format!("mpirun -np {} --bind-to core --map-by core --report-bindings -mca orte_base_help_aggregate 0 snappyHexMesh -overwrite -parallel", cores);
        execute_openfoam_command(&snappy_command, dir_case, openfoam_environment,"snappyHexMesh.log", "snappyHexMeshDict")?;

        execute_openfoam_command("reconstructPar -withZero", dir_case, openfoam_environment,"reconstructPar.log", "decomposeParDict")?;

        clean_processors_directories(dir_case)?;
    }

    execute_openfoam_command("checkMesh", dir_case, openfoam_environment,"checkMesh.log", "meshQualityDict")?;

    
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use super::execute_openfoam_command;
    use super::clean_processors_directories;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn test_ejecutar_comando_crea_el_log() {
        let dir_prueba = PathBuf::from("./test_comando_runner");
        let system_dir = dir_prueba.join("system");
        
        fs::create_dir_all(&system_dir).expect("No se pudo crear system/");
        fs::write(system_dir.join("controlDict"), "").expect("No se pudo crear controlDict");
        fs::write(system_dir.join("blockMeshDict"), "").expect("No se pudo crear blockMeshDict");
    
        let _ = execute_openfoam_command(
            "blockMesh",
            &dir_prueba,
            Path::new("/opt/openfoam14/etc/bashrc"),
            "blockMesh.log",
            "blockMeshDict",
        );
    
        assert!(dir_prueba.join("blockMesh.log").exists());
    
        fs::remove_dir_all(dir_prueba).expect("No se pudo limpiar dir_prueba");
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

        
        let result = clean_processors_directories(&dir_prueba);
        assert!(result.is_ok());

        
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
        let result = run_case(&dir_prueba, Path::new("/opt/openfoam14/etc/bashrc"), &sender, &AtomicBool::new(false));
        assert!(result.is_ok());

        let log_content = fs::read_to_string(dir_prueba.join("snappyHexMesh.log")).expect("Fallo el test: No se pudo leer el archivo snappyHexMesh.log");
        assert!(log_content.contains("nProcs : 8"));


        fs::remove_dir_all(dir_prueba).expect("Fallo el test test_integracion_multithread_real");
    }
}