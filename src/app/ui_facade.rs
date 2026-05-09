use crate::infra::config::default_sources_path;
use crate::infra::error::{AppError, Result};
use crate::model::config::{AppConfig, Source, SourcesConfig};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct UiContext {
    pub config_path: Option<PathBuf>,
    pub sources_path: PathBuf,
    pub crawl_output_dir: PathBuf,
}

impl UiContext {
    pub fn from_config(
        config: &AppConfig,
        config_path: Option<&Path>,
        sources_path: Option<PathBuf>,
    ) -> Self {
        Self {
            config_path: config_path.map(PathBuf::from),
            sources_path: sources_path.unwrap_or_else(|| default_sources_path(config_path)),
            crawl_output_dir: PathBuf::from(&config.crawl.output_dir),
        }
    }
}

pub fn load_sources_file(path: &Path) -> Result<SourcesConfig> {
    if !path.exists() {
        return Ok(SourcesConfig {
            sources: Vec::new(),
        });
    }

    let content = std::fs::read_to_string(path)?;
    toml::from_str(&content).map_err(|e| AppError::Config(format!("无法解析 sources.toml: {e}")))
}

pub fn save_sources_file(path: &Path, sources: &[Source]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let config = SourcesConfig {
        sources: sources.to_vec(),
    };
    let content = toml::to_string_pretty(&config)
        .map_err(|e| AppError::Config(format!("无法序列化 sources.toml: {e}")))?;
    std::fs::write(path, content)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::Source;
    use std::path::PathBuf;

    #[test]
    fn test_ui_context_uses_sources_next_to_config() {
        let config_path = PathBuf::from("C:/tmp/p_rag/config.toml");
        let config = crate::model::config::AppConfig::default();

        let ctx = UiContext::from_config(&config, Some(&config_path), None);

        assert_eq!(ctx.sources_path, PathBuf::from("C:/tmp/p_rag/sources.toml"));
        assert_eq!(ctx.crawl_output_dir, PathBuf::from("data/crawled"));
    }

    #[test]
    fn test_ui_context_accepts_explicit_sources_path() {
        let config = crate::model::config::AppConfig::default();
        let ctx = UiContext::from_config(&config, None, Some(PathBuf::from("custom-sources.toml")));

        assert_eq!(ctx.sources_path, PathBuf::from("custom-sources.toml"));
    }

    #[test]
    fn test_save_and_load_sources_roundtrip() {
        let dir = std::env::temp_dir().join("p_rag_ui_facade_sources");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sources.toml");

        let sources = vec![Source::new("Rust Blog", "https://blog.rust-lang.org")];
        save_sources_file(&path, &sources).unwrap();
        let loaded = load_sources_file(&path).unwrap();

        assert_eq!(loaded.sources.len(), 1);
        assert_eq!(loaded.sources[0].name, "Rust Blog");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
