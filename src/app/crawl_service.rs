use crate::app::crawl::discoverer::{HtmlLinkDiscoverer, LinkDiscoverer};
use crate::app::crawl::extractor::{ContentExtractor, CrwContentExtractor};
use crate::app::crawl::fetcher::{HttpFetcher, PageFetcher};
use crate::app::crawl::filter::{LlmContentFilter, filter_with_fallback};
use crate::app::crawl::store::{MarkdownFileStore, PageStore};
use crate::infra::error::{AppError, Result};
use crate::model::config::{AppConfig, CrawlConfig, CrawlMode, FetcherKind, Source};
use crate::provider::llm::recorder::LlmRecorder;
use std::path::PathBuf;
use std::time::Duration;

pub struct CrawlService {
    fetcher: HttpFetcher,
    extractor: CrwContentExtractor,
    store: MarkdownFileStore,
    config: CrawlConfig,
    discoverer: HtmlLinkDiscoverer,
    app_config: AppConfig,
    filter: Option<LlmContentFilter>,
    recorder: LlmRecorder,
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
    pub fn new(config: CrawlConfig, app_config: &AppConfig) -> Result<Self> {
        let fetcher = HttpFetcher::new(config.timeout, config.user_agent.clone())?;
        let extractor = CrwContentExtractor;
        let store = MarkdownFileStore::new(config.output_dir.clone());
        let discoverer = HtmlLinkDiscoverer;
        let log_dir = crate::infra::config::config_dir().join("log/llm_record");
        let recorder = LlmRecorder::new(
            log_dir,
            app_config.log.llm_max_file_size,
            app_config.log.llm_max_files,
        )?;
        Ok(Self {
            fetcher,
            extractor,
            store,
            config,
            discoverer,
            app_config: app_config.clone(),
            filter: None,
            recorder,
        })
    }

    fn ensure_filter(&mut self) -> Result<()> {
        if self.filter.is_none() {
            let weak_llm = crate::provider::llm::create_weak_provider(&self.app_config)?;
            self.filter = Some(LlmContentFilter::new(weak_llm));
        }
        Ok(())
    }

    pub async fn crawl_all(&mut self, sources: &[Source]) -> CrawlReport {
        // Lazily initialize LLM filter only if any source uses listing mode
        if sources.iter().any(|s| s.crawl_mode == CrawlMode::Listing) {
            if let Err(e) = self.ensure_filter() {
                let mut report = CrawlReport::new();
                report.failed = sources.len();
                report.errors.push(format!("LLM 初始化失败: {e}"));
                return report;
            }
        }

        let mut report = CrawlReport::new();

        for (i, source) in sources.iter().enumerate() {
            println!(
                "[{}/{}] 爬取: {} ({})",
                i + 1,
                sources.len(),
                source.name,
                source.url
            );

            let result = match source.crawl_mode {
                CrawlMode::Single => self.crawl_source(source).await.map(|path| {
                    println!("  ✓ 已保存: {}", path.display());
                }),
                CrawlMode::Listing => self.crawl_listing(source).await.map(|r| {
                    report.success += r.success;
                    report.failed += r.failed;
                    report.errors.extend(r.errors);
                }),
            };

            if let Err(e) = result {
                println!("  ✗ 失败: {} (跳过)", e);
                report.failed += 1;
                report.errors.push(format!("{}: {}", source.name, e));
            } else if source.crawl_mode == CrawlMode::Single {
                report.success += 1;
            }

            // Skip inter-source delay for listing mode (crawl_listing already paces internally)
            if i < sources.len() - 1 && source.crawl_mode != CrawlMode::Listing {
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

    async fn crawl_listing(&mut self, source: &Source) -> Result<CrawlReport> {
        let listing_page = self.fetcher.fetch(source).await?;
        let links = self.discoverer.discover(source, &listing_page)?;

        if links.is_empty() {
            println!("  ⚠ 未发现任何链接");
            return Ok(CrawlReport::new());
        }

        println!("  发现 {} 个链接", links.len());

        let filtered = if source.interests.is_empty() {
            println!("  未配置 interests，全选");
            links
        } else {
            let filter = self.filter.as_ref().expect("filter must be initialized before crawl_listing");
            let filtered = filter_with_fallback(filter, &links, &source.interests, &mut self.recorder).await;
            println!("  LLM 筛选后 {} 个链接", filtered.len());
            filtered
        };

        let mut report = CrawlReport::new();
        for link in &filtered {
            let mut content_source = source.clone();
            content_source.url = link.url.clone();
            content_source.crawl_mode = CrawlMode::Single;

            match self.crawl_source(&content_source).await {
                Ok(path) => {
                    println!("    ✓ [{}] {}", link.title, path.display());
                    report.success += 1;
                }
                Err(e) => {
                    println!("    ✗ [{}] {}", link.title, e);
                    report.failed += 1;
                    report.errors.push(format!("{}: {}", link.url, e));
                }
            }

            // Inter-link delay within listing (crawl_all handles inter-source delay)
            tokio::time::sleep(Duration::from_millis(self.config.delay_ms)).await;
        }

        Ok(report)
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

    fn test_app_config() -> AppConfig {
        let mut config = AppConfig::default();
        config.llm.api_key = Some("test-key".to_string());
        config
    }

    #[test]
    fn test_crawl_service_constructor_accepts_app_config() {
        let app_config = test_app_config();
        let result = CrawlService::new(app_config.crawl.clone(), &app_config);
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_crawl_service_counts_source_failure() {
        let app_config = test_app_config();
        let mut config = CrawlConfig::default();
        config.timeout = 1;
        let mut service = CrawlService::new(config, &app_config).unwrap();
        let sources = vec![Source::new("bad", "http://127.0.0.1:9/not-open")];

        let report = service.crawl_all(&sources).await;
        assert_eq!(report.success, 0);
        assert_eq!(report.failed, 1);
        assert_eq!(report.errors.len(), 1);
    }
}
