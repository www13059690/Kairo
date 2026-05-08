# Authenticated Crawl Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Refactor `crawl` into a trait-based CRW-first pipeline and add basic Cookie/Header authentication for sites that require login.

**Architecture:** `CrawlService` becomes an orchestrator over `PageFetcher`, `ContentExtractor`, and `PageStore`. The first implementation keeps HTTP fetching via `reqwest`, upgrades extraction to `crw_extract::extract`, and stores Markdown with the existing filename rules.

**Tech Stack:** Rust 2024, tokio, reqwest, serde/toml, crw-extract 0.3.5, crw-core 0.3.6, async-trait.

---

## File Structure

- Modify: `Cargo.toml`
  - Add direct `crw-core = "0.3.6"` dependency used by `crw_extract::ExtractOptions` formats.
- Modify: `src/model/config.rs`
  - Extend `Source` with defaulted `fetcher`, `extractor`, `auth`, `selector`, `xpath`, `only_main_content`, `include_tags`, and `exclude_tags`.
  - Add `FetcherKind`, `ExtractorKind`, and `AuthConfig`.
  - Add config/default/serde tests.
- Modify: `src/app/mod.rs`
  - Export the new `app::crawl` module behind `crawl-support`.
- Create: `src/app/crawl/mod.rs`
  - Re-export crawl pipeline modules.
- Create: `src/app/crawl/auth.rs`
  - Expand `${ENV}` placeholders and apply Cookie/Header auth to `reqwest::RequestBuilder`.
  - Redact sensitive values in error-safe messages.
- Create: `src/app/crawl/fetcher.rs`
  - Define `PageFetcher`, `FetchedPage`, `RenderedWith`, and `HttpFetcher`.
- Create: `src/app/crawl/extractor.rs`
  - Define `ContentExtractor`, `ExtractedPage`, and `CrwContentExtractor`.
- Create: `src/app/crawl/store.rs`
  - Define `PageStore` and `MarkdownFileStore`.
- Modify: `src/app/crawl_service.rs`
  - Keep `CrawlService`, `CrawlReport`, `sanitize_filename`, and `sanitize_dir_name`.
  - Replace direct HTTP/extraction/save logic with pipeline calls.
- Modify: `src/cli/crawl.rs`
  - Keep behavior unchanged; update temporary `--url` source construction to use `Source::new`.

---

### Task 1: Extend Crawl Source Configuration

**Files:**
- Modify: `Cargo.toml`
- Modify: `src/model/config.rs`

- [ ] **Step 1: Write failing config tests**

Add these tests in `src/model/config.rs` under the existing `#[cfg(test)]` module:

```rust
#[test]
fn test_source_minimal_defaults() {
    let toml_str = r#"
name = "Rust Blog"
url = "https://blog.rust-lang.org"
"#;
    let source: Source = toml::from_str(toml_str).unwrap();
    assert_eq!(source.name, "Rust Blog");
    assert_eq!(source.url, "https://blog.rust-lang.org");
    assert_eq!(source.fetcher, FetcherKind::Http);
    assert_eq!(source.extractor, ExtractorKind::Crw);
    assert_eq!(source.auth, AuthConfig::None);
    assert!(source.selector.is_none());
    assert!(source.xpath.is_none());
    assert_eq!(source.only_main_content, Some(true));
    assert!(source.include_tags.is_empty());
    assert!(source.exclude_tags.is_empty());
}

#[test]
fn test_source_cookie_auth_deserializes() {
    let toml_str = r#"
name = "Private Wiki"
url = "https://wiki.example.com/page"
fetcher = "http"
extractor = "crw"
selector = "main"

[auth]
type = "cookie"
env = "PRIVATE_WIKI_COOKIE"
"#;
    let source: Source = toml::from_str(toml_str).unwrap();
    assert_eq!(source.fetcher, FetcherKind::Http);
    assert_eq!(source.extractor, ExtractorKind::Crw);
    assert_eq!(source.selector.as_deref(), Some("main"));
    assert_eq!(
        source.auth,
        AuthConfig::Cookie {
            env: "PRIVATE_WIKI_COOKIE".to_string()
        }
    );
}

#[test]
fn test_source_headers_auth_deserializes() {
    let toml_str = r#"
name = "Private Docs"
url = "https://docs.example.com/private"

[auth]
type = "headers"

[auth.headers]
Authorization = "Bearer ${DOCS_TOKEN}"
X-API-Key = "${DOCS_API_KEY}"
"#;
    let source: Source = toml::from_str(toml_str).unwrap();
    match source.auth {
        AuthConfig::Headers { headers } => {
            assert_eq!(
                headers.get("Authorization").map(String::as_str),
                Some("Bearer ${DOCS_TOKEN}")
            );
            assert_eq!(
                headers.get("X-API-Key").map(String::as_str),
                Some("${DOCS_API_KEY}")
            );
        }
        other => panic!("expected headers auth, got {other:?}"),
    }
}

#[test]
fn test_sources_config_keeps_old_format() {
    let toml_str = r#"
[[sources]]
name = "Rust Blog"
url = "https://blog.rust-lang.org"
"#;
    let config: SourcesConfig = toml::from_str(toml_str).unwrap();
    assert_eq!(config.sources.len(), 1);
    assert_eq!(config.sources[0].fetcher, FetcherKind::Http);
    assert_eq!(config.sources[0].auth, AuthConfig::None);
}
```

