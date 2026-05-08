use crate::app::crawl::extractor::{ContentExtractor, CrwContentExtractor};
use crate::app::crawl::fetcher::{HttpFetcher, PageFetcher};
use crate::app::crawl::store::{MarkdownFileStore, PageStore};
use crate::infra::error::{AppError, Result};
use crate::model::config::{CrawlConfig, FetcherKind, Source};
use std::path::PathBuf;
use std::time::Duration;

pub struct CrawlService {
    fetcher: HttpFetcher,
    extractor: CrwContentExtractor,
    store: MarkdownFileStore,
    config: CrawlConfig,
}

#[derive(Debug, Default)]
pub struct CrawlReport {
    pub success: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

impl CrawlReport {
    pub fn new() -> Self {
        Self::default()
    }
}

impl CrawlService {
    pub fn new(config: CrawlConfig) -> Result<Self> {
        let fetcher = HttpFetcher::new(config.timeout, config.user_agent.clone())?;
        let extractor = CrwContentExtractor;
        let store = MarkdownFileStore::new(config.output_dir.clone());
        Ok(Self {
            fetcher,
            extractor,
            store,
            config,
        })
    }

    pub async fn crawl_all(&self, sources: &[Source]) -> CrawlReport {
        let mut report = CrawlReport::new();

        for (i, source) in sources.iter().enumerate() {
            println!(
                "[{}/{}] 爬取: {} ({})",
                i + 1,
                sources.len(),
                source.name,
                source.url
            );

            match self.crawl_source(source).await {
                Ok(path) => {
                    println!("  ✓ 已保存: {}", path.display());
                    report.success += 1;
                }
                Err(e) => {
                    println!("  ✗ 失败: {} (跳过)", e);
                    report.failed += 1;
                    report.errors.push(format!("{}: {}", source.name, e));
                }
            }

            if i < sources.len() - 1 {
                tokio::time::sleep(Duration::from_millis(self.config.delay_ms)).await;
            }
        }

        report
    }

    async fn crawl_source(&self, source: &Source) -> Result<PathBuf> {
        match &source.fetcher {
            FetcherKind::Http => {
                let fetched = self.fetcher.fetch(source).await?;
                let extracted = self.extractor.extract(source, &fetched)?;
                self.store.save(source, &extracted).await
            }
            FetcherKind::CrwRenderer | FetcherKind::CrwServer | FetcherKind::BrowserProfile => {
                Err(AppError::Config(format!(
                    "fetcher {:?} 已预留但基础版尚未实现: {}",
                    source.fetcher, source.name
                )))
            }
        }
    }
}

pub fn sanitize_filename(title: &str) -> String {
    if title.trim().is_empty() {
        return "untitled".to_string();
    }

    let mut result = String::new();
    let mut last_was_dash = false;

    for c in title.trim().chars() {
        let next = match c {
            'a'..='z' | '0'..='9' => Some(c),
            'A'..='Z' => Some(c.to_ascii_lowercase()),
            '\'' | '"' | '’' | '“' | '”' => None,
            '-' | ' ' | '_' | '.' | ',' | ':' | ';' | '!' | '?' | '+' | '/' | '\\' | '|' | '<'
            | '>' | '*' => Some('-'),
            c if c.is_whitespace() => Some('-'),
            _ => Some('-'),
        };

        if let Some(c) = next {
            if c == '-' {
                if !last_was_dash && !result.is_empty() {
                    result.push(c);
                    last_was_dash = true;
                }
            } else {
                result.push(c);
                last_was_dash = false;
            }
        }
    }

    while result.ends_with('-') {
        result.pop();
    }

    let result = if result.chars().count() > 100 {
        result.chars().take(100).collect()
    } else {
        result
    };

    if result.is_empty() {
        "untitled".to_string()
    } else {
        result
    }
}

pub fn sanitize_dir_name(name: &str) -> String {
    sanitize_filename(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_filename_basic() {
        assert_eq!(sanitize_filename("Hello World!"), "hello-world");
        assert_eq!(
            sanitize_filename("Rust 1.80 Released"),
            "rust-1-80-released"
        );
    }

    #[test]
    fn test_sanitize_filename_special_chars() {
        assert_eq!(sanitize_filename("What's New?"), "whats-new");
        assert_eq!(sanitize_filename("C++ Tutorial"), "c-tutorial");
        assert_eq!(sanitize_filename("A/B\\C"), "a-b-c");
    }

    #[test]
    fn test_sanitize_filename_empty() {
        assert_eq!(sanitize_filename(""), "untitled");
        assert_eq!(sanitize_filename("   "), "untitled");
    }

    #[test]
    fn test_sanitize_filename_long() {
        let long_title = "A".repeat(200);
        let result = sanitize_filename(&long_title);
        assert!(result.len() <= 100);
    }

    #[test]
    fn test_sanitize_dir_name() {
        assert_eq!(sanitize_dir_name("Hacker News"), "hacker-news");
        assert_eq!(sanitize_dir_name("Rust Blog"), "rust-blog");
    }

    #[tokio::test]
    async fn test_crawl_service_counts_source_failure() {
        let mut config = CrawlConfig::default();
        config.timeout = 1;
        let service = CrawlService::new(config).unwrap();
        let sources = vec![Source::new("bad", "http://127.0.0.1:9/not-open")];

        let report = service.crawl_all(&sources).await;
        assert_eq!(report.success, 0);
        assert_eq!(report.failed, 1);
        assert_eq!(report.errors.len(), 1);
    }
}
