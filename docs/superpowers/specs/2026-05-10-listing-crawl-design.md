# Listing Crawl with LLM Filtering - Design Spec

## Problem

The current crawl system only supports single-page mode: given a URL, fetch and extract that one page. Users need to crawl content from listing pages (forum post lists, blog indexes) where the listing page shows many links, but only some are worth crawling.

**User story**: As a user, I configure a source with my interests (e.g., `["Rust", "LLM"]`). When I crawl that source, the system fetches the listing page, discovers all post links, uses an LLM to filter by my interests, and automatically crawls the selected content pages.

## Design Decisions

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Architecture | Trait-based (Approach C) | Follows existing PageFetcher/ContentExtractor/PageStore pattern |
| Content filtering | LLM-based | User explicitly chose LLM over rule-based or manual selection |
| Interests config | Per-source | Each source in sources.toml has its own interests field |
| Confirmation flow | Fully automatic | User pre-configures interests, no manual confirmation needed |
| LLM tier | Two-tier (strong/weak) | Use cheap model for simple tasks like filtering |
| Prompt design | GAT-based PromptTemplate trait | Type-safe, extensible for future prompt types |
| LLM fallback | Keyword matching | When LLM fails, fall back to title/summary text matching |

## Data Structures

### Source (new fields)

```rust
// model/config.rs

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CrawlMode {
    Single,   // Default: crawl the URL directly
    Listing,  // URL is a listing page, discover child links
}

impl Default for CrawlMode {
    fn default() -> Self { Self::Single }
}

pub struct Source {
    // ... existing fields ...
    #[serde(default)]
    pub crawl_mode: CrawlMode,
    #[serde(default)]
    pub link_selector: Option<String>,    // CSS selector for links on listing page
    #[serde(default)]
    pub interests: Vec<String>,           // Interest keywords for LLM filtering
    #[serde(default = "default_max_links")]
    pub max_links: usize,                 // Max links to crawl (default: 20)
}
```

### LinkMeta

```rust
// app/crawl/discoverer.rs

#[derive(Debug, Clone)]
pub struct LinkMeta {
    pub url: String,
    pub title: String,
    pub summary: Option<String>,
}
```

### AppConfig (new field)

```rust
pub struct AppConfig {
    // ... existing fields ...
    #[serde(default)]
    pub weak_llm: Option<LlmConfig>,  // Falls back to llm if None
}
```

### sources.toml Example

```toml
# Single page mode (existing, unchanged)
[[sources]]
name = "Rust Blog"
url = "https://blog.rust-lang.org/"

# Listing mode (new)
[[sources]]
name = "V2EX Rust"
url = "https://www.v2ex.com/?tab=hot"
crawl_mode = "listing"
link_selector = "a.topic-link"
interests = ["Rust", "LLM", "system programming"]
max_links = 20

# Listing mode + auth
[[sources]]
name = "Private Forum"
url = "https://forum.example.com/latest"
crawl_mode = "listing"
link_selector = "h3 a.title"
interests = ["project management", "architecture"]
auth = { cookie = { env = "FORUM_TOKEN" } }
max_links = 10
```

### config.toml Example

```toml
[llm]
provider = "openai"
model = "gpt-4o"

[llm.weak]
provider = "openai"
model = "gpt-4o-mini"

[crawl]
output_dir = "data/crawled"
delay_ms = 1000
```

## Modules

### 1. Prompt Module (src/prompt/)

New module with GAT-based `PromptTemplate` trait.

```
src/prompt/
  mod.rs              — PromptTemplate trait definition
  rag.rs              — RagPrompt (replaces hardcoded logic in rag_service.rs)
  listing_filter.rs   — ListingFilterPrompt
```

#### PromptTemplate Trait

```rust
pub trait PromptTemplate: Send + Sync {
    type Input<'a>;
    type Output;

    fn build_messages(&self, input: &Self::Input<'_>) -> Result<Vec<ChatMessage>>;
    fn parse_response(&self, response: &str) -> Result<Self::Output>;
}
```

#### ListingFilterPrompt

- **Input**: `{ links: &[LinkMeta], interests: &[String] }`
- **System message**: "你是一个内容筛选助手。根据用户感兴趣的主题，从链接列表中选出值得阅读的内容。只返回 JSON 数组，包含被选中链接的索引号。"
- **User message**: Lists interests as bullet points, lists links with index/title/summary
- **Output parsing**: Parse JSON array of indices, fallback to empty vec on parse failure
- **Fallback**: On LLM error, use keyword matching (interests substring match against title+summary)

