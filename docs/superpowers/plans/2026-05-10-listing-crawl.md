# Listing Crawl with LLM Filtering - Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add listing-page crawling with LLM-based content filtering to the existing crawl system.

**Architecture:** Trait-based design with three new traits (`PromptTemplate`, `LinkDiscoverer`, `ContentFilter`), integrated into existing `CrawlService` via a new `crawl_listing` method. Uses a two-tier LLM system (strong/weak) where simple tasks like content filtering use a cheaper model.

**Tech Stack:** Rust (edition 2024), `scraper` for HTML/CSS selector parsing, `url` for URL resolution, existing `LlmProvider` trait for LLM calls, `serde_json` for response parsing.

**Spec:** `docs/superpowers/specs/2026-05-10-listing-crawl-design.md`

---

### Task 1: Dependencies and Config Types

**Files:**
- Modify: `Cargo.toml` — add `scraper` and `url` dependencies
- Modify: `src/model/config.rs` — add `CrawlMode`, Source new fields, `AppConfig.weak_llm`

- [ ] **Step 1: Add dependencies to Cargo.toml**

In `Cargo.toml`, add after line 21 (`crossterm = ...`):

```toml
scraper = "0.25"
url = "2"
```

- [ ] **Step 2: Write tests for new config fields**

In `src/model/config.rs`, add these tests inside the existing `#[cfg(test)] mod tests` block (after line 368):

```rust
#[test]
fn test_crawl_mode_default_is_single() {
    let toml_str = r#"
name = "Blog"
url = "https://blog.example.com"
"#;
    let source: Source = toml::from_str(toml_str).unwrap();
    assert_eq!(source.crawl_mode, CrawlMode::Single);
    assert!(source.link_selector.is_none());
    assert!(source.interests.is_empty());
    assert_eq!(source.max_links, 20);
}

#[test]
fn test_crawl_mode_listing_deserializes() {
    let toml_str = r#"
name = "V2EX"
url = "https://v2ex.com"
crawl_mode = "listing"
link_selector = "a.topic-link"
interests = ["Rust", "LLM"]
max_links = 10
"#;
    let source: Source = toml::from_str(toml_str).unwrap();
    assert_eq!(source.crawl_mode, CrawlMode::Listing);
    assert_eq!(source.link_selector.as_deref(), Some("a.topic-link"));
    assert_eq!(source.interests, vec!["Rust", "LLM"]);
    assert_eq!(source.max_links, 10);
}

#[test]
fn test_app_config_weak_llm_default_none() {
    let toml_str = r#"
[llm]
model = "gpt-4o"
"#;
    let config: AppConfig = toml::from_str(toml_str).unwrap();
    assert!(config.weak_llm.is_none());
}

#[test]
fn test_app_config_weak_llm_deserializes() {
    let toml_str = r#"
[llm]
model = "gpt-4o"

[llm.weak]
model = "gpt-4o-mini"
"#;
    let config: AppConfig = toml::from_str(toml_str).unwrap();
    let weak = config.weak_llm.unwrap();
    assert_eq!(weak.model, "gpt-4o-mini");
}
```

- [ ] **Step 3: Run tests to verify they fail**

