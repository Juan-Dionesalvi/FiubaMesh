use std::fs::{self, File};
use crate::foam::runner_errors::RunnerError; 
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::io::ErrorKind;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::sync::atomic::{AtomicBool, Ordering};
extern crate num_cpus;


const CMD_SHELL: &str = "bash";


pub fn kill_process_group(pid: u32) {
    let _ = Command::new("kill")
        .args(["-TERM", "--", &format!("-{pid}")])
        .status();
}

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


fn execute_openfoam_command(
    command: &str,
    dir_case: &Path,
    openfoam_environment: &Path,
    log_name: &str,
    dict_name: &str,
    stop_flag: &AtomicBool,
    running_pid: &Mutex<Option<u32>>,
) -> Result<(), RunnerError> {
    if stop_flag.load(Ordering::SeqCst) {
        return Ok(());
    }

    println!("Ejecutando {}...", command);
    verify_dictionaries(dir_case, dict_name)?;

    let log_path = dir_case.join(log_name);
    let log_file = File::create(log_path)?;

    let bash_instruction = format!("source {} && {}", openfoam_environment.display(), command);

    let stdout_log = log_file.try_clone()?;
    let stderr_log = log_file;

    let mut child = Command::new(CMD_SHELL)
        .arg("-c")
        .arg(&bash_instruction)
        .current_dir(dir_case)
        .stdout(Stdio::from(stdout_log))
        .stderr(Stdio::from(stderr_log))
        .process_group(0) 
        .spawn()?;

    let pid = child.id();
    *running_pid.lock().unwrap_or_else(|e| e.into_inner()) = Some(pid);
    
    if stop_flag.load(Ordering::SeqCst) {
        if running_pid.lock().unwrap_or_else(|e| e.into_inner()).take().is_some() {
            kill_process_group(pid);
        }
    }
        
    let status = child.wait()?;
    *running_pid.lock().unwrap_or_else(|e| e.into_inner()) = None;

    if stop_flag.load(Ordering::SeqCst) {
        return Ok(());
    }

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

pub fn run_case_openfoam(
    dir_case: &Path,
    openfoam_environment: &Path,
    stop_flag: &AtomicBool,
    running_pid: &Mutex<Option<u32>>,
) -> Result<(), RunnerError> {
    verify_openfoam_environment(openfoam_environment)?;

    let polymesh_dir = dir_case.join("constant").join("polyMesh");
    if polymesh_dir.exists() {
        fs::remove_dir_all(&polymesh_dir)?;
    }

    execute_openfoam_command("blockMesh", dir_case, openfoam_environment, "blockMesh.log", "blockMeshDict", stop_flag, running_pid)?;
    execute_openfoam_command("surfaceFeatures", dir_case, openfoam_environment, "surfaceFeatures.log", "surfaceFeaturesDict", stop_flag, running_pid)?;

    if stop_flag.load(Ordering::SeqCst) {
        return Ok(());
    }

    let cores = read_cores_from_case(dir_case)?;
    let physical = num_cpus::get_physical();
    if cores > physical {
        return Err(RunnerError::TooManyCores { requested: cores, physical });
    }

    if cores == 1 {
        execute_openfoam_command("snappyHexMesh -overwrite", dir_case, openfoam_environment, "snappyHexMesh.log", "snappyHexMeshDict", stop_flag, running_pid)?;
    } else {
        execute_openfoam_command("decomposePar -force", dir_case, openfoam_environment, "decomposePar.log", "decomposeParDict", stop_flag, running_pid)?;

        let snappy_command = format!("mpirun -np {} --bind-to core --map-by core --report-bindings -mca orte_base_help_aggregate 0 snappyHexMesh -overwrite -parallel", cores);
        execute_openfoam_command(&snappy_command, dir_case, openfoam_environment, "snappyHexMesh.log", "snappyHexMeshDict", stop_flag, running_pid)?;

        execute_openfoam_command("reconstructPar -withZero", dir_case, openfoam_environment, "reconstructPar.log", "decomposeParDict", stop_flag, running_pid)?;

        clean_processors_directories(dir_case)?;
    }

    execute_openfoam_command("checkMesh", dir_case, openfoam_environment, "checkMesh.log", "meshQualityDict", stop_flag, running_pid)?;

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
        let stop_flag = std::sync::atomic::AtomicBool::new(false);
        let running_pid = Mutex::new(None);
        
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
            &stop_flag,
            &running_pid,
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
}