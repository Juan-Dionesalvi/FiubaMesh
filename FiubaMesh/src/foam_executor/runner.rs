use crate::foam_executor::runner_errors::RunnerError;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
extern crate num_cpus;

const CMD_SHELL: &str = "bash";

// Sends SIGTERM signal to the process with pid
pub fn kill_process_group(pid: u32) {
    let _ = Command::new("kill")
        .args(["-TERM", "--", &format!("-{pid}")])
        .status();
}

// Sends SIGKILL signal to the process with pid
pub fn force_kill_process_group(pid: u32) {
    let _ = Command::new("kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .status();
}

pub fn verify_openfoam_environment(openfoam_environment: &Path) -> Result<(), RunnerError> {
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

// Removes the content from the polymesh directory
pub fn clean_polymesh(dir_case: &Path) -> Result<(), RunnerError> {
    let polymesh_dir = dir_case.join("constant").join("polyMesh");
    if polymesh_dir.exists() {
        fs::remove_dir_all(&polymesh_dir)?;
    }
    Ok(())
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

pub fn execute_openfoam_command(
    command: &str,
    dir_case: &Path,
    openfoam_environment: &Path,
    log_name: &str,
    dict_name: &str,
    stop_flag: &AtomicBool,
    running_pid: &Mutex<Option<u32>>,
) -> Result<(), RunnerError> {
    if stop_flag.load(Ordering::SeqCst) {
        return Err(RunnerError::StoppedByUser);
    }

    verify_dictionaries(dir_case, dict_name)?;

    fs::create_dir_all(dir_case.join("logs")).map_err(|error| RunnerError::Io(error))?;

    let log_path = dir_case.join("logs").join(log_name);
    let log_file = File::create(log_path)?;

    let bash_instruction = format!(r#"source "$1" && exec {command}"#);

    let stdout_log = log_file.try_clone()?;
    let stderr_log = log_file;

    let mut child = Command::new(CMD_SHELL)
        .arg("-c")
        .arg(&bash_instruction)
        .arg("_")
        .arg(openfoam_environment)
        .current_dir(dir_case)
        .stdout(Stdio::from(stdout_log))
        .stderr(Stdio::from(stderr_log))
        .process_group(0)
        .spawn()?;

    let pid = child.id();
    *running_pid.lock().unwrap_or_else(|e| e.into_inner()) = Some(pid);

    if stop_flag.load(Ordering::SeqCst) {
        kill_process_group(pid);
    }

    let status = child.wait()?;
    *running_pid.lock().unwrap_or_else(|e| e.into_inner()) = None;

    if stop_flag.load(Ordering::SeqCst) {
        return Err(RunnerError::StoppedByUser);
    }

    if status.success() {
        Ok(())
    } else {
        Err(RunnerError::CommandFailed(command.to_string()))
    }
}

pub fn read_cores_from_case(dir_case: &Path) -> Result<usize, RunnerError> {
    let dict_path = dir_case.join("system").join("decomposeParDict");

    let text = match fs::read_to_string(&dict_path) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(1),
        Err(e) => return Err(e.into()),
    };

    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("numberOfSubdomains") {
            let value = rest
                .split("//")
                .next()
                .unwrap_or("")
                .trim()
                .trim_end_matches(';')
                .trim();
            if let Ok(n) = value.parse::<usize>() {
                return Ok(n.max(1));
            }
        }
    }

    Err(RunnerError::InvalidDecomposeParDict(dict_path))
}

// Raises an error if the specified number of cores is greater than the number of cores on the computer.
pub fn verify_cpus_number(cores: usize) -> Result<(), RunnerError> {
    let physical = num_cpus::get_physical();
    if cores > physical {
        return Err(RunnerError::TooManyCores {
            requested: cores,
            physical,
        });
    }
    Ok(())
}

// delete the directories whose names begin with processor
pub fn clean_processors_directories(dir_case: &Path) -> Result<(), RunnerError> {
    for entry in fs::read_dir(dir_case)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && name.starts_with("processor")
        {
            fs::remove_dir_all(&path)?;
        }
    }
    Ok(())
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

// Locates and opens ParaView loading an OpenFOAM case.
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

#[cfg(test)]
mod tests {
    use super::clean_processors_directories;
    use super::execute_openfoam_command;
    use std::fs;
    use std::path::Path;
    use std::path::PathBuf;
    use std::sync::Mutex;

    struct DirTemporal(PathBuf);

    impl DirTemporal {
        fn new(ruta: &str) -> Self {
            let path = PathBuf::from(ruta);
            let _ = fs::remove_dir_all(&path); // Limpia restos de corridas previas abortadas
            fs::create_dir_all(&path).expect("No se pudo crear el directorio temporal");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for DirTemporal {
        fn drop(&mut self) {
            // Se usa `let _ =` y no `.expect()` porque hacer panic dentro de otro panic aborta el proceso
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_ejecutar_comando_crea_el_log() {
        let stop_flag = std::sync::atomic::AtomicBool::new(false);
        let running_pid = Mutex::new(None);

        let temp = DirTemporal::new("./test_comando_runner");
        let dir_prueba = temp.path();
        let system_dir = dir_prueba.join("system");
        let logs_dir = dir_prueba.join("logs");

        fs::create_dir_all(&system_dir).expect("No se pudo crear system/");
        fs::create_dir_all(&logs_dir).expect("No se pudo crear system/");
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

        assert!(logs_dir.join("blockMesh.log").exists());

        fs::remove_dir_all(dir_prueba).expect("No se pudo limpiar dir_prueba");
    }

    #[test]
    fn test_limpiar_carpetas_procesadores_borra_solo_lo_correcto() {
        let temp = DirTemporal::new("./test_limpieza_procesadores");
        let dir_prueba = temp.path();

        fs::create_dir_all(&dir_prueba)
            .expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");

        fs::create_dir_all(dir_prueba.join("processor0"))
            .expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");
        fs::create_dir_all(dir_prueba.join("processor1"))
            .expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");
        fs::create_dir_all(dir_prueba.join("processor2"))
            .expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");

        fs::create_dir_all(dir_prueba.join("constant"))
            .expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");
        fs::create_dir_all(dir_prueba.join("system"))
            .expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");
        fs::write(dir_prueba.join("snappyHexMesh.log"), "log falso")
            .expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");

        let result = clean_processors_directories(&dir_prueba);
        assert!(result.is_ok());

        assert!(!dir_prueba.join("processor0").exists());
        assert!(!dir_prueba.join("processor1").exists());
        assert!(!dir_prueba.join("processor2").exists());

        assert!(dir_prueba.join("constant").exists());
        assert!(dir_prueba.join("system").exists());
        assert!(dir_prueba.join("snappyHexMesh.log").exists());

        fs::remove_dir_all(dir_prueba)
            .expect("Fallo el test test_limpiar_carpetas_procesadores_borra_solo_lo_correcto");
    }
}
