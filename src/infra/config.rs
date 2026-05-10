use crate::infra::error::{AppError, Result};
use crate::model::config::{AppConfig, SourcesConfig};
use std::path::Path;
use std::path::PathBuf;

fn home_dir() -> PathBuf {
    #[cfg(unix)]
    {
        PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
    }

    #[cfg(windows)]
    {
        std::env::var("USERPROFILE")
            .or_else(|_| {
                let drive = std::env::var("HOMEDRIVE")?;
                let path = std::env::var("HOMEPATH")?;
                Ok(format!("{drive}{path}"))
            })
            .map(PathBuf::from)
            .unwrap_or_else(|_: std::env::VarError| PathBuf::from("."))
    }
}

/// Returns the default config directory: ~/.kairo/
pub fn config_dir() -> PathBuf {
    home_dir().join(".kairo")
}

/// Returns the default data directory: ~/.kairo/
pub fn data_dir() -> PathBuf {
    #[cfg(test)]
    {
        std::env::temp_dir().join("kairo_test_data")
    }

    #[cfg(not(test))]
    {
        home_dir().join(".kairo")
    }
}

/// Returns the default config file path.
pub fn default_config_path() -> PathBuf {
    config_dir().join("config.toml")
}

/// Returns the default sources file path next to the active config file.
pub fn default_sources_path(config_path: Option<&std::path::Path>) -> PathBuf {
    let config_path = config_path
        .map(PathBuf::from)
        .unwrap_or_else(default_config_path);
    config_path
        .parent()
        .map(|parent| parent.join("sources.toml"))
        .unwrap_or_else(|| PathBuf::from("sources.toml"))
}

/// Load configuration from a file. If the file doesn't exist, return defaults.
pub fn load_config(path: Option<&std::path::Path>) -> Result<AppConfig> {
    let path = path.map(PathBuf::from).unwrap_or_else(default_config_path);
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let content = std::fs::read_to_string(&path)?;
    let config: AppConfig =
        toml::from_str(&content).map_err(|e| AppError::Config(format!("无法解析配置文件: {e}")))?;
    Ok(config)
}

/// Load crawl source definitions from sources.toml.
pub fn load_sources_config(
    path: Option<&std::path::Path>,
    config_path: Option<&std::path::Path>,
) -> Result<SourcesConfig> {
    let path = path
        .map(PathBuf::from)
        .unwrap_or_else(|| default_sources_path(config_path));
    if !path.exists() {
        return Err(AppError::Config(format!(
            "sources.toml 不存在: {}，请创建该文件或使用 --sources 指定路径",
            path.display()
        )));
    }
    let content = std::fs::read_to_string(&path)?;
    let config: SourcesConfig = toml::from_str(&content)
        .map_err(|e| AppError::Config(format!("无法解析 sources.toml: {e}")))?;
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

/// Ensures ~/.kairo/ and default config files exist. Idempotent.
pub fn ensure_initialized() -> Result<()> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    ensure_file(&dir.join("config.toml"), &default_config_toml())?;
    ensure_file(&dir.join("sources.toml"), &default_sources_toml())?;
    Ok(())
}

fn ensure_file(path: &Path, content: &str) -> Result<()> {
    if !path.exists() {
        std::fs::write(path, content)?;
    }
    Ok(())
}

fn default_config_toml() -> String {
    toml::to_string_pretty(&AppConfig::default()).unwrap_or_default()
}

