use crate::gui::advanced_settings::AdvancedSettings;
use crate::gui::parameters::Parameters;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfiguration {
    pub workspace_directory: Option<PathBuf>,
    pub advanced_settings: Option<AdvancedSettings>,
    pub parameters: Option<Parameters>,
    pub path_stl: Option<String>,
    pub current_case_directory: Option<PathBuf>,
    pub openfoam_environment: Option<PathBuf>,
    pub zoom: Option<f32>,
}

impl AppConfiguration {
    fn get_configuration_path() -> Result<PathBuf, String> {
        let project_path = ProjectDirs::from("", "", "FiubaMesh")
            .ok_or("No se pudo determinar el directorio de configuración del usuario")?;

        Ok(project_path.config_dir().join("config.toml"))
    }

    pub fn load_configuration() -> Self {
        let Ok(configuration_path) = Self::get_configuration_path() else {
            return Self::default();
        };

        let Ok(content) = fs::read_to_string(configuration_path) else {
            return Self::default();
        };

        match toml::from_str(&content) {
            Ok(configuration) => configuration,
            Err(_) => Self::default(),
        }
    }

    pub fn save_configuration(&self) -> Result<(), String> {
        let configuration_path = Self::get_configuration_path()?;

        if let Some(parent) = configuration_path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                format!("No fue posible crear la carpeta de configuración: {error}")
            })?;
        }

        let content = toml::to_string_pretty(self)
            .map_err(|error| format!("Ocurrió un error parseando la configuración: {error}"))?;

        fs::write(&configuration_path, content)
            .map_err(|error| format!("No fue posible guardar la configuración: {error}"))
    }

    pub fn get_workspace_directory(&self) -> PathBuf {
        match &self.workspace_directory {
            Some(directory) => directory.to_path_buf(),
            None => ".".into(),
        }
    }

    pub fn get_advanced_settings(&self) -> AdvancedSettings {
        match &self.advanced_settings {
            Some(settings) => settings.clone(),
            None => AdvancedSettings::default(),
        }
    }

    pub fn get_parameters(&self) -> Parameters {
        match &self.parameters {
            Some(params) => params.clone(),
            None => Parameters::default(),
        }
    }

    pub fn get_path_stl(&self) -> String {
        match &self.path_stl {
            Some(path) => path.clone(),
            None => String::new(),
        }
    }

    pub fn get_current_case_directory(&self) -> PathBuf {
        match &self.current_case_directory {
            Some(path) => path.clone(),
            None => self.get_workspace_directory().join("/case_openfoam"),
        }
    }

    pub fn get_openfoam_environment(&self) -> PathBuf {
        match &self.openfoam_environment {
            Some(path) => path.clone(),
            None => "/opt/openfoam14/etc/bashrc".into(),
        }
    }

    pub fn get_zoom(&self) -> f32 {
        match self.zoom {
            Some(result) => result,
            None => 0.7,
        }
    }
}
