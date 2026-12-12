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
    pub stl_path: Option<String>,
    pub case_directory: Option<PathBuf>,
    pub openfoam_environment: Option<PathBuf>,
    pub zoom: Option<f32>,
    
    #[serde(skip)]
    has_stored_zoom: bool,
}

impl AppConfiguration {
    
    // Returns the path in wich to store the persistence file
    fn get_configuration_path() -> Result<PathBuf, String> {
        let project_path = ProjectDirs::from("", "", "FiubaMesh")
            .ok_or("No se pudo determinar el directorio de configuración del usuario")?;

        Ok(project_path.config_dir().join("config.toml"))
    }

    // Retreives the stored state.
    // If no persistence file is found, all attributes are constructed with their default values.
    pub fn load_configuration() -> Self {
        let Ok(configuration_path) = Self::get_configuration_path() else {
            return Self::default();
        };

        let Ok(content) = fs::read_to_string(configuration_path) else {
            return Self::default();
        };

        match toml::from_str::<Self>(&content) {
            Ok(mut configuration) => {
                configuration.has_stored_zoom = configuration.zoom.is_some();
                
                if let Some(settings) = &mut configuration.advanced_settings {
                    settings.restore_after_load();
                }
                
                configuration
            },
            Err(_) => Self::default(),
        }
    }

    // Stores the current configuration in the persistence file.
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

    // Returns the current workspace directory.
    // If there is no current workspace, it uses either the documents or home directory, followed by 'FiubaMesh'
    pub fn get_workspace_directory(&self) -> PathBuf {
        match &self.workspace_directory {
            Some(directory) => directory.to_path_buf(),
            None => {
                let recommended_path = match dirs::document_dir().or_else(dirs::home_dir) {
                    Some(path) => path,
                    None => ".".into(),
                };

                recommended_path.join("FiubaMesh")
            }
        }
    }
    
    // Returns the current case directory.
    // By default, it is the workspace directory followed by 'case_openfoam'
    pub fn get_case_directory(&self) -> PathBuf {
        match &self.case_directory {
            Some(path) => path.clone(),
            None => self.get_workspace_directory().join("case_openfoam"),
        }
    }
    
    // Returns the stored advanced settings (if found).
    pub fn get_advanced_settings(&self) -> AdvancedSettings {
        match &self.advanced_settings {
            Some(settings) => settings.clone(),
            None => AdvancedSettings::default(),
        }
    }

    // Returns the stored program parameters (if found).
    pub fn get_parameters(&self) -> Parameters {
        match &self.parameters {
            Some(params) => params.clone(),
            None => Parameters::default(),
        }
    }

    // Returns the stored STL path.
    // Returns an empty string if no path is found.
    pub fn get_stl_path(&self) -> String {
        match &self.stl_path {
            Some(path) => path.clone(),
            None => String::new(),
        }
    }
    
    // Returns the stored OpenFOAM environment.
    // Returns '/opt/openfoam14/etc/bashrc' if no path is found.
    pub fn get_openfoam_environment(&self) -> PathBuf {
        match &self.openfoam_environment {
            Some(path) => path.clone(),
            None => "/opt/openfoam14/etc/bashrc".into(),
        }
    }
    
    // If there is a stored zoom, it returns it just once.
    pub fn has_stored_zoom(&mut self) -> Option<f32> {
        if self.has_stored_zoom {
            self.has_stored_zoom = false;
            return self.zoom;
        }
        
        None
    }
}