fn default_sources_toml() -> String {
    toml::to_string_pretty(&SourcesConfig::default()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::*;
    use std::io::Write;

    #[test]
    fn test_appconfig_default() {
        let config = AppConfig::default();
        assert_eq!(config.qdrant.url, "http://localhost:6334");
        assert!(config.qdrant.api_key.is_none());
        assert_eq!(config.embedding.provider, "openai");
        assert_eq!(config.embedding.model, "text-embedding-3-small");
        assert!(config.embedding.api_key.is_none());
        assert!(config.embedding.base_url.is_none());
        assert_eq!(config.llm.provider, "openai");
        assert_eq!(config.llm.model, "gpt-4o");
        assert_eq!(config.vision.provider, "openai");
        assert_eq!(config.vision.model, "gpt-4o");
        assert_eq!(config.parser.chunk_size, 1000);
        assert_eq!(config.parser.chunk_overlap, 200);
        assert_eq!(config.rag.top_k, 5);
        assert!(!config.rag.system_prompt.is_empty());
        assert_eq!(config.history.max_messages, 20);
        assert_eq!(config.crawl.output_dir, "data/crawled");
        assert_eq!(config.crawl.timeout, 30);
        assert_eq!(config.crawl.delay_ms, 1000);
    }

    #[test]
    fn test_qdrant_config_default() {
        let cfg = QdrantConfig::default();
        assert_eq!(cfg.url, "http://localhost:6334");
        assert!(cfg.api_key.is_none());
    }

    #[test]
    fn test_embedding_config_default() {
        let cfg = EmbeddingConfig::default();
        assert_eq!(cfg.provider, "openai");
        assert_eq!(cfg.model, "text-embedding-3-small");
        assert!(cfg.api_key.is_none());
        assert!(cfg.base_url.is_none());
    }

    #[test]
    fn test_llm_config_default() {
        let cfg = LlmConfig::default();
        assert_eq!(cfg.provider, "openai");
        assert_eq!(cfg.model, "gpt-4o");
        assert!(cfg.api_key.is_none());
        assert!(cfg.base_url.is_none());
    }

    #[test]
    fn test_vision_config_default() {
        let cfg = VisionConfig::default();
        assert_eq!(cfg.provider, "openai");
        assert_eq!(cfg.model, "gpt-4o");
    }

    #[test]
    fn test_parser_config_default() {
        let cfg = ParserConfig::default();
        assert_eq!(cfg.chunk_size, 1000);
        assert_eq!(cfg.chunk_overlap, 200);
    }

    #[test]
    fn test_rag_config_default() {
        let cfg = RagConfig::default();
        assert_eq!(cfg.top_k, 5);
        assert!(!cfg.system_prompt.is_empty());
        assert!(cfg.system_prompt.contains("问答助手"));
    }

    #[test]
    fn test_history_config_default() {
        let cfg = HistoryConfig::default();
        assert_eq!(cfg.max_messages, 20);
    }

    #[test]
    fn test_crawl_config_default() {
        let cfg = CrawlConfig::default();
        assert_eq!(cfg.output_dir, "data/crawled");
        assert_eq!(cfg.timeout, 30);
        assert_eq!(cfg.delay_ms, 1000);
        assert_eq!(cfg.user_agent, "kairo/0.1.0");
    }

    #[test]
    fn test_appconfig_toml_roundtrip() {
        let config = AppConfig::default();
        let serialized = toml::to_string_pretty(&config).unwrap();
        let deserialized: AppConfig = toml::from_str(&serialized).unwrap();
        assert_eq!(deserialized.qdrant.url, config.qdrant.url);
        assert_eq!(deserialized.embedding.provider, config.embedding.provider);
        assert_eq!(deserialized.embedding.model, config.embedding.model);
        assert_eq!(deserialized.llm.provider, config.llm.provider);
        assert_eq!(deserialized.llm.model, config.llm.model);
        assert_eq!(deserialized.parser.chunk_size, config.parser.chunk_size);
        assert_eq!(
            deserialized.parser.chunk_overlap,
            config.parser.chunk_overlap
        );
        assert_eq!(deserialized.rag.top_k, config.rag.top_k);
        assert_eq!(deserialized.rag.system_prompt, config.rag.system_prompt);
        assert_eq!(
            deserialized.history.max_messages,
            config.history.max_messages
        );
        assert_eq!(deserialized.crawl.output_dir, config.crawl.output_dir);
    }

    #[test]
    fn test_appconfig_toml_roundtrip_custom_values() {
        let config = AppConfig {
            qdrant: QdrantConfig {
                url: "http://remote:6334".to_string(),
                api_key: Some("secret-key".to_string()),
            },
            embedding: EmbeddingConfig {
                provider: "qwen".to_string(),
                api_key: Some("dashscope-key".to_string()),
                model: "text-embedding-v3".to_string(),
                base_url: Some("https://custom.endpoint".to_string()),
            },
            llm: LlmConfig {
                provider: "local".to_string(),
                api_key: None,
                model: "llama3".to_string(),
                base_url: Some("http://localhost:11434".to_string()),
            },
            vision: VisionConfig {
                provider: "openai".to_string(),
                api_key: Some("vk".to_string()),
                model: "gpt-4o".to_string(),
                base_url: None,
            },
            parser: ParserConfig {
                chunk_size: 500,
                chunk_overlap: 50,
            },
            rag: RagConfig {
                top_k: 10,
                system_prompt: "Custom prompt".to_string(),
            },
            history: HistoryConfig { max_messages: 50 },
            crawl: CrawlConfig {
                output_dir: "tmp/crawled".to_string(),
                timeout: 10,
                delay_ms: 250,
                user_agent: "TestAgent/1.0".to_string(),
            },
            weak_llm: None,
            log: LogConfig::default(),
        };

        let serialized = toml::to_string_pretty(&config).unwrap();
        let deserialized: AppConfig = toml::from_str(&serialized).unwrap();

        assert_eq!(deserialized.qdrant.url, "http://remote:6334");
        assert_eq!(deserialized.qdrant.api_key.as_deref(), Some("secret-key"));
        assert_eq!(deserialized.embedding.provider, "qwen");
        assert_eq!(deserialized.embedding.model, "text-embedding-v3");
        assert_eq!(
            deserialized.embedding.base_url.as_deref(),
            Some("https://custom.endpoint")
        );
        assert_eq!(deserialized.llm.model, "llama3");
        assert_eq!(deserialized.parser.chunk_size, 500);
        assert_eq!(deserialized.parser.chunk_overlap, 50);
        assert_eq!(deserialized.rag.top_k, 10);
        assert_eq!(deserialized.rag.system_prompt, "Custom prompt");
        assert_eq!(deserialized.history.max_messages, 50);
        assert_eq!(deserialized.crawl.output_dir, "tmp/crawled");
        assert_eq!(deserialized.crawl.timeout, 10);
        assert_eq!(deserialized.crawl.delay_ms, 250);
        assert_eq!(deserialized.crawl.user_agent, "TestAgent/1.0");
    }

    #[test]
    fn test_parse_partial_toml() {
        let toml_str = r#"
[qdrant]
url = "http://custom:9999"

[parser]
chunk_size = 2000
"#;
        let config: AppConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.qdrant.url, "http://custom:9999");
        assert!(config.qdrant.api_key.is_none());
        assert_eq!(config.embedding.provider, "openai");
        assert_eq!(config.parser.chunk_size, 2000);
        assert_eq!(config.parser.chunk_overlap, 200);
        assert_eq!(config.rag.top_k, 5);
        assert_eq!(config.crawl.output_dir, "data/crawled");
    }

    #[test]
    fn test_parse_empty_toml() {
        let config: AppConfig = toml::from_str("").unwrap();
        assert_eq!(config.qdrant.url, "http://localhost:6334");
        assert_eq!(config.embedding.provider, "openai");
    }

    #[test]
    fn test_load_config_nonexistent_file() {
        let config =
            load_config(Some(std::path::Path::new("/nonexistent/path/config.toml"))).unwrap();
        assert_eq!(config.qdrant.url, "http://localhost:6334");
    }

    #[test]
    fn test_load_config_valid_file() {
        let dir = std::env::temp_dir().join("kairo_test_load");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let mut f = std::fs::File::create(&path).unwrap();
        writeln!(
            f,
            r#"[qdrant]
url = "http://test:1234"

[embedding]
provider = "qwen"
model = "text-embedding-v2"
"#
        )
        .unwrap();

        let config = load_config(Some(&path)).unwrap();
        assert_eq!(config.qdrant.url, "http://test:1234");
        assert_eq!(config.embedding.provider, "qwen");
        assert_eq!(config.embedding.model, "text-embedding-v2");
        assert_eq!(config.llm.provider, "openai");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_load_config_invalid_toml() {
        let dir = std::env::temp_dir().join("kairo_test_invalid");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let mut f = std::fs::File::create(&path).unwrap();
        writeln!(f, "this is not valid toml {{{{").unwrap();

        let result = load_config(Some(&path));
        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::Config(msg) => assert!(msg.contains("无法解析配置文件")),
            other => panic!("Expected Config error, got {:?}", other),
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_save_and_load_config_roundtrip() {
        let dir = std::env::temp_dir().join("kairo_test_save");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");

        let config = AppConfig {
            qdrant: QdrantConfig {
                url: "http://saved:6334".to_string(),
                api_key: Some("saved-key".to_string()),
            },
            ..AppConfig::default()
        };

        save_config(&config, Some(&path)).unwrap();
        assert!(path.exists());

        let loaded = load_config(Some(&path)).unwrap();
        assert_eq!(loaded.qdrant.url, "http://saved:6334");
        assert_eq!(loaded.qdrant.api_key.as_deref(), Some("saved-key"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_config_dir_returns_path() {
        let dir = config_dir();
        assert!(!dir.as_os_str().is_empty());
    }

    #[test]
    fn test_data_dir_returns_path() {
        let dir = data_dir();
        assert!(!dir.as_os_str().is_empty());
    }

    #[test]
    fn test_default_config_path_contains_filename() {
        let path = default_config_path();
        assert_eq!(path.file_name().unwrap().to_str().unwrap(), "config.toml");
    }

    #[test]
    fn test_default_sources_path_next_to_config() {
        let config_path = std::path::Path::new("/tmp/custom/config.toml");
        let path = default_sources_path(Some(config_path));
        assert_eq!(path, PathBuf::from("/tmp/custom/sources.toml"));
    }

    #[test]
    fn test_load_sources_config_valid_file() {
        let dir = std::env::temp_dir().join("kairo_test_sources");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sources.toml");
        let mut f = std::fs::File::create(&path).unwrap();
        writeln!(
            f,
            r#"[[sources]]
name = "Rust Blog"
url = "https://blog.rust-lang.org"

[[sources]]
name = "Hacker News"
url = "https://news.ycombinator.com"
"#
        )
        .unwrap();

        let config = load_sources_config(Some(&path), None).unwrap();
        assert_eq!(config.sources.len(), 2);
        assert_eq!(config.sources[0].name, "Rust Blog");
        assert_eq!(config.sources[1].url, "https://news.ycombinator.com");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_load_sources_config_missing_file() {
        let path = std::path::Path::new("/nonexistent/path/sources.toml");
        let result = load_sources_config(Some(path), None);
        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::Config(msg) => assert!(msg.contains("sources.toml 不存在")),
            other => panic!("Expected Config error, got {:?}", other),
        }
    }

    #[test]
    fn test_ensure_initialized_creates_dir_and_config() {
        let dir = std::env::temp_dir().join("kairo_test_ensure_init");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let config_path = dir.join("config.toml");
        assert!(!config_path.exists());

        ensure_file(&config_path, &default_config_toml()).unwrap();
        assert!(config_path.exists());

        let content = std::fs::read_to_string(&config_path).unwrap();
        let _: AppConfig = toml::from_str(&content).unwrap();

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_ensure_file_does_not_overwrite_existing() {
        let dir = std::env::temp_dir().join("kairo_test_ensure_no_overwrite");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let path = dir.join("config.toml");
        std::fs::write(&path, "custom = true").unwrap();

        ensure_file(&path, &default_config_toml()).unwrap();

        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(content, "custom = true");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