- [ ] **Step 2: Run the config tests and verify they fail**

Run:

```powershell
cargo test model::config::tests::test_source
```

Expected: FAIL because `FetcherKind`, `ExtractorKind`, `AuthConfig`, and extra `Source` fields do not exist yet.

- [ ] **Step 3: Add dependency and config types**

In `Cargo.toml`, add:

```toml
crw-core = { version = "0.3.6", optional = true }
```

Update features:

```toml
crawl-support = ["dep:crw-extract", "dep:crw-core"]
```

In `src/model/config.rs`, replace the current `Source` definition with:

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FetcherKind {
    Http,
    CrwRenderer,
    CrwServer,
    BrowserProfile,
}

impl Default for FetcherKind {
    fn default() -> Self {
        Self::Http
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ExtractorKind {
    Crw,
}

impl Default for ExtractorKind {
    fn default() -> Self {
        Self::Crw
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum AuthConfig {
    None,
    Cookie { env: String },
    Headers {
        headers: std::collections::BTreeMap<String, String>,
    },
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self::None
    }
}

fn default_only_main_content() -> Option<bool> {
    Some(true)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub fetcher: FetcherKind,
    #[serde(default)]
    pub extractor: ExtractorKind,
    #[serde(default)]
    pub auth: AuthConfig,
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub xpath: Option<String>,
    #[serde(default = "default_only_main_content")]
    pub only_main_content: Option<bool>,
    #[serde(default)]
    pub include_tags: Vec<String>,
    #[serde(default)]
    pub exclude_tags: Vec<String>,
}

impl Source {
    pub fn new(name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            fetcher: FetcherKind::default(),
            extractor: ExtractorKind::default(),
            auth: AuthConfig::default(),
            selector: None,
            xpath: None,
            only_main_content: default_only_main_content(),
            include_tags: Vec::new(),
            exclude_tags: Vec::new(),
        }
    }
}
```

- [ ] **Step 4: Update existing `Source` construction**

In `src/cli/crawl.rs`, change custom URL source creation to:

```rust
return Ok(vec![Source::new("custom-url", url.clone())]);
```

- [ ] **Step 5: Run config tests and verify they pass**

Run:

```powershell
cargo test model::config::tests::test_source
```

Expected: PASS.

- [ ] **Step 6: Commit Task 1**

Run:

```powershell
git add Cargo.toml Cargo.lock src/model/config.rs src/cli/crawl.rs
git commit -m "feat: extend crawl source config"
```

---

### Task 2: Add Auth and HTTP Fetcher Modules

**Files:**
- Create: `src/app/crawl/mod.rs`
- Create: `src/app/crawl/auth.rs`
- Create: `src/app/crawl/fetcher.rs`
- Modify: `src/app/mod.rs`

- [ ] **Step 1: Write failing auth tests**

Create `src/app/crawl/auth.rs` with the tests first:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::AuthConfig;
    use std::collections::BTreeMap;

    #[test]
    fn test_expand_env_placeholders_replaces_values() {
        unsafe {
            std::env::set_var("P_RAG_TEST_TOKEN", "abc123");
        }

        let value = expand_env_placeholders("Bearer ${P_RAG_TEST_TOKEN}").unwrap();
        assert_eq!(value, "Bearer abc123");

        unsafe {
            std::env::remove_var("P_RAG_TEST_TOKEN");
        }
    }

    #[test]
    fn test_expand_env_placeholders_errors_on_missing_env() {
        unsafe {
            std::env::remove_var("P_RAG_MISSING_TOKEN");
        }

        let err = expand_env_placeholders("Bearer ${P_RAG_MISSING_TOKEN}").unwrap_err();
        assert!(err.to_string().contains("P_RAG_MISSING_TOKEN"));
        assert!(!err.to_string().contains("Bearer"));
    }

    #[test]
    fn test_resolve_auth_headers_from_cookie_env() {
        unsafe {
            std::env::set_var("P_RAG_TEST_COOKIE", "sid=abc; theme=dark");
        }

        let auth = AuthConfig::Cookie {
            env: "P_RAG_TEST_COOKIE".to_string(),
        };
        let headers = resolve_auth_headers(&auth).unwrap();
        assert_eq!(headers.len(), 1);
        assert_eq!(headers[0].0, reqwest::header::COOKIE);
        assert_eq!(headers[0].1.to_str().unwrap(), "sid=abc; theme=dark");

        unsafe {
            std::env::remove_var("P_RAG_TEST_COOKIE");
        }
    }

    #[test]
    fn test_resolve_auth_headers_from_headers_map() {
        unsafe {
            std::env::set_var("P_RAG_TEST_TOKEN", "secret-token");
        }

        let mut map = BTreeMap::new();
        map.insert(
            "Authorization".to_string(),
            "Bearer ${P_RAG_TEST_TOKEN}".to_string(),
        );
        let auth = AuthConfig::Headers { headers: map };
        let headers = resolve_auth_headers(&auth).unwrap();
        assert_eq!(headers.len(), 1);
        assert_eq!(headers[0].0, reqwest::header::AUTHORIZATION);
        assert_eq!(headers[0].1.to_str().unwrap(), "Bearer secret-token");

        unsafe {
            std::env::remove_var("P_RAG_TEST_TOKEN");
        }
    }
}
```

- [ ] **Step 2: Run auth tests and verify they fail**

Run:

```powershell
cargo test app::crawl::auth::tests
```

Expected: FAIL because `app::crawl` is not exported and auth functions do not exist.

- [ ] **Step 3: Export crawl module**

Create `src/app/crawl/mod.rs`:

```rust
pub mod auth;
pub mod extractor;
pub mod fetcher;
pub mod store;
```

Add to `src/app/mod.rs`:

```rust
#[cfg(feature = "crawl-support")]
pub mod crawl;
```

- [ ] **Step 4: Implement auth helpers**

Implement `src/app/crawl/auth.rs` above the tests:

```rust
use crate::infra::error::{AppError, Result};
use crate::model::config::AuthConfig;
use reqwest::header::{HeaderName, HeaderValue, COOKIE};

pub fn resolve_auth_headers(auth: &AuthConfig) -> Result<Vec<(HeaderName, HeaderValue)>> {
    match auth {
        AuthConfig::None => Ok(Vec::new()),
        AuthConfig::Cookie { env } => {
            let value = std::env::var(env).map_err(|_| {
                AppError::Config(format!("认证 Cookie 环境变量不存在或不可读取: {env}"))
            })?;
            if value.trim().is_empty() {
                return Err(AppError::Config(format!(
                    "认证 Cookie 环境变量为空: {env}"
                )));
            }
            let header_value = HeaderValue::from_str(&value).map_err(|e| {
                AppError::Config(format!("认证 Cookie 环境变量 {env} 不是合法 Header: {e}"))
            })?;
            Ok(vec![(COOKIE, header_value)])
        }
        AuthConfig::Headers { headers } => {
            let mut resolved = Vec::with_capacity(headers.len());
            for (name, value) in headers {
                let header_name = HeaderName::from_bytes(name.as_bytes()).map_err(|e| {
                    AppError::Config(format!("认证 Header 名称不合法: {name}: {e}"))
                })?;
                let expanded = expand_env_placeholders(value)?;
                if expanded.trim().is_empty() {
                    return Err(AppError::Config(format!(
                        "认证 Header 值为空: {name}"
                    )));
                }
                let header_value = HeaderValue::from_str(&expanded).map_err(|e| {
                    AppError::Config(format!("认证 Header 值不合法: {name}: {e}"))
                })?;
                resolved.push((header_name, header_value));
            }
            Ok(resolved)
        }
    }
}

pub fn expand_env_placeholders(value: &str) -> Result<String> {
    let mut result = String::new();
    let mut rest = value;

    while let Some(start) = rest.find("${") {
        let (before, after_start) = rest.split_at(start);
        result.push_str(before);
        let after_start = &after_start[2..];
        let end = after_start.find('}').ok_or_else(|| {
            AppError::Config("认证 Header 环境变量占位符缺少右花括号".to_string())
        })?;
        let env_name = &after_start[..end];
        if env_name.trim().is_empty() {
            return Err(AppError::Config(
                "认证 Header 环境变量占位符为空".to_string(),
            ));
        }
        let env_value = std::env::var(env_name).map_err(|_| {
            AppError::Config(format!("认证 Header 环境变量不存在或不可读取: {env_name}"))
        })?;
        result.push_str(&env_value);
        rest = &after_start[end + 1..];
    }

    result.push_str(rest);
    Ok(result)
}
```

- [ ] **Step 5: Write failing fetcher tests**

Append tests to `src/app/crawl/fetcher.rs` after creating the file:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::{AuthConfig, Source};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    fn run_one_request_server(response: &'static str) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0_u8; 8192];
            let size = stream.read(&mut buffer).unwrap();
            let request = String::from_utf8_lossy(&buffer[..size]).to_string();
            stream.write_all(response.as_bytes()).unwrap();
            request
        });
        (format!("http://{addr}"), handle)
    }

    #[tokio::test]
    async fn test_http_fetcher_sends_cookie_header() {
        unsafe {
            std::env::set_var("P_RAG_FETCH_COOKIE", "sid=abc");
        }

        let response = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 31\r\n\r\n<html><body>private</body></html>";
        let (url, handle) = run_one_request_server(response);
        let mut source = Source::new("private", url);
        source.auth = AuthConfig::Cookie {
            env: "P_RAG_FETCH_COOKIE".to_string(),
        };

        let fetcher = HttpFetcher::new(5, "P_RAG test".to_string()).unwrap();
        let page = fetcher.fetch(&source).await.unwrap();
        let request = handle.join().unwrap();

        assert!(request.contains("cookie: sid=abc") || request.contains("Cookie: sid=abc"));
        assert_eq!(page.rendered_with, RenderedWith::Http);
        assert!(page.html.contains("private"));

        unsafe {
            std::env::remove_var("P_RAG_FETCH_COOKIE");
        }
    }

    #[tokio::test]
    async fn test_http_fetcher_reports_unauthorized_status() {
        let response = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n";
        let (url, _handle) = run_one_request_server(response);
        let source = Source::new("private", url);

        let fetcher = HttpFetcher::new(5, "P_RAG test".to_string()).unwrap();
        let err = fetcher.fetch(&source).await.unwrap_err();
        assert!(err.to_string().contains("401"));
        assert!(err.to_string().contains("认证"));
    }
}
```

- [ ] **Step 6: Implement fetcher**

Add `src/app/crawl/fetcher.rs`:

```rust
use crate::app::crawl::auth::resolve_auth_headers;
use crate::infra::error::{AppError, Result};
use crate::model::config::Source;
use async_trait::async_trait;
use reqwest::Client;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderedWith {
    Http,
    CrwRenderer,
    CrwServer,
    BrowserProfile,
}

