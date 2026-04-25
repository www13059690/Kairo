use crate::infra::error::{AppError, Result};
use crate::model::config::AppConfig;
use directories::ProjectDirs;
use std::path::PathBuf;

/// Returns the default config directory for this application.
pub fn config_dir() -> PathBuf {
    ProjectDirs::from("", "", "qdrant-cli")
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Returns the default data directory for this application (history, etc.).
pub fn data_dir() -> PathBuf {
    ProjectDirs::from("", "", "qdrant-cli")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Returns the default config file path.
pub fn default_config_path() -> PathBuf {
    config_dir().join("config.toml")
}

/// Load configuration from a file. If the file doesn't exist, return defaults.
pub fn load_config(path: Option<&std::path::Path>) -> Result<AppConfig> {
    let path = path.map(PathBuf::from).unwrap_or_else(default_config_path);
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let content = std::fs::read_to_string(&path)?;
    let config: AppConfig = toml::from_str(&content)
        .map_err(|e| AppError::Config(format!("无法解析配置文件: {e}")))?;
    Ok(config)
}

/// Save configuration to a file, creating parent directories if needed.
pub fn save_config(config: &AppConfig, path: Option<&std::path::Path>) -> Result<()> {
    let path = path.map(PathBuf::from).unwrap_or_else(default_config_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = toml::to_string_pretty(config)
        .map_err(|e| AppError::Config(format!("无法序列化配置: {e}")))?;
    std::fs::write(&path, content)?;
    Ok(())
}