Run: `cargo test --lib model::config -- test_crawl_mode test_app_config_weak 2>&1 | tail -20`
Expected: FAIL (types/fields don't exist yet)

- [ ] **Step 4: Add CrawlMode enum and Source fields**

In `src/model/config.rs`, add before the `Source` struct (before line 228):

```rust
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CrawlMode {
    Single,
    Listing,
}

impl Default for CrawlMode {
    fn default() -> Self {
        Self::Single
    }
}

fn default_max_links() -> usize {
    20
}
```

In the `Source` struct (after line 247, `exclude_tags`), add:

```rust
    #[serde(default)]
    pub crawl_mode: CrawlMode,
    #[serde(default)]
    pub link_selector: Option<String>,
    #[serde(default)]
    pub interests: Vec<String>,
    #[serde(default = "default_max_links")]
    pub max_links: usize,
```

In `Source::new` (after line 262, `exclude_tags`), add:

```rust
            crawl_mode: CrawlMode::default(),
            link_selector: None,
            interests: Vec::new(),
            max_links: default_max_links(),
```

- [ ] **Step 5: Add AppConfig.weak_llm field**

In `AppConfig` struct (after line 21, `pub crawl`), add:

```rust
    #[serde(default)]
    pub weak_llm: Option<LlmConfig>,
```

In `AppConfig::default()` (after line 34, `crawl: CrawlConfig::default()`), add:

```rust
            weak_llm: None,
```

- [ ] **Step 6: Run tests to verify they pass**

Run: `cargo test --lib model::config -- test_crawl_mode test_app_config_weak 2>&1 | tail -20`
Expected: all 4 new tests PASS

- [ ] **Step 7: Run all existing tests to verify no regressions**

Run: `cargo test --lib 2>&1 | tail -10`
Expected: all existing tests still PASS

- [ ] **Step 8: Commit**

```bash
git add Cargo.toml Cargo.lock src/model/config.rs
git commit -m "feat(config): add CrawlMode, Source listing fields, AppConfig.weak_llm"
```

---

### Task 2: PromptTemplate Trait and ListingFilterPrompt

**Files:**
- Create: `src/prompt/mod.rs`
- Create: `src/prompt/listing_filter.rs`
- Modify: `src/lib.rs` — add `pub mod prompt;`

- [ ] **Step 1: Create prompt module with PromptTemplate trait**

Create `src/prompt/mod.rs`:

```rust
pub mod listing_filter;

use crate::infra::error::Result;
use crate::model::chat::ChatMessage;

/// Generic prompt template trait using GATs.
/// Each implementation defines its own Input type (with lifetime)
/// and Output type.
pub trait PromptTemplate: Send + Sync {
    type Input<'a>;
    type Output;

    fn build_messages(&self, input: &Self::Input<'_>) -> Result<Vec<ChatMessage>>;
    fn parse_response(&self, response: &str) -> Result<Self::Output>;
}
```

- [ ] **Step 2: Create ListingFilterPrompt**

Create `src/prompt/listing_filter.rs`:

```rust
use super::PromptTemplate;
use crate::infra::error::Result;
use crate::model::chat::{ChatMessage, Role};
use serde::Deserialize;

/// A link discovered from a listing page.
#[derive(Debug, Clone)]
pub struct LinkMeta {
    pub url: String,
    pub title: String,
    pub summary: Option<String>,
}

pub struct FilterInput<'a> {
    pub links: &'a [LinkMeta],
    pub interests: &'a [String],
}

pub struct FilterOutput {
    pub selected_indices: Vec<usize>,
}

pub struct ListingFilterPrompt;

impl PromptTemplate for ListingFilterPrompt {
    type Input<'a> = FilterInput<'a>;
    type Output = FilterOutput;

    fn build_messages(&self, input: &FilterInput<'_>) -> Result<Vec<ChatMessage>> {
        let interests = input
            .interests
            .iter()
            .map(|i| format!("- {i}"))
            .collect::<Vec<_>>()
            .join("\n");

        let links = input
            .links
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let summary = l.summary.as_deref().unwrap_or("");
                format!("[{i}] \"{}\" ({})", l.title, summary)
            })
            .collect::<Vec<_>>()
            .join("\n");

        Ok(vec![
            ChatMessage {
                role: Role::System,
                content: "你是一个内容筛选助手。根据用户感兴趣的主题，从链接列表中选出值得阅读的内容。只返回 JSON 数组，包含被选中链接的索引号。不要解释。".to_string(),
            },
            ChatMessage {
                role: Role::User,
                content: format!("## 感兴趣的主题\n{interests}\n\n## 待筛选的链接\n{links}\n\n请返回被选中链接的索引 JSON 数组:"),
            },
        ])
    }

    fn parse_response(&self, response: &str) -> Result<FilterOutput> {
        let trimmed = response.trim();
        // Try to extract JSON array from response (LLM might wrap it in text)
        let json_str = if let Some(start) = trimmed.find('[') {
            if let Some(end) = trimmed.rfind(']') {
                &trimmed[start..=end]
            } else {
                trimmed
            }
        } else {
            trimmed
        };

        let indices: Vec<usize> = serde_json::from_str(json_str).unwrap_or_default();
        Ok(FilterOutput {
            selected_indices: indices,
        })
    }
}

/// Fallback: keyword matching when LLM is unavailable.
pub fn keyword_filter(links: &[LinkMeta], interests: &[String]) -> Vec<LinkMeta> {
    links
        .iter()
        .filter(|link| {
            let text = format!(
                "{} {}",
                link.title,
                link.summary.as_deref().unwrap_or("")
            );
            interests
                .iter()
                .any(|interest| text.to_lowercase().contains(&interest.to_lowercase()))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_links() -> Vec<LinkMeta> {
        vec![
            LinkMeta {
                url: "https://example.com/1".to_string(),
                title: "How to learn Rust ownership".to_string(),
                summary: Some("A guide to Rust's ownership system".to_string()),
            },
            LinkMeta {
                url: "https://example.com/2".to_string(),
                title: "Best pizza in Beijing".to_string(),
                summary: Some("Food review".to_string()),
            },
            LinkMeta {
                url: "https://example.com/3".to_string(),
                title: "LLM fine-tuning with LoRA".to_string(),
                summary: Some("Practical guide to fine-tuning LLMs".to_string()),
            },
        ]
    }

    #[test]
    fn test_build_filter_messages_format() {
        let prompt = ListingFilterPrompt;
        let links = sample_links();
        let interests = vec!["Rust".to_string(), "LLM".to_string()];
        let input = FilterInput {
            links: &links,
            interests: &interests,
        };

        let messages = prompt.build_messages(&input).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, Role::System);
        assert_eq!(messages[1].role, Role::User);
        assert!(messages[1].content.contains("- Rust"));
        assert!(messages[1].content.contains("- LLM"));
        assert!(messages[1].content.contains("[0]"));
        assert!(messages[1].content.contains("ownership"));
    }

    #[test]
    fn test_parse_valid_json_response() {
        let prompt = ListingFilterPrompt;
        let output = prompt.parse_response("[0, 2]").unwrap();
        assert_eq!(output.selected_indices, vec![0, 2]);
    }

    #[test]
    fn test_parse_json_with_surrounding_text() {
        let prompt = ListingFilterPrompt;
        let output = prompt.parse_response("Here are the selected links: [0, 2] Done.").unwrap();
        assert_eq!(output.selected_indices, vec![0, 2]);
    }

    #[test]
    fn test_parse_invalid_json_returns_empty() {
        let prompt = ListingFilterPrompt;
        let output = prompt.parse_response("I don't know").unwrap();
        assert!(output.selected_indices.is_empty());
    }

    #[test]
    fn test_keyword_filter_matches() {
        let links = sample_links();
        let interests = vec!["Rust".to_string()];
        let filtered = keyword_filter(&links, &interests);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].title, "How to learn Rust ownership");
    }

    #[test]
    fn test_keyword_filter_case_insensitive() {
        let links = sample_links();
        let interests = vec!["rust".to_string()];
        let filtered = keyword_filter(&links, &interests);
        assert_eq!(filtered.len(), 1);
    }

    #[test]
    fn test_keyword_filter_no_match() {
        let links = sample_links();
        let interests = vec!["quantum physics".to_string()];
        let filtered = keyword_filter(&links, &interests);
        assert!(filtered.is_empty());
    }
}
```

- [ ] **Step 3: Register prompt module in lib.rs**

In `src/lib.rs`, add after line 6 (`pub mod provider;`):

```rust
pub mod prompt;
```

- [ ] **Step 4: Run tests**

Run: `cargo test --lib prompt 2>&1 | tail -20`
Expected: all 8 tests PASS

- [ ] **Step 5: Commit**

```bash
git add src/prompt/mod.rs src/prompt/listing_filter.rs src/lib.rs
git commit -m "feat(prompt): add PromptTemplate trait and ListingFilterPrompt"
```

---

### Task 3: LinkDiscoverer Trait and HtmlLinkDiscoverer

**Files:**
- Create: `src/app/crawl/discoverer.rs`
- Modify: `src/app/crawl/mod.rs` — add `pub mod discoverer;`

- [ ] **Step 1: Write tests for HtmlLinkDiscoverer**

Create `src/app/crawl/discoverer.rs`:

```rust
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
```

- [ ] **Step 2: Register discoverer module**

In `src/app/crawl/mod.rs`, add after line 4 (`pub mod store;`):

```rust
pub mod discoverer;
```

- [ ] **Step 3: Run tests**

Run: `cargo test --lib app::crawl::discoverer 2>&1 | tail -20`
Expected: all 6 tests PASS

- [ ] **Step 4: Commit**

```bash
git add src/app/crawl/discoverer.rs src/app/crawl/mod.rs
git commit -m "feat(crawl): add LinkDiscoverer trait with HtmlLinkDiscoverer"
```

---

### Task 4: ContentFilter Trait and LlmContentFilter

**Files:**
- Create: `src/app/crawl/filter.rs`
- Modify: `src/app/crawl/mod.rs` — add `pub mod filter;`

- [ ] **Step 1: Write tests for LlmContentFilter**

Create `src/app/crawl/filter.rs`:

```rust
use crate::infra::error::Result;
use crate::prompt::listing_filter::{
    FilterInput, FilterOutput, ListingFilterPrompt, PromptTemplate,
};
use crate::prompt::listing_filter::{LinkMeta, keyword_filter};
use crate::provider::llm::LlmProvider;
use async_trait::async_trait;

#[async_trait]
pub trait ContentFilter: Send + Sync {
    async fn filter(&self, links: &[LinkMeta], interests: &[String]) -> Result<Vec<LinkMeta>>;
}

pub struct LlmContentFilter {
    llm: Box<dyn LlmProvider>,
    prompt: ListingFilterPrompt,
}

impl LlmContentFilter {
    pub fn new(llm: Box<dyn LlmProvider>) -> Self {
        Self {
            llm,
            prompt: ListingFilterPrompt,
        }
    }
}

#[async_trait]
impl ContentFilter for LlmContentFilter {
    async fn filter(&self, links: &[LinkMeta], interests: &[String]) -> Result<Vec<LinkMeta>> {
        let input = FilterInput { links, interests };
        let messages = self.prompt.build_messages(&input)?;
        let response = self.llm.chat(&messages).await?;

        match self.prompt.parse_response(&response) {
            Ok(output) if !output.selected_indices.is_empty() => {
                Ok(output
                    .selected_indices
                    .into_iter()
                    .filter_map(|i| links.get(i).cloned())
                    .collect())
            }
            _ => {
                // LLM returned empty or unparseable — fall back to keyword matching
                Ok(keyword_filter(links, interests))
            }
        }
    }
}

/// Filter with LLM, falling back to keyword matching on error.
pub async fn filter_with_fallback(
    filter: &dyn ContentFilter,
    links: &[LinkMeta],
    interests: &[String],
) -> Vec<LinkMeta> {
    match filter.filter(links, interests).await {
        Ok(filtered) if !filtered.is_empty() => filtered,
        _ => keyword_filter(links, interests),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::error::{AppError, Result};
    use crate::model::chat::ChatMessage;

    /// A mock LLM that returns a fixed response.
    struct MockLlm {
        response: String,
    }

    #[async_trait]
    impl LlmProvider for MockLlm {
        async fn chat(&self, _messages: &[ChatMessage]) -> Result<String> {
            Ok(self.response.clone())
        }
        fn name(&self) -> &str {
            "mock"
        }
    }

    /// A mock LLM that always errors.
    struct FailingLlm;

    #[async_trait]
    impl LlmProvider for FailingLlm {
        async fn chat(&self, _messages: &[ChatMessage]) -> Result<String> {
            Err(AppError::Unknown("LLM unavailable".to_string()))
        }
        fn name(&self) -> &str {
            "failing"
        }
    }

    fn sample_links() -> Vec<LinkMeta> {
        vec![
            LinkMeta {
                url: "https://example.com/1".to_string(),
                title: "Rust ownership guide".to_string(),
                summary: Some("Learn Rust".to_string()),
            },
            LinkMeta {
                url: "https://example.com/2".to_string(),
                title: "Pizza review".to_string(),
                Some("Food".to_string()),
            },
        ]
    }

    #[tokio::test]
    async fn test_llm_filter_selects_by_index() {
        let mock = MockLlm {
            response: "[0]".to_string(),
        };
        let filter = LlmContentFilter::new(Box::new(mock));
        let links = sample_links();
        let interests = vec!["Rust".to_string()];

        let result = filter.filter(&links, &interests).await.unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].title, "Rust ownership guide");
    }

    #[tokio::test]
    async fn test_llm_filter_fallback_on_empty_response() {
        let mock = MockLlm {
            response: "[]".to_string(),
        };
        let filter = LlmContentFilter::new(Box::new(mock));
        let links = sample_links();
        let interests = vec!["Rust".to_string()];

        let result = filter.filter(&links, &interests).await.unwrap();
        // Empty response triggers keyword fallback
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].title, "Rust ownership guide");
    }

    #[tokio::test]
    async fn test_filter_with_fallback_on_llm_error() {
        let links = sample_links();
        let interests = vec!["Rust".to_string()];
        let result = filter_with_fallback(&FailingLlm, &links, &interests).await;
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].title, "Rust ownership guide");
    }
}
```

- [ ] **Step 2: Fix the test code (summary field syntax)**

In the test `sample_links()` function, fix the second LinkMeta:

```rust
            LinkMeta {
                url: "https://example.com/2".to_string(),
                title: "Pizza review".to_string(),
                summary: Some("Food".to_string()),
            },
```

- [ ] **Step 3: Register filter module**

In `src/app/crawl/mod.rs`, add after the `discoverer` line:

```rust
pub mod filter;
```

- [ ] **Step 4: Run tests**

Run: `cargo test --lib app::crawl::filter 2>&1 | tail -20`
Expected: all 3 tests PASS

- [ ] **Step 5: Commit**

```bash
git add src/app/crawl/filter.rs src/app/crawl/mod.rs
git commit -m "feat(crawl): add ContentFilter trait with LlmContentFilter and keyword fallback"
```

---

### Task 5: Weak LLM Provider

**Files:**
- Modify: `src/provider/llm/mod.rs` — add `create_weak_provider`

- [ ] **Step 1: Write test**

In `src/provider/llm/mod.rs`, add a test module at the end:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::AppConfig;

    #[test]
    fn test_create_weak_provider_falls_back_to_main() {
        let config = AppConfig::default();
        // No weak_llm configured — should fall back to main llm config
        let provider = create_weak_provider(&config);
        assert!(provider.is_ok());
    }

    #[test]
    fn test_create_weak_provider_uses_weak_config() {
        let mut config = AppConfig::default();
        config.weak_llm = Some(crate::model::config::LlmConfig {
            provider: "openai".to_string(),
            api_key: None,
            model: "gpt-4o-mini".to_string(),
            base_url: None,
        });
        let provider = create_weak_provider(&config).unwrap();
        assert_eq!(provider.name(), "openai");
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --lib provider::llm::tests 2>&1 | tail -10`
Expected: FAIL (`create_weak_provider` not found)

- [ ] **Step 3: Implement create_weak_provider**

In `src/provider/llm/mod.rs`, add after line 26 (end of `create_provider`):

```rust
use crate::model::config::AppConfig;

/// Factory: create a weak LLM provider from config.
/// Falls back to the main LLM config if weak_llm is not configured.
pub fn create_weak_provider(config: &AppConfig) -> Result<Box<dyn LlmProvider>> {
    let weak_config = config.weak_llm.as_ref().unwrap_or(&config.llm);
    create_provider(weak_config)
}
```

- [ ] **Step 4: Run tests**

Run: `cargo test --lib provider::llm::tests 2>&1 | tail -10`
Expected: all tests PASS

- [ ] **Step 5: Commit**

```bash
git add src/provider/llm/mod.rs
git commit -m "feat(provider): add create_weak_provider with fallback"
```

---

### Task 6: CrawlService Integration

**Files:**
- Modify: `src/app/crawl_service.rs` — add `crawl_listing`, modify constructor, route in `crawl_all`
- Modify: `src/app/ui_facade.rs` — pass `AppConfig` to `CrawlService::new`

- [ ] **Step 1: Write test for crawl_listing routing**

In `src/app/crawl_service.rs`, add to the existing test module:

```rust
#[test]
fn test_crawl_service_constructor_accepts_app_config() {
    let app_config = crate::model::config::AppConfig::default();
    let result = CrawlService::new(app_config.crawl.clone(), &app_config);
    assert!(result.is_ok());
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --lib app::crawl_service::tests::test_crawl_service_constructor 2>&1 | tail -10`
Expected: FAIL (signature mismatch)

- [ ] **Step 3: Modify CrawlService struct and constructor**

In `src/app/crawl_service.rs`, update imports (replace line 1-7):

```rust
use crate::app::crawl::discoverer::{HtmlLinkDiscoverer, LinkDiscoverer};
use crate::app::crawl::extractor::{ContentExtractor, CrwContentExtractor};
use crate::app::crawl::fetcher::{HttpFetcher, PageFetcher};
use crate::app::crawl::filter::{ContentFilter, LlmContentFilter, filter_with_fallback};
use crate::app::crawl::store::{MarkdownFileStore, PageStore};
use crate::infra::error::{AppError, Result};
use crate::model::config::{AppConfig, CrawlConfig, CrawlMode, FetcherKind, Source};
use crate::prompt::listing_filter::keyword_filter;
use std::path::PathBuf;
use std::time::Duration;
```

Update `CrawlService` struct (replace lines 9-14):

```rust
pub struct CrawlService {
    fetcher: HttpFetcher,
    extractor: CrwContentExtractor,
    store: MarkdownFileStore,
    config: CrawlConfig,
    discoverer: HtmlLinkDiscoverer,
    filter: LlmContentFilter,
}
```

Update `CrawlService::new` (replace lines 29-40):

```rust
impl CrawlService {
    pub fn new(config: CrawlConfig, app_config: &AppConfig) -> Result<Self> {
        let fetcher = HttpFetcher::new(config.timeout, config.user_agent.clone())?;
        let extractor = CrwContentExtractor;
        let store = MarkdownFileStore::new(config.output_dir.clone());
        let discoverer = HtmlLinkDiscoverer;
        let weak_llm = crate::provider::llm::create_weak_provider(app_config)?;
        let filter = LlmContentFilter::new(weak_llm);
        Ok(Self {
            fetcher,
            extractor,
            store,
            config,
            discoverer,
            filter,
        })
    }
```

- [ ] **Step 4: Update crawl_all to route by crawl_mode**

Replace the `crawl_all` method (lines 42-72):

```rust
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

            if i < sources.len() - 1 {
                tokio::time::sleep(Duration::from_millis(self.config.delay_ms)).await;
            }
        }

        report
    }
```

- [ ] **Step 5: Implement crawl_listing method**

Add after the `crawl_source` method (after line 88):

```rust
    async fn crawl_listing(&self, source: &Source) -> Result<CrawlReport> {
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
            let filtered = filter_with_fallback(&self.filter, &links, &source.interests).await;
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

            tokio::time::sleep(Duration::from_millis(self.config.delay_ms)).await;
        }

        Ok(report)
    }
```

- [ ] **Step 6: Update ui_facade.rs to pass AppConfig**

In `src/app/ui_facade.rs`, update `run_crawl_for_ui` (replace lines 153-175):

```rust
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
        if source.crawl_mode == crate::model::config::CrawlMode::Listing
            && source.link_selector.is_none()
        {
            return Err(AppError::Config(format!(
                "listing 模式需要配置 link_selector: {}",
                source.name
            )));
        }
    }

    let service = crate::app::crawl_service::CrawlService::new(config.crawl.clone(), config)?;
    let report = service.crawl_all(sources).await;
    Ok(CrawlRunResult {
        success: report.success,
        failed: report.failed,
        errors: report.errors,
    })
}
```

Update the non-crawl-support variant (replace lines 177-185):

```rust
#[cfg(not(feature = "crawl-support"))]
pub async fn run_crawl_for_ui(
    _config: &AppConfig,
    _sources: &[Source],
) -> Result<CrawlRunResult> {
    Err(AppError::Config(
        "crawl 功能未启用，请使用 crawl-support feature 编译".to_string(),
    ))
}
```

- [ ] **Step 7: Update TUI caller in tui/mod.rs**

In `src/tui/mod.rs`, update `RunSelected` handler (around line 159):

```rust
                              let result = crate::app::ui_facade::run_crawl_for_ui(
                                  config,
                                  &[source.clone()],
                              )
                              .await;
