use crate::app::crawl::fetcher::FetchedPage;
use crate::infra::error::{AppError, Result};
use crate::model::config::Source;
use crate::prompt::listing_filter::LinkMeta;

pub trait LinkDiscoverer: Send + Sync {
    fn discover(&self, source: &Source, page: &FetchedPage) -> Result<Vec<LinkMeta>>;
}

pub struct HtmlLinkDiscoverer;

impl LinkDiscoverer for HtmlLinkDiscoverer {
    fn discover(&self, source: &Source, page: &FetchedPage) -> Result<Vec<LinkMeta>> {
        let selector = source.link_selector.as_deref().ok_or_else(|| {
            AppError::Config(format!(
                "listing 模式需要配置 link_selector: {}",
                source.name
            ))
        })?;

        let base_url =
            url::Url::parse(&page.final_url).map_err(|e| AppError::Config(format!("URL 解析失败: {e}")))?;

        let document = scraper::Html::parse_document(&page.html);
        let sel = scraper::Selector::parse(selector)
            .map_err(|_| AppError::Config(format!("无效的 CSS 选择器: {selector}")))?;

        let mut links: Vec<LinkMeta> = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for element in document.select(&sel) {
            let href = match element.value().attr("href") {
                Some(h) => h,
                None => continue,
            };

            let absolute_url = match base_url.join(href) {
                Ok(u) => u.to_string(),
                Err(_) => continue,
            };

            if !seen.insert(absolute_url.clone()) {
                continue;
            }

            let title = element.text().collect::<Vec<_>>().join(" ").trim().to_string();
            if title.is_empty() {
                continue;
            }

            links.push(LinkMeta {
                url: absolute_url,
                title,
                summary: None,
            });

            if links.len() >= source.max_links {
                break;
            }
        }

        Ok(links)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::crawl::fetcher::RenderedWith;

    fn make_page(html: &str, url: &str) -> FetchedPage {
        FetchedPage {
            source_url: url.to_string(),
            final_url: url.to_string(),
            html: html.to_string(),
            status: Some(200),
            elapsed_ms: 10,
            rendered_with: RenderedWith::Http,
        }
    }

    #[test]
    fn test_discover_extracts_links_with_selector() {
        let html = r#"
        <html><body>
            <div class="posts">
                <a class="title" href="/t/1">First Post</a>
                <a class="title" href="/t/2">Second Post</a>
                <a class="other" href="/t/3">Other Link</a>
            </div>
        </body></html>
        "#;
        let page = make_page(html, "https://forum.example.com");
        let mut source = Source::new("Test", "https://forum.example.com");
        source.link_selector = Some("a.title".to_string());

        let discoverer = HtmlLinkDiscoverer;
        let links = discoverer.discover(&source, &page).unwrap();

        assert_eq!(links.len(), 2);
        assert_eq!(links[0].title, "First Post");
        assert_eq!(links[0].url, "https://forum.example.com/t/1");
        assert_eq!(links[1].title, "Second Post");
        assert_eq!(links[1].url, "https://forum.example.com/t/2");
    }

    #[test]
    fn test_discover_deduplicates_urls() {
        let html = r#"
        <html><body>
            <a class="link" href="/t/1">Post A</a>
            <a class="link" href="/t/1">Post A Again</a>
        </body></html>
        "#;
        let page = make_page(html, "https://example.com");
        let mut source = Source::new("Test", "https://example.com");
        source.link_selector = Some("a.link".to_string());

        let discoverer = HtmlLinkDiscoverer;
        let links = discoverer.discover(&source, &page).unwrap();

        assert_eq!(links.len(), 1);
    }

    #[test]
    fn test_discover_respects_max_links() {
        let html = r#"
        <html><body>
            <a class="link" href="/t/1">A</a>
            <a class="link" href="/t/2">B</a>
            <a class="link" href="/t/3">C</a>
        </body></html>
        "#;
        let page = make_page(html, "https://example.com");
        let mut source = Source::new("Test", "https://example.com");
        source.link_selector = Some("a.link".to_string());
        source.max_links = 2;

        let discoverer = HtmlLinkDiscoverer;
        let links = discoverer.discover(&source, &page).unwrap();

        assert_eq!(links.len(), 2);
    }

    #[test]
    fn test_discover_errors_without_selector() {
        let page = make_page("<html></html>", "https://example.com");
        let source = Source::new("Test", "https://example.com");

        let discoverer = HtmlLinkDiscoverer;
        let err = discoverer.discover(&source, &page).unwrap_err();
        assert!(err.to_string().contains("link_selector"));
    }

    #[test]
    fn test_discover_resolves_relative_urls() {
        let html = r#"
        <html><body>
            <a class="link" href="/page/1">Page 1</a>
            <a class="link" href="page/2">Page 2</a>
        </body></html>
        "#;
        let page = make_page(html, "https://blog.example.com/posts/");
        let mut source = Source::new("Test", "https://blog.example.com");
        source.link_selector = Some("a.link".to_string());

        let discoverer = HtmlLinkDiscoverer;
        let links = discoverer.discover(&source, &page).unwrap();

        assert_eq!(links[0].url, "https://blog.example.com/page/1");
        assert_eq!(links[1].url, "https://blog.example.com/posts/page/2");
    }

    #[test]
    fn test_discover_skips_links_without_text() {
        let html = r#"
        <html><body>
            <a class="link" href="/t/1"><img src="pic.jpg"/></a>
            <a class="link" href="/t/2">Has Text</a>
        </body></html>
        "#;
        let page = make_page(html, "https://example.com");
        let mut source = Source::new("Test", "https://example.com");
        source.link_selector = Some("a.link".to_string());

        let discoverer = HtmlLinkDiscoverer;
        let links = discoverer.discover(&source, &page).unwrap();

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].title, "Has Text");
    }
}