impl RenderedWith {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::CrwRenderer => "crw-renderer",
            Self::CrwServer => "crw-server",
            Self::BrowserProfile => "browser-profile",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FetchedPage {
    pub source_url: String,
    pub final_url: String,
    pub html: String,
    pub status: Option<u16>,
    pub elapsed_ms: u64,
    pub rendered_with: RenderedWith,
}

#[async_trait]
pub trait PageFetcher: Send + Sync {
    async fn fetch(&self, source: &Source) -> Result<FetchedPage>;
}

pub struct HttpFetcher {
    client: Client,
    timeout: Duration,
}

impl HttpFetcher {
    pub fn new(timeout_secs: u64, user_agent: String) -> Result<Self> {
        let timeout = Duration::from_secs(timeout_secs);
        let client = Client::builder()
            .timeout(timeout)
            .user_agent(user_agent)
            .build()?;
        Ok(Self { client, timeout })
    }
}

#[async_trait]
impl PageFetcher for HttpFetcher {
    async fn fetch(&self, source: &Source) -> Result<FetchedPage> {
        let started = Instant::now();
        let mut request = self.client.get(&source.url).timeout(self.timeout);

        for (name, value) in resolve_auth_headers(&source.auth)? {
            request = request.header(name, value);
        }

        let response = request.send().await?;
        let status = response.status();
        let final_url = response.url().to_string();

        if status == reqwest::StatusCode::UNAUTHORIZED
            || status == reqwest::StatusCode::FORBIDDEN
        {
            return Err(AppError::Config(format!(
                "HTTP {}，认证可能失效或权限不足: {}",
                status.as_u16(),
                source.name
            )));
        }

        let response = response.error_for_status()?;
        let html = response.text().await?;
        if html.trim().is_empty() {
            return Err(AppError::Config(format!(
                "页面 HTML 为空，可能需要认证或 JS 渲染: {}",
                source.name
            )));
        }

        Ok(FetchedPage {
            source_url: source.url.clone(),
            final_url,
            html,
            status: Some(status.as_u16()),
            elapsed_ms: started.elapsed().as_millis() as u64,
            rendered_with: RenderedWith::Http,
        })
    }
}
```

- [ ] **Step 7: Run auth/fetcher tests and verify they pass**

Run:

```powershell
cargo test app::crawl
```

Expected: PASS.

- [ ] **Step 8: Commit Task 2**

Run:

```powershell
git add src/app/mod.rs src/app/crawl/mod.rs src/app/crawl/auth.rs src/app/crawl/fetcher.rs
git commit -m "feat: add crawl auth and http fetcher"
```

---

### Task 3: Add CRW Extractor and Markdown Store

**Files:**
- Create: `src/app/crawl/extractor.rs`
- Create: `src/app/crawl/store.rs`
- Modify: `src/app/crawl_service.rs`

- [ ] **Step 1: Write failing extractor tests**

Create `src/app/crawl/extractor.rs` with tests:

```rust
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
```

- [ ] **Step 2: Write failing store tests**

Create `src/app/crawl/store.rs` with tests:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::Source;

    #[tokio::test]
    async fn test_markdown_file_store_saves_under_source_dir() {
        let dir = std::env::temp_dir().join("p_rag_crawl_store_test");
        let _ = std::fs::remove_dir_all(&dir);

        let store = MarkdownFileStore::new(dir.to_string_lossy().to_string());
        let source = Source::new("Private Wiki", "https://wiki.example.com/page");
        let page = ExtractedPage {
            title: "Hello World!".to_string(),
            markdown: "# Hello\n\nWorld".to_string(),
            links: Vec::new(),
        };

        let path = store.save(&source, &page).await.unwrap();
        assert!(path.ends_with("private-wiki/hello-world.md"));
        assert_eq!(tokio::fs::read_to_string(&path).await.unwrap(), "# Hello\n\nWorld");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
```

- [ ] **Step 3: Run extractor/store tests and verify they fail**

Run:

```powershell
cargo test app::crawl
```

Expected: FAIL because implementation types do not exist yet.

- [ ] **Step 4: Implement extractor**

Add `src/app/crawl/extractor.rs` above tests:

```rust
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
```

- [ ] **Step 5: Move filename helpers into a public store implementation**

In `src/app/crawl/store.rs`, import the existing helpers from `crawl_service`:

```rust
use crate::app::crawl::extractor::ExtractedPage;
use crate::app::crawl_service::{sanitize_dir_name, sanitize_filename};
use crate::infra::error::Result;
use crate::model::config::Source;
use async_trait::async_trait;
use std::path::{Path, PathBuf};

#[async_trait]
pub trait PageStore: Send + Sync {
    async fn save(&self, source: &Source, page: &ExtractedPage) -> Result<PathBuf>;
}

pub struct MarkdownFileStore {
    output_dir: String,
}

impl MarkdownFileStore {
    pub fn new(output_dir: String) -> Self {
        Self { output_dir }
    }
}

#[async_trait]
impl PageStore for MarkdownFileStore {
    async fn save(&self, source: &Source, page: &ExtractedPage) -> Result<PathBuf> {
        let dir_name = sanitize_dir_name(&source.name);
        let file_name = sanitize_filename(&page.title);
        let output_dir = Path::new(&self.output_dir).join(dir_name);
        tokio::fs::create_dir_all(&output_dir).await?;

        let file_path = output_dir.join(format!("{file_name}.md"));
        tokio::fs::write(&file_path, &page.markdown).await?;

        Ok(file_path)
    }
}
```

- [ ] **Step 6: Run extractor/store tests and verify they pass**

Run:

```powershell
cargo test app::crawl
```

Expected: PASS.

- [ ] **Step 7: Commit Task 3**

Run:

```powershell
git add src/app/crawl/extractor.rs src/app/crawl/store.rs src/app/crawl_service.rs
git commit -m "feat: add crw extractor and markdown store"
```

---

### Task 4: Refactor CrawlService to Use the Pipeline

**Files:**
- Modify: `src/app/crawl_service.rs`
- Modify: `src/cli/crawl.rs`

- [ ] **Step 1: Write failing service tests**

Add tests in `src/app/crawl_service.rs` under existing tests:

```rust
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
```

This test is expected to compile after the pipeline refactor and must continue to pass.

- [ ] **Step 2: Run crawl service tests**

Run:

```powershell
cargo test app::crawl_service::tests
```

Expected before refactor: may pass or fail depending on intermediate state; after refactor it must pass.

- [ ] **Step 3: Refactor `CrawlService` fields and constructor**

In `src/app/crawl_service.rs`, replace direct `reqwest::Client` storage with concrete first-version pipeline fields:

```rust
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
```

Constructor:

```rust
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
```

- [ ] **Step 4: Refactor `crawl_source`**

Replace `scrape_url` usage:

```rust
async fn crawl_source(&self, source: &Source) -> Result<PathBuf> {
    match source.fetcher {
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
```

Remove old `scrape_url` and `save_markdown` methods from `CrawlService`. Keep `sanitize_filename` and `sanitize_dir_name`.

- [ ] **Step 5: Update `src/cli/crawl.rs` source construction**

Ensure custom URL source uses:

```rust
return Ok(vec![Source::new("custom-url", url.clone())]);
```

- [ ] **Step 6: Run crawl service and CLI tests**

Run:

```powershell
cargo test crawl
```

Expected: PASS.

- [ ] **Step 7: Commit Task 4**

Run:

```powershell
git add src/app/crawl_service.rs src/cli/crawl.rs
git commit -m "refactor: use crawl pipeline"
```

---

### Task 5: Full Verification and Final Commit Hygiene

**Files:**
- Verify all changed files.

- [ ] **Step 1: Format**

Run:

```powershell
cargo fmt
```

Expected: exit code 0.

- [ ] **Step 2: Build/check**

Run:

```powershell
cargo check
```

Expected: exit code 0.

- [ ] **Step 3: Full test suite**

Run:

```powershell
cargo test
```

Expected: all tests pass.

- [ ] **Step 4: Inspect git diff**

Run:

```powershell
git status --short
git diff --stat
git diff
```

Expected: only authenticated crawl implementation files are modified. Existing unrelated untracked files remain untracked and must not be staged.

- [ ] **Step 5: Commit any uncommitted implementation changes**

If formatting or final fixes changed files after Task 4, run:

```powershell
git add Cargo.toml Cargo.lock src/model/config.rs src/app/mod.rs src/app/crawl src/app/crawl_service.rs src/cli/crawl.rs
git commit -m "test: verify authenticated crawl pipeline"
```

Expected: commit succeeds, or no commit is needed because Task 1-4 commits already contain all final changes.