#### RagPrompt

Replaces the hardcoded prompt construction in `rag_service.rs::build_messages()`. Same behavior, but now trait-based and testable independently.

### 2. Link Discoverer (src/app/crawl/discoverer.rs)

```
src/app/crawl/
  discoverer.rs   — LinkDiscoverer trait + HtmlLinkDiscoverer
```

#### LinkDiscoverer Trait

```rust
pub trait LinkDiscoverer: Send + Sync {
    fn discover(&self, source: &Source, page: &FetchedPage) -> Result<Vec<LinkMeta>>;
}
```

#### HtmlLinkDiscoverer

1. Parse HTML with `scraper::Html::parse` (already a dependency via crw-extract)
2. Apply `source.link_selector` CSS selector to find matching `<a>` elements
3. Extract from each `<a>`:
   - `href` → absolute URL (resolved against `page.final_url`)
   - Text content → `title`
   - Parent/sibling text → `summary` (best-effort, optional)
4. Deduplicate by URL
5. Limit to `source.max_links`
6. Error if `link_selector` is missing for listing mode

### 3. Content Filter (src/app/crawl/filter.rs)

```
src/app/crawl/
  filter.rs   — ContentFilter trait + LlmContentFilter
```

#### ContentFilter Trait

```rust
#[async_trait]
pub trait ContentFilter: Send + Sync {
    async fn filter(&self, links: &[LinkMeta], interests: &[String]) -> Result<Vec<LinkMeta>>;
}
```

#### LlmContentFilter

```rust
pub struct LlmContentFilter {
    llm: Box<dyn LlmProvider>,
    prompt: ListingFilterPrompt,
}
```

- Uses `ListingFilterPrompt` to build messages and parse response
- Uses weak LLM provider
- On failure, returns error (caller handles fallback)

### 4. CrawlService Changes (src/app/crawl_service.rs)

#### Extended Constructor

```rust
impl CrawlService {
    pub fn new(config: CrawlConfig, app_config: &AppConfig) -> Result<Self> {
        // ... existing fields ...
        let discoverer = HtmlLinkDiscoverer;
        let weak_llm = provider::llm::create_weak_provider(app_config)?;
        let filter = LlmContentFilter::new(weak_llm, ListingFilterPrompt);
        Ok(Self { fetcher, extractor, store, config, discoverer, filter })
    }
}
```

#### New crawl_listing Method

```rust
pub async fn crawl_listing(&self, source: &Source) -> Result<CrawlReport> {
    let listing_page = self.fetcher.fetch(source).await?;
    let links = self.discoverer.discover(source, &listing_page)?;

    let filtered = if source.interests.is_empty() {
        links
    } else {
        filter_with_fallback(&self.filter, &links, &source.interests).await
    };

    let mut report = CrawlReport::new();
    for link in &filtered {
        let mut content_source = source.clone();
        content_source.url = link.url.clone();
        content_source.crawl_mode = CrawlMode::Single;

        match self.crawl_source(&content_source).await {
            Ok(path) => { report.success += 1; }
            Err(e) => { report.failed += 1; report.errors.push(...); }
        }
        tokio::time::sleep(Duration::from_millis(self.config.delay_ms)).await;
    }
    Ok(report)
}
```

#### crawl_all Routing

```rust
pub async fn crawl_all(&self, sources: &[Source]) -> CrawlReport {
    let mut report = CrawlReport::new();
    for source in sources {
        match source.crawl_mode {
            CrawlMode::Single => {
                match self.crawl_source(source).await {
                    Ok(_) => report.success += 1,
                    Err(e) => { report.failed += 1; report.errors.push(e.to_string()); }
                }
            }
            CrawlMode::Listing => {
                match self.crawl_listing(source).await {
                    Ok(r) => { report.success += r.success; report.failed += r.failed; report.errors.extend(r.errors); }
                    Err(e) => { report.failed += 1; report.errors.push(e.to_string()); }
                }
            }
        };
    }
    report
}
```

### 5. Provider Changes (src/provider/llm/mod.rs)

```rust
pub fn create_weak_provider(config: &AppConfig) -> Result<Box<dyn LlmProvider>> {
    let weak_config = config.weak_llm.as_ref().unwrap_or(&config.llm);
    create_provider(weak_config)
}
```

### 6. TUI Changes

#### Source Editor New Fields

When `crawl_mode` is `listing`, show additional fields:
- `link_selector`: text input
- `interests`: comma-separated text input
- `max_links`: number input

When `crawl_mode` is `single` (default), hide these fields.