```

- [ ] **Step 8: Update CLI caller**

Check `src/cli/crawl.rs` for `CrawlService::new` calls and update to pass `&config` (the `AppConfig`):

```rust
// Change from:
let service = CrawlService::new(config.crawl.clone())?;
// To:
let service = CrawlService::new(config.crawl.clone(), config)?;
```

- [ ] **Step 9: Run all tests**

Run: `cargo test --lib 2>&1 | tail -15`
Expected: all tests PASS

- [ ] **Step 10: Commit**

```bash
git add src/app/crawl_service.rs src/app/ui_facade.rs src/tui/mod.rs src/cli/crawl.rs
git commit -m "feat(crawl): integrate listing crawl into CrawlService with LLM filtering"
```

---

### Task 7: TUI Source Editor — New Fields

**Files:**
- Modify: `src/tui/screens/source_editor.rs` — add CrawlMode, link_selector, interests, max_links fields

- [ ] **Step 1: Write tests for new editor fields**

In `src/tui/screens/source_editor.rs`, add to the test module:

```rust
#[test]
fn test_editor_roundtrip_listing_source() {
    let mut source = Source::new("V2EX", "https://v2ex.com");
    source.crawl_mode = crate::model::config::CrawlMode::Listing;
    source.link_selector = Some("a.topic-link".to_string());
    source.interests = vec!["Rust".to_string(), "LLM".to_string()];
    source.max_links = 15;

    let editor = SourceEditorState::from_source(&source);
    assert_eq!(editor.crawl_mode, "listing");
    assert_eq!(editor.link_selector, "a.topic-link");
    assert_eq!(editor.interests, "Rust, LLM");
    assert_eq!(editor.max_links, "15");

    let restored = editor.to_source().unwrap();
    assert_eq!(restored.crawl_mode, crate::model::config::CrawlMode::Listing);
    assert_eq!(restored.link_selector.as_deref(), Some("a.topic-link"));
    assert_eq!(restored.interests, vec!["Rust", "LLM"]);
    assert_eq!(restored.max_links, 15);
}

