use crate::infra::error::Result;
use crate::model::config::{CrawlConfig, Source};
use reqwest::Client;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct CrawlService {
    http_client: Client,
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
        let http_client = Client::builder()
            .timeout(Duration::from_secs(config.timeout))
            .user_agent(config.user_agent.clone())
            .build()?;
        Ok(Self {
            http_client,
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

    pub async fn scrape_url(&self, url: &str) -> Result<(String, String)> {
        let response = self
            .http_client
            .get(url)
            .timeout(Duration::from_secs(self.config.timeout))
            .send()
            .await?
            .error_for_status()?;

        let html = response.text().await?;
        let metadata = crw_extract::readability::extract_metadata(&html);
        let title = metadata.title.unwrap_or_else(|| "untitled".to_string());
        let markdown = crw_extract::markdown::html_to_markdown(&html);

        Ok((title, markdown))
    }

    async fn crawl_source(&self, source: &Source) -> Result<PathBuf> {
        let (title, markdown) = self.scrape_url(&source.url).await?;
        let file_title = if title.trim().is_empty() || title == "untitled" {
            source.name.as_str()
        } else {
            title.as_str()
        };
        self.save_markdown(&source.name, file_title, &markdown)
            .await
    }

    async fn save_markdown(
        &self,
        source_name: &str,
        title: &str,
        markdown: &str,
    ) -> Result<PathBuf> {
        let dir_name = sanitize_dir_name(source_name);
        let file_name = sanitize_filename(title);
        let output_dir = Path::new(&self.config.output_dir).join(dir_name);
        tokio::fs::create_dir_all(&output_dir).await?;

        let file_path = output_dir.join(format!("{file_name}.md"));
        tokio::fs::write(&file_path, markdown).await?;

        Ok(file_path)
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
}