#### Crawl Screen

No structural changes to layout. The source list and detail pane already work.

### 7. CLI Changes

No changes needed. The existing `kairo crawl` command iterates sources and calls `crawl_all`, which now routes by `crawl_mode` automatically.

## Error Handling

| Scenario | Behavior |
|----------|----------|
| `link_selector` missing for listing mode | Return error at crawl time with actionable message |
| Listing page fetch fails | Skip source, add to CrawlReport.errors |
| Selector matches no links | Warning + empty report |
| LLM call fails | Fallback to keyword matching |
| LLM returns invalid JSON | Fallback to keyword matching |
| Content page fetch/extract fails | Skip link, continue (existing behavior) |
| `interests` empty + listing mode | Select all links (no LLM call) |

### Fallback: Keyword Matching

```rust
fn keyword_filter(links: &[LinkMeta], interests: &[String]) -> Vec<LinkMeta> {
    links.iter()
        .filter(|link| {
            let text = format!("{} {}", link.title, link.summary.as_deref().unwrap_or(""));
            interests.iter().any(|interest| text.contains(interest))
        })
        .cloned()
        .collect()
}
```

## Data Flow

```
sources.toml (crawl_mode=listing, interests, link_selector)
    │
    ▼
CrawlService::crawl_listing(source)
    │
    ├── HttpFetcher::fetch(source.url)
    │       ▼ FetchedPage (listing page HTML)
    │
    ├── HtmlLinkDiscoverer::discover(source, fetched_page)
    │       ▼ Vec<LinkMeta> (urls + titles + summaries)
    │
    ├── LlmContentFilter::filter(links, interests)  [weak model]
    │       ▼ Vec<LinkMeta> (filtered)
    │
    └── for each LinkMeta:
            HttpFetcher::fetch(link.url)
            CrwContentExtractor::extract(source, fetched_page)
            MarkdownFileStore::save(source, extracted_page)
                ▼ CrawlReport (success/failed/errors)
```

## Module Dependency

```
cli/crawl.rs
    │
    ▼
app/crawl_service.rs  ──→  app/crawl/fetcher.rs
    │                 ──→  app/crawl/extractor.rs
    │                 ──→  app/crawl/store.rs
    │                 ──→  app/crawl/discoverer.rs  (new)
    │                 ──→  app/crawl/filter.rs      (new)
    │                 ──→  prompt/listing_filter.rs  (new)
    │
    ▼
provider/llm/mod.rs   ──→  create_weak_provider (new)
model/config.rs       ──→  CrawlMode, Source.interests, weak_llm (new)
```

## Dependencies

| Crate | Purpose | Status |
|-------|---------|--------|
| `scraper` | HTML parsing + CSS selector | Already transitive dep via crw-extract |
| `url` | Relative URL resolution | Need to add to Cargo.toml |
| `serde_json` | Parse LLM JSON response | Already in Cargo.toml |

## File Inventory

### New Files

| Path | Purpose |
|------|---------|
| `src/prompt/mod.rs` | PromptTemplate trait |
| `src/prompt/rag.rs` | RagPrompt implementation |
| `src/prompt/listing_filter.rs` | ListingFilterPrompt implementation |
| `src/app/crawl/discoverer.rs` | LinkDiscoverer trait + HtmlLinkDiscoverer |
| `src/app/crawl/filter.rs` | ContentFilter trait + LlmContentFilter |

### Modified Files

| Path | Changes |
|------|---------|
| `src/model/config.rs` | Add CrawlMode, Source new fields, AppConfig.weak_llm |
| `src/app/crawl_service.rs` | Add crawl_listing, modify constructor, route in crawl_all |
| `src/app/crawl/mod.rs` | Export discoverer, filter modules |
| `src/provider/llm/mod.rs` | Add create_weak_provider |
| `src/app/rag_service.rs` | Refactor to use RagPrompt (optional, can defer) |
| `src/tui/screens/crawl.rs` | Editor fields for listing mode |
| `src/tui/mod.rs` | Handle new editor fields |
| `src/tui/app.rs` | Source editor state for new fields |
| `src/lib.rs` | Export prompt module |

## Out of Scope

- Recursive/deep crawling (follow links from content pages)
- RSS/Atom feed support
- Scheduled/periodic crawling
- Incremental crawling (URL dedup / already-crawled tracking)
- Browser-based fetchers (CrwRenderer, CrwServer, BrowserProfile)
- Login automation
- LLM-based question rewriting for RAG (separate feature, same prompt module)
