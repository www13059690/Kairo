use crate::app::crawl::fetcher::FetchedPage;
use crate::infra::error::{AppError, Result};
use crate::model::config::Source;
use crw_core::types::OutputFormat;

#[derive(Debug, Clone)]
pub struct ExtractedPage {
    pub title: String,
    pub markdown: String,
    pub links: Vec<String>,
}

pub trait ContentExtractor: Send + Sync {
    fn extract(&self, source: &Source, page: &FetchedPage) -> Result<ExtractedPage>;
}

pub struct CrwContentExtractor;

impl ContentExtractor for CrwContentExtractor {
    fn extract(&self, source: &Source, page: &FetchedPage) -> Result<ExtractedPage> {
        let data = crw_extract::extract(crw_extract::ExtractOptions {
            raw_html: &page.html,
            source_url: &page.final_url,
            status_code: page.status.unwrap_or(200),
            rendered_with: Some(page.rendered_with.as_str().to_string()),
            elapsed_ms: page.elapsed_ms,
            formats: &[OutputFormat::Markdown, OutputFormat::Links],
            only_main_content: source.only_main_content.unwrap_or(true),
            include_tags: &source.include_tags,
            exclude_tags: &source.exclude_tags,
            css_selector: source.selector.as_deref(),
            xpath: source.xpath.as_deref(),
            chunk_strategy: None,
            query: None,
            filter_mode: None,
            top_k: None,
        })
        .map_err(|e| AppError::Unknown(format!("CRW 内容提取失败: {e}")))?;

        let markdown = data.markdown.unwrap_or_default();
        if markdown.trim().is_empty() {
            return Err(AppError::Config(format!(
                "Markdown 为空，可能需要配置 selector、关闭 only_main_content，或使用 JS renderer: {}",
                source.name
            )));
        }

        let title = data
            .metadata
            .title
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| source.name.clone());

        Ok(ExtractedPage {
            title,
            markdown,
            links: data.links.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::crawl::fetcher::{FetchedPage, RenderedWith};
    use crate::model::config::Source;

    fn fetched(html: &str) -> FetchedPage {
        FetchedPage {
            source_url: "https://example.com/page".to_string(),
            final_url: "https://example.com/page".to_string(),
            html: html.to_string(),
            status: Some(200),
            elapsed_ms: 7,
            rendered_with: RenderedWith::Http,
        }
    }

    #[test]
    fn test_crw_extractor_extracts_markdown_title_and_links() {
        let source = Source::new("Example", "https://example.com/page");
        let page = fetched(
            r#"<html><head><title>Hello</title></head><body><article><h1>Hello</h1><p>World</p><a href="/next">Next</a></article></body></html>"#,
        );

        let extracted = CrwContentExtractor.extract(&source, &page).unwrap();
        assert_eq!(extracted.title, "Hello");
        assert!(extracted.markdown.contains("Hello"));
        assert!(extracted.markdown.contains("World"));
        assert!(extracted.links.iter().any(|link| link.ends_with("/next")));
    }

    #[test]
    fn test_crw_extractor_uses_selector() {
        let mut source = Source::new("Example", "https://example.com/page");
        source.selector = Some("main".to_string());
        let page = fetched(
            r#"<html><head><title>Selected</title></head><body><nav>Noise</nav><main><h1>Keep</h1><p>Useful</p></main></body></html>"#,
        );

        let extracted = CrwContentExtractor.extract(&source, &page).unwrap();
        assert!(extracted.markdown.contains("Keep"));
        assert!(extracted.markdown.contains("Useful"));
        assert!(!extracted.markdown.contains("Noise"));
    }

    #[test]
    fn test_crw_extractor_rejects_empty_markdown() {
        let source = Source::new("Empty", "https://example.com/page");
        let page = fetched("<html><body></body></html>");

        let err = CrwContentExtractor.extract(&source, &page).unwrap_err();
        assert!(err.to_string().contains("Markdown 为空"));
    }
}
