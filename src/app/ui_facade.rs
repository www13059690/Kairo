use crate::app::doc_service::{DocService, DocumentSummary, ImportSummary};
use crate::infra::config::default_sources_path;
use crate::infra::error::{AppError, Result};
use crate::model::config::{AppConfig, AuthConfig, Source, SourcesConfig};
#[cfg(feature = "crawl-support")]
use crate::model::config::FetcherKind;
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

#[derive(Debug, Clone)]
pub struct CrawlRunResult {
    pub success: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

pub fn validate_source_for_save(source: &Source) -> Result<()> {
    if source.name.trim().is_empty() {
        return Err(AppError::Config("source name 不能为空".to_string()));
    }
    if source.url.trim().is_empty() {
        return Err(AppError::Config("source url 不能为空".to_string()));
    }
    if !source.url.starts_with("http://") && !source.url.starts_with("https://") {
        return Err(AppError::Config(format!(
            "source url 必须是 HTTP(S): {}",
            source.url
        )));
    }

    if source.crawl_mode == crate::model::config::CrawlMode::Listing
        && source.link_selector.is_none()
    {
        return Err(AppError::Config(format!(
            "listing 模式需要配置 link_selector: {}",
            source.name
        )));
    }

    match &source.auth {
        AuthConfig::None => {}
        AuthConfig::Cookie { env } => {
            if env.trim().is_empty() {
                return Err(AppError::Config("cookie auth 需要 env".to_string()));
            }
        }
        AuthConfig::Headers { headers } => {
            if headers.is_empty() {
                return Err(AppError::Config(
                    "headers auth 至少需要一个 header".to_string(),
                ));
            }
            for (name, value) in headers {
                if name.trim().is_empty() || value.trim().is_empty() {
                    return Err(AppError::Config(
                        "headers auth 的 key/value 不能为空".to_string(),
                    ));
                }
            }
        }
    }

    Ok(())
}

pub async fn import_documents_for_ui(
    config: &AppConfig,
    collection: &str,
    path: &Path,
    skip_existing: bool,
) -> Result<ImportSummary> {
    let service = DocService::new(
        &config.qdrant,
        &config.embedding,
        &config.vision,
        config.parser.clone(),
    )?;
    service
        .add_with_summary(collection, path, skip_existing)
        .await
}

pub async fn list_documents_for_ui(
    config: &AppConfig,
    collection: &str,
) -> Result<Vec<DocumentSummary>> {
    let service = DocService::new(
        &config.qdrant,
        &config.embedding,
        &config.vision,
        config.parser.clone(),
    )?;
    service.list_documents(collection, 100).await
}

pub async fn remove_document_for_ui(
    config: &AppConfig,
    collection: &str,
    doc_id: &str,
) -> Result<usize> {
    let service = DocService::new(
        &config.qdrant,
        &config.embedding,
        &config.vision,
        config.parser.clone(),
    )?;
    service.remove_document(collection, doc_id).await
}

pub async fn list_collections_for_ui(config: &AppConfig) -> Result<Vec<String>> {
    let service = crate::app::collection_service::CollectionService::new(&config.qdrant)?;
    service.list().await
}

#[cfg(feature = "crawl-support")]
pub async fn run_crawl_for_ui(
    config: &AppConfig,
    sources: &[Source],
) -> Result<CrawlRunResult> {
    for source in sources {
        validate_source_for_save(source)?;
        if source.fetcher != FetcherKind::Http {
            return Err(AppError::Config(format!(
                "fetcher {:?} 已预留但尚未实现",
                source.fetcher
            )));
        }
    }

    let mut service = crate::app::crawl_service::CrawlService::new(config.crawl.clone(), config)?;
    let report = service.crawl_all(sources).await;
    Ok(CrawlRunResult {
        success: report.success,
        failed: report.failed,
        errors: report.errors,
    })
}

#[cfg(not(feature = "crawl-support"))]
pub async fn run_crawl_for_ui(
    _config: &AppConfig,
    _sources: &[Source],
) -> Result<CrawlRunResult> {
    Err(AppError::Config(
        "crawl 功能未启用，请使用 crawl-support feature 编译".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::Source;
    use std::path::PathBuf;

    #[test]
    fn test_ui_context_uses_sources_next_to_config() {
        let config_path = PathBuf::from("C:/tmp/kairo/config.toml");
        let config = crate::model::config::AppConfig::default();

        let ctx = UiContext::from_config(&config, Some(&config_path), None);

        assert_eq!(ctx.sources_path, PathBuf::from("C:/tmp/kairo/sources.toml"));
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
        let dir = std::env::temp_dir().join("kairo_ui_facade_sources");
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

    #[test]
    fn test_validate_source_rejects_empty_name() {
        let source = Source::new("", "https://example.com");
        let err = validate_source_for_save(&source).unwrap_err();
        assert!(err.to_string().contains("name"));
    }

    #[test]
    fn test_validate_source_rejects_empty_url() {
        let source = Source::new("Example", "");
        let err = validate_source_for_save(&source).unwrap_err();
        assert!(err.to_string().contains("url"));
    }

    #[test]
    fn test_validate_source_rejects_cookie_without_env() {
        let mut source = Source::new("Example", "https://example.com");
        source.auth = crate::model::config::AuthConfig::Cookie { env: String::new() };
        let err = validate_source_for_save(&source).unwrap_err();
        assert!(err.to_string().contains("cookie"));
    }

    #[test]
    fn test_validate_source_accepts_minimal_source() {
        let source = Source::new("Example", "https://example.com");
        validate_source_for_save(&source).unwrap();
    }

    #[test]
    fn test_validate_listing_source_requires_link_selector() {
        let mut source = Source::new("V2EX", "https://v2ex.com");
        source.crawl_mode = crate::model::config::CrawlMode::Listing;
        // No link_selector set
        let err = validate_source_for_save(&source).unwrap_err();
        assert!(err.to_string().contains("link_selector"));
    }

    #[test]
    fn test_validate_listing_source_with_selector_passes() {
        let mut source = Source::new("V2EX", "https://v2ex.com");
        source.crawl_mode = crate::model::config::CrawlMode::Listing;
        source.link_selector = Some("a.title".to_string());
        validate_source_for_save(&source).unwrap();
    }
}
