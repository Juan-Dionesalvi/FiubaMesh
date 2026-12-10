use crate::kernel::kernel::Kernel;
use crate::gui::parameters::Parameters;
use crate::gui::advanced_settings::AdvancedSettings;
use std::path::PathBuf;
use std::fs;
use serde::{Deserialize, Serialize};
use directories::ProjectDirs;   


#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfiguration {
    pub workspace_directory: Option<PathBuf>,
    pub advanced_settings: Option<AdvancedSettings>,
    pub parameters: Option<Parameters>,
    pub path_stl: Option<String>,
    pub current_case_directory: Option<PathBuf>,
    pub openfoam_environment: Option<PathBuf>,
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
            fs::create_dir_all(parent)
                .map_err(|error| format!("No fue posible crear la carpeta de configuración: {error}"))?;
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
    
    pub fn try_to_update_workspace_directory(&mut self, new_workspace: PathBuf) -> Result<bool, String> {
        let previous_value = std::mem::replace(&mut self.workspace_directory, Some(new_workspace));
        
        if let Err(error) = self.save_configuration() {
            self.workspace_directory = previous_value;
            return Err(format!("No fue posible actualizar la carpeta de trabajo: {error}"));
        }
        
        Ok(true)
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
    
    pub fn try_to_update_current_case_directory(&mut self, new_directory: PathBuf, kernel: &mut Kernel) -> Result<bool, String> {
        let previous_value = std::mem::replace(&mut self.current_case_directory, Some(new_directory.clone()));
        
        if let Err(error) = self.save_configuration() {
            self.current_case_directory = previous_value;
            return Err(format!("No fue posible actualizar la carpeta de caso: {error}"));
        }
        
        kernel.set_case_directory(new_directory);
        
        Ok(true)
    }
    
    pub fn get_openfoam_environment(&self) -> PathBuf {
        match &self.openfoam_environment {
            Some(path) => path.clone(),
            None => "/opt/openfoam14/etc/bashrc".into(),
        }
    }
    
    pub fn try_to_update_openfoam_environment(&mut self, new_directory: PathBuf, kernel: &mut Kernel) -> Result<bool, String> {
        let previous_value = std::mem::replace(&mut self.openfoam_environment, Some(new_directory.clone()));
        
        if let Err(error) = self.save_configuration() {
            self.openfoam_environment = previous_value;
            return Err(format!("No fue posible actualizar el entorno de OpenFOAM: {error}"));
        }
        
        kernel.set_openfoam_environment(new_directory);
        
        Ok(true)
    }
}