#[test]
fn test_editor_next_field_includes_listing_fields() {
    let mut editor = SourceEditorState::new();
    // Navigate through all fields to verify new ones exist
    editor.active_field = EditorField::Interests;
    editor.next_field();
    assert_eq!(editor.active_field, EditorField::MaxLinks);
    editor.next_field();
    assert_eq!(editor.active_field, EditorField::Name); // wraps
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --lib tui::screens::source_editor::tests::test_editor_roundtrip_listing 2>&1 | tail -10`
Expected: FAIL

- [ ] **Step 3: Add new EditorField variants**

In `EditorField` enum (after `ExcludeTags`), add:

```rust
    CrawlMode,
    LinkSelector,
    Interests,
    MaxLinks,
```

- [ ] **Step 4: Add new fields to SourceEditorState**

In `SourceEditorState` struct (after `pub exclude_tags`), add:

```rust
    pub crawl_mode: String,
    pub link_selector: String,
    pub interests: String,
    pub max_links: String,
```

- [ ] **Step 5: Update from_source**

In `SourceEditorState::from_source`, add after `exclude_tags` initialization:

```rust
            crawl_mode: match source.crawl_mode {
                crate::model::config::CrawlMode::Single => "single".to_string(),
                crate::model::config::CrawlMode::Listing => "listing".to_string(),
            },
            link_selector: source.link_selector.clone().unwrap_or_default(),
            interests: source.interests.join(", "),
            max_links: source.max_links.to_string(),
```

- [ ] **Step 6: Update to_source**

In `SourceEditorState::to_source`, add before the `Ok(Source { ... })`:

```rust
        let crawl_mode = match self.crawl_mode.trim() {
            "listing" => crate::model::config::CrawlMode::Listing,
            _ => crate::model::config::CrawlMode::Single,
        };
        let link_selector = non_empty(&self.link_selector);
        let interests: Vec<String> = split_tags(&self.interests);
        let max_links: usize = self.max_links.trim().parse().unwrap_or(20);
```

And add the new fields to the `Source { ... }` struct literal:

```rust
            crawl_mode,
            link_selector,
            interests,
            max_links,
```

- [ ] **Step 7: Update next_field and previous_field**

In `next_field` (after `ExcludeTags => Self::Name`), change to:

```rust
            Self::ExcludeTags => Self::CrawlMode,
            Self::CrawlMode => Self::LinkSelector,
            Self::LinkSelector => Self::Interests,
            Self::Interests => Self::MaxLinks,
            Self::MaxLinks => Self::Name,
```

In `previous_field`, update the reverse mapping accordingly:

```rust
            Self::Name => Self::MaxLinks,
            Self::Url => Self::Name,
            Self::CookieEnv => Self::Url,
            Self::Selector => Self::CookieEnv,
            Self::XPath => Self::Selector,
            Self::IncludeTags => Self::XPath,
            Self::ExcludeTags => Self::IncludeTags,
            Self::CrawlMode => Self::ExcludeTags,
            Self::LinkSelector => Self::CrawlMode,
            Self::Interests => Self::LinkSelector,
            Self::MaxLinks => Self::Interests,
```

- [ ] **Step 8: Update active_text_field_mut**

In `active_text_field_mut`, add arms for the new fields:

```rust
            EditorField::CrawlMode => &mut self.crawl_mode,
            EditorField::LinkSelector => &mut self.link_selector,
            EditorField::Interests => &mut self.interests,
            EditorField::MaxLinks => &mut self.max_links,
```

- [ ] **Step 9: Run tests**

Run: `cargo test --lib tui::screens::source_editor 2>&1 | tail -20`
Expected: all tests PASS

- [ ] **Step 10: Commit**

```bash
git add src/tui/screens/source_editor.rs
git commit -m "feat(tui): add listing mode fields to source editor"
```

---

### Task 8: TUI Crawl Screen — Render New Fields

**Files:**
- Modify: `src/tui/screens/crawl.rs` — render listing fields in editor and detail pane

- [ ] **Step 1: Write smoke test**

In `src/tui/screens/crawl.rs`, add to the test module:

```rust
#[test]
fn test_render_crawl_screen_with_listing_source() {
    let backend = TestBackend::new(80, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut state = UiState::default();
    let mut source = crate::model::config::Source::new("V2EX", "https://v2ex.com");
    source.crawl_mode = crate::model::config::CrawlMode::Listing;
    source.link_selector = Some("a.topic-link".to_string());
    source.interests = vec!["Rust".to_string()];
    state.set_sources(vec![source]);

    terminal
        .draw(|frame| render_crawl(frame, frame.area(), &state))
        .unwrap();

    let buffer = terminal.backend().buffer();
    let text = format!("{buffer:?}");
    assert!(text.contains("V2EX"));
    assert!(text.contains("listing"));
}
```

- [ ] **Step 2: Update detail pane to show listing fields**

In `render_crawl`, update the `details` string (around line 46-54):

```rust
    let details = state
        .selected_source()
        .map(|source| {
            let mut info = format!(
                "name: {}\nurl: {}\nauth: {}\nfetcher: {:?}\ncrawl_mode: {:?}",
                source.name,
                source.url,
                auth_label(&source.auth),
                source.fetcher,
                source.crawl_mode,
            );
            if source.crawl_mode == crate::model::config::CrawlMode::Listing {
                info.push_str(&format!(
                    "\nlink_selector: {}\ninterests: {}\nmax_links: {}",
                    source.link_selector.as_deref().unwrap_or("(none)"),
                    source.interests.join(", "),
                    source.max_links,
                ));
            }
            info.push_str("\n[Run Selected] [Edit] [New]");
            info
        })
        .unwrap_or_else(|| "name:\nurl:\nauth:\n[Run Selected] [Edit] [New]".to_string());
```

- [ ] **Step 3: Update editor to render listing fields**

In the editor rendering section, update the `fields` array (around line 87-95):

```rust
        let mut fields = vec![
            ("name", &editor.name, EditorField::Name),
            ("url", &editor.url, EditorField::Url),
            ("crawl_mode", &editor.crawl_mode, EditorField::CrawlMode),
            ("cookie env", &editor.cookie_env, EditorField::CookieEnv),
            ("selector", &editor.selector, EditorField::Selector),
            ("xpath", &editor.xpath, EditorField::XPath),
            ("include_tags", &editor.include_tags, EditorField::IncludeTags),
            ("exclude_tags", &editor.exclude_tags, EditorField::ExcludeTags),
        ];
        // Show listing-specific fields only in listing mode
        if editor.crawl_mode == "listing" {
            fields.push(("link_selector", &editor.link_selector, EditorField::LinkSelector));
            fields.push(("interests", &editor.interests, EditorField::Interests));
            fields.push(("max_links", &editor.max_links, EditorField::MaxLinks));
        }
```

- [ ] **Step 4: Run tests**

Run: `cargo test --lib tui::screens::crawl 2>&1 | tail -10`
Expected: all tests PASS

- [ ] **Step 5: Commit**

```bash
git add src/tui/screens/crawl.rs
git commit -m "feat(tui): render listing mode fields in crawl screen"
```

---

### Task 9: Validate Listing Sources

**Files:**
- Modify: `src/app/ui_facade.rs` — add validation for listing mode

- [ ] **Step 1: Write validation tests**

In `src/app/ui_facade.rs`, add to the test module:

```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --lib app::ui_facade::tests::test_validate_listing 2>&1 | tail -10`
Expected: first test FAIL (validation not implemented yet)

- [ ] **Step 3: Add validation logic**

In `validate_source_for_save`, add before the final `Ok(())` (before line 101):

```rust
    if source.crawl_mode == crate::model::config::CrawlMode::Listing
        && source.link_selector.is_none()
    {
        return Err(AppError::Config(format!(
            "listing 模式需要配置 link_selector: {}",
            source.name
        )));
    }
```

- [ ] **Step 4: Run tests**

Run: `cargo test --lib app::ui_facade::tests 2>&1 | tail -10`
Expected: all tests PASS

- [ ] **Step 5: Commit**

```bash
git add src/app/ui_facade.rs
git commit -m "feat(crawl): validate listing sources require link_selector"
```

---

### Task 10: Final Verification and Cleanup

- [ ] **Step 1: Run full test suite**

Run: `cargo test 2>&1 | tail -20`
Expected: all tests PASS

- [ ] **Step 2: Check for warnings**

Run: `cargo build 2>&1 | grep -i warning | head -20`
Expected: no warnings (or only pre-existing ones)

- [ ] **Step 3: Verify feature-gated builds**

Run: `cargo build --no-default-features 2>&1 | tail -5`
Expected: builds without crawl-support

- [ ] **Step 4: Final commit if cleanup needed**

```bash
git add -A
git commit -m "chore: cleanup listing crawl implementation"
```
