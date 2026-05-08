use crate::cli::args::CrawlArgs;
use crate::infra::error::{AppError, Result};
use crate::model::config::AppConfig;

#[cfg(feature = "crawl-support")]
use crate::app::crawl_service::CrawlService;
#[cfg(feature = "crawl-support")]
use crate::infra::config::load_sources_config;
#[cfg(feature = "crawl-support")]
use crate::model::config::Source;

pub async fn handle(
    args: CrawlArgs,
    config: &AppConfig,
    config_path: Option<&std::path::Path>,
) -> Result<()> {
    #[cfg(not(feature = "crawl-support"))]
    {
        let _ = (args, config, config_path);
        return Err(AppError::Config(
            "crawl 功能未启用，请使用 crawl-support feature 编译".to_string(),
        ));
    }

    #[cfg(feature = "crawl-support")]
    {
        let mut crawl_config = config.crawl.clone();
        if let Some(output) = args.output.as_ref() {
            crawl_config.output_dir = output.to_string_lossy().to_string();
        }

        let sources = resolve_sources(&args, config_path)?;
        if sources.is_empty() {
            return Err(AppError::Config("没有可爬取的源".to_string()));
        }

        let service = CrawlService::new(crawl_config)?;
        let report = service.crawl_all(&sources).await;
        println!("完成: {} 成功, {} 失败", report.success, report.failed);

        if args.verbose && !report.errors.is_empty() {
            for error in &report.errors {
                println!("  - {error}");
            }
        }

        Ok(())
    }
}

#[cfg(feature = "crawl-support")]
fn resolve_sources(args: &CrawlArgs, config_path: Option<&std::path::Path>) -> Result<Vec<Source>> {
    if let Some(url) = args.url.as_ref() {
        return Ok(vec![Source {
            name: "custom-url".to_string(),
            url: url.clone(),
        }]);
    }

    let sources_config = load_sources_config(args.sources.as_deref(), config_path)?;
    if args.name.is_empty() {
        return Ok(sources_config.sources);
    }

    let sources: Vec<Source> = sources_config
        .sources
        .into_iter()
        .filter(|source| args.name.iter().any(|name| name == &source.name))
        .collect();

    if sources.is_empty() {
        return Err(AppError::Config(format!(
            "未找到匹配的源: {}",
            args.name.join(", ")
        )));
    }

    Ok(sources)
}

#[cfg(all(test, feature = "crawl-support"))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn args() -> CrawlArgs {
        CrawlArgs {
            sources: None,
            output: None,
            name: Vec::new(),
            url: None,
            verbose: false,
        }
    }

    #[test]
    fn test_resolve_sources_from_url() {
        let mut args = args();
        args.url = Some("https://example.com/article".to_string());

        let sources = resolve_sources(&args, None).unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].name, "custom-url");
        assert_eq!(sources[0].url, "https://example.com/article");
    }

    #[test]
    fn test_resolve_sources_filters_by_name() {
        let dir = std::env::temp_dir().join("qdrant_cli_test_crawl_sources");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sources_path = dir.join("sources.toml");
        std::fs::write(
            &sources_path,
            r#"[[sources]]
name = "Rust Blog"
url = "https://blog.rust-lang.org"

[[sources]]
name = "Hacker News"
url = "https://news.ycombinator.com"
"#,
        )
        .unwrap();

        let mut args = args();
        args.sources = Some(PathBuf::from(&sources_path));
        args.name = vec!["Hacker News".to_string()];

        let sources = resolve_sources(&args, None).unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].name, "Hacker News");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
