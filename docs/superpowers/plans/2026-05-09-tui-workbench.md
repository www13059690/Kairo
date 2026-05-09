# TUI Workbench Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an optional low-overhead TUI workbench for document import and crawl source management.

**Architecture:** Add a shared app facade that both CLI and TUI can call. Keep TUI behind `tui-support`, do not add it to default features, and keep the dependency direction as `cli/tui -> app -> infra/model/store`.

**Tech Stack:** Rust 2024, `ratatui`, `crossterm`, `clap`, existing `tokio`, `toml`, `qdrant-client`, app services.

---

## File Structure

Create these files:

- `src/app/ui_facade.rs`: shared app-facing functions and DTOs for CLI/TUI: context loading, source load/save, crawl execution, document import/list/delete.
- `src/tui/mod.rs`: feature-gated TUI module entry.
- `src/tui/app.rs`: `UiState`, tab/focus/job state, pure event transitions.
- `src/tui/events.rs`: terminal event mapping from `crossterm` to app-level actions.
- `src/tui/screens/mod.rs`: screen exports.
- `src/tui/screens/documents.rs`: Documents screen rendering.
- `src/tui/screens/crawl.rs`: Crawl screen rendering.
- `src/tui/screens/source_editor.rs`: Source editor model, validation, conversion to/from `Source`.
- `src/tui/screens/jobs.rs`: Jobs screen rendering.
- `src/tui/screens/config.rs`: Config screen rendering.
- `src/cli/ui.rs`: CLI command handler for `P_RAG.exe ui`.

Modify these files:

- `Cargo.toml`: add optional `ratatui` and `crossterm`, add `tui-support` feature outside default features.
- `src/app/mod.rs`: export `ui_facade`.
- `src/cli/args.rs`: add `Commands::Ui(UiArgs)` and `UiArgs`.
- `src/cli/mod.rs`: export `ui`.
- `src/main.rs`: dispatch `Commands::Ui`.
- `src/app/doc_service.rs`: expose structured import result and document list/delete helpers.
- `src/cli/doc.rs`: route `doc list/remove` through shared document app logic instead of placeholder output.
- `src/infra/error.rs`: add TOML serialization error conversion if needed by source save.

Important existing constraints:

- `DocService::add` currently ignores `skip_existing`; do not invent dedupe behavior in TUI. First version should pass the flag through facade and record that it is not enforced until document import supports stable document identity.
- `doc list` and `doc remove` are currently placeholders. They must be implemented in app/service before TUI calls them.
- `crawl-support` is already default-enabled. `tui-support` must stay optional and off by default.
- `crw-renderer`, `crw-server`, and `browser-profile` fetchers are reserved but not implemented. TUI may display them but must prevent running them.

---

### Task 1: Add Optional TUI Feature and Command Wiring

**Files:**
- Modify: `Cargo.toml`
- Modify: `src/cli/args.rs`
- Modify: `src/cli/mod.rs`
- Create: `src/cli/ui.rs`
- Modify: `src/main.rs`

- [ ] **Step 1: Write the command wiring test**

Add this test to `src/cli/args.rs` under a new `#[cfg(test)] mod ui_tests` or into the existing tests if present:

```rust
#[cfg(test)]
mod ui_tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn test_parse_ui_command_defaults() {
        let cli = Cli::parse_from(["qdrant-cli", "ui"]);
        match cli.command {
            Commands::Ui(args) => {
                assert!(args.sources.is_none());
            }
            _ => panic!("expected ui command"),
        }
    }

    #[test]
    fn test_parse_ui_command_sources_path() {
        let cli = Cli::parse_from(["qdrant-cli", "ui", "--sources", "custom-sources.toml"]);
        match cli.command {
            Commands::Ui(args) => {
                assert_eq!(
                    args.sources.as_deref(),
                    Some(std::path::Path::new("custom-sources.toml"))
                );
            }
            _ => panic!("expected ui command"),
        }
    }
}
```

- [ ] **Step 2: Run the focused test and verify it fails**

Run:

```powershell
cargo test cli::args::ui_tests --no-default-features
```

Expected: fail to compile because `Commands::Ui` and `UiArgs` do not exist.

- [ ] **Step 3: Add dependencies and feature**

Modify `Cargo.toml`:

```toml
ratatui = { version = "0.29", optional = true }
crossterm = { version = "0.28", optional = true }

[features]
default = ["pdf-support", "docx-support", "pptx-support", "crawl-support"]
pdf-support = ["dep:pdf-extract"]
docx-support = []
pptx-support = []
crawl-support = ["dep:crw-extract", "dep:crw-core"]
tui-support = ["dep:ratatui", "dep:crossterm"]
```

Keep `tui-support` out of `default`.

- [ ] **Step 4: Add CLI args**

Modify `src/cli/args.rs`:

```rust
#[derive(Subcommand)]
pub enum Commands {
    // existing variants...
    /// 低开销终端界面，用于文档导入和爬取管理
    Ui(UiArgs),
}

#[derive(Parser, Clone)]
pub struct UiArgs {
    /// sources.toml 路径
    #[arg(short, long)]
    pub sources: Option<PathBuf>,
}
```

Place `UiArgs` near `CrawlArgs` so the TUI-related command is easy to find.

- [ ] **Step 5: Add feature-gated UI command handler**

Create `src/cli/ui.rs`:

```rust
use crate::cli::args::UiArgs;
use crate::infra::error::{AppError, Result};
use crate::model::config::AppConfig;

pub async fn handle(
    args: UiArgs,
    config: &AppConfig,
    config_path: Option<&std::path::Path>,
) -> Result<()> {
    #[cfg(not(feature = "tui-support"))]
    {
        let _ = (args, config, config_path);
        return Err(AppError::Config(
            "ui 功能未启用，请使用 tui-support feature 编译".to_string(),
        ));
    }

    #[cfg(feature = "tui-support")]
    {
        crate::tui::run(args, config, config_path).await
    }
}
```

- [ ] **Step 6: Export the CLI module**

Modify `src/cli/mod.rs`:

```rust
pub mod ui;
```

- [ ] **Step 7: Dispatch the command**

Modify `src/main.rs`:

```rust
Commands::Ui(args) => P_RAG::cli::ui::handle(args, &config, cli.config.as_deref()).await,
```

- [ ] **Step 8: Add temporary TUI module stub**

Create `src/tui/mod.rs`:

```rust
use crate::cli::args::UiArgs;
use crate::infra::error::Result;
use crate::model::config::AppConfig;

pub async fn run(
    _args: UiArgs,
    _config: &AppConfig,
    _config_path: Option<&std::path::Path>,
) -> Result<()> {
    println!("P_RAG TUI skeleton");
    Ok(())
}
```

Modify `src/lib.rs`:

```rust
#[cfg(feature = "tui-support")]
pub mod tui;
```

- [ ] **Step 9: Run tests**

Run:

```powershell
cargo test cli::args::ui_tests --no-default-features
cargo check --no-default-features
cargo check --features tui-support
```

Expected: all pass. `cargo check --no-default-features` should compile without `ratatui` and `crossterm`.

- [ ] **Step 10: Commit**

```powershell
git add Cargo.toml src/cli/args.rs src/cli/mod.rs src/cli/ui.rs src/main.rs src/lib.rs src/tui/mod.rs
git commit -m "feat: add optional tui command"
```

---

### Task 2: Add Shared UI Facade for Context and Source Files

**Files:**
- Create: `src/app/ui_facade.rs`
- Modify: `src/app/mod.rs`
- Test: `src/app/ui_facade.rs`

- [ ] **Step 1: Write tests for context and source save/load**

Create `src/app/ui_facade.rs` with test module first:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::Source;
    use std::path::PathBuf;

    #[test]
    fn test_ui_context_uses_sources_next_to_config() {
        let config_path = PathBuf::from("C:/tmp/p_rag/config.toml");
        let config = crate::model::config::AppConfig::default();

        let ctx = UiContext::from_config(&config, Some(&config_path), None);

        assert_eq!(ctx.sources_path, PathBuf::from("C:/tmp/p_rag/sources.toml"));
        assert_eq!(ctx.crawl_output_dir, PathBuf::from("data/crawled"));
    }

    #[test]
    fn test_ui_context_accepts_explicit_sources_path() {
        let config = crate::model::config::AppConfig::default();
        let ctx = UiContext::from_config(
            &config,
            None,
            Some(PathBuf::from("custom-sources.toml")),
        );

        assert_eq!(ctx.sources_path, PathBuf::from("custom-sources.toml"));
    }

    #[test]
    fn test_save_and_load_sources_roundtrip() {
        let dir = std::env::temp_dir().join("p_rag_ui_facade_sources");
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
}
```

- [ ] **Step 2: Run test and verify it fails**

Run:

```powershell
cargo test app::ui_facade::tests --features crawl-support
```

Expected: fail because `UiContext`, `save_sources_file`, and `load_sources_file` are missing.

- [ ] **Step 3: Implement context and source helpers**

Add to `src/app/ui_facade.rs`:

```rust
use crate::infra::config::default_sources_path;
use crate::infra::error::{AppError, Result};
use crate::model::config::{AppConfig, Source, SourcesConfig};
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
        return Ok(SourcesConfig { sources: Vec::new() });
    }
    let content = std::fs::read_to_string(path)?;
    toml::from_str(&content)
        .map_err(|e| AppError::Config(format!("无法解析 sources.toml: {e}")))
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
```

- [ ] **Step 4: Export module**

Modify `src/app/mod.rs`:

```rust
pub mod ui_facade;
```

- [ ] **Step 5: Run tests**

Run:

```powershell
cargo test app::ui_facade::tests --features crawl-support
cargo check --no-default-features
```

Expected: pass.

- [ ] **Step 6: Commit**

```powershell
git add src/app/mod.rs src/app/ui_facade.rs
git commit -m "feat: add ui facade source helpers"
```

---

### Task 3: Add Structured Document Operations for CLI and TUI

**Files:**
- Modify: `src/app/doc_service.rs`
- Modify: `src/cli/doc.rs`
- Test: `src/app/doc_service.rs`

- [ ] **Step 1: Add pure document summary tests**

In `src/app/doc_service.rs`, add tests for point-to-document grouping without needing Qdrant:

```rust
#[cfg(test)]
mod document_summary_tests {
    use super::*;
    use crate::store::vector::PointDetail;
    use std::collections::HashMap;

    fn point(doc_id: &str, file_name: &str, source_path: &str, chunk_index: &str) -> PointDetail {
        let mut payload = HashMap::new();
        payload.insert("doc_id".to_string(), doc_id.to_string());
        payload.insert("file_name".to_string(), file_name.to_string());
        payload.insert("source_path".to_string(), source_path.to_string());
        payload.insert("chunk_index".to_string(), chunk_index.to_string());
        PointDetail {
            id: format!("point-{doc_id}-{chunk_index}"),
            payload,
            vector: None,
        }
    }

    #[test]
    fn test_document_summaries_group_points_by_doc_id() {
        let points = vec![
            point("doc-1", "a.md", "/tmp/a.md", "0"),
            point("doc-1", "a.md", "/tmp/a.md", "1"),
            point("doc-2", "b.md", "/tmp/b.md", "0"),
        ];

        let docs = document_summaries_from_points(points);

        assert_eq!(docs.len(), 2);
        assert_eq!(docs[0].doc_id, "doc-1");
        assert_eq!(docs[0].chunks, 2);
        assert_eq!(docs[1].doc_id, "doc-2");
        assert_eq!(docs[1].chunks, 1);
    }
}
```

- [ ] **Step 2: Run test and verify it fails**

Run:

```powershell
cargo test app::doc_service::document_summary_tests
```

Expected: fail because `DocumentSummary` and `document_summaries_from_points` are missing.

- [ ] **Step 3: Add document result types and grouping function**

Add to `src/app/doc_service.rs`:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSummary {
    pub chunks: usize,
    pub skipped: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSummary {
    pub doc_id: String,
    pub file_name: String,
    pub source_path: String,
    pub doc_type: String,
    pub chunks: usize,
}

pub fn document_summaries_from_points(
    points: Vec<crate::store::vector::PointDetail>,
) -> Vec<DocumentSummary> {
    use std::collections::BTreeMap;

    let mut grouped: BTreeMap<String, DocumentSummary> = BTreeMap::new();
    for point in points {
        let doc_id = point.payload.get("doc_id").cloned().unwrap_or_default();
        if doc_id.is_empty() {
            continue;
        }
        let entry = grouped.entry(doc_id.clone()).or_insert_with(|| DocumentSummary {
            doc_id,
            file_name: point.payload.get("file_name").cloned().unwrap_or_default(),
            source_path: point.payload.get("source_path").cloned().unwrap_or_default(),
            doc_type: point.payload.get("doc_type").cloned().unwrap_or_default(),
            chunks: 0,
        });
        entry.chunks += 1;
    }

    grouped.into_values().collect()
}
```

- [ ] **Step 4: Add service methods for import summary, list, and delete**

In `impl DocService`, add:

```rust
pub async fn add_with_summary(
    &self,
    collection: &str,
    path: &Path,
    skip_existing: bool,
) -> Result<ImportSummary> {
    let chunks = self.add(collection, path).await?;
    Ok(ImportSummary {
        chunks,
        skipped: if skip_existing { 0 } else { 0 },
        failed: 0,
        errors: Vec::new(),
    })
}

pub async fn list_documents(&self, collection: &str, limit: u64) -> Result<Vec<DocumentSummary>> {
    let ops = VectorOps::new(&self.client);
    let mut all_points = Vec::new();
    let mut cursor = None;

    loop {
        let result = ops.list_points(collection, cursor, limit, false).await?;
        all_points.extend(result.points);
        match result.next_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }

    Ok(document_summaries_from_points(all_points))
}

pub async fn remove_document(&self, collection: &str, doc_id: &str) -> Result<usize> {
    let ops = VectorOps::new(&self.client);
    ops.delete_by_doc_id(collection, doc_id).await
}
```

Note: `skip_existing` is kept in the signature for UI/CLI compatibility. It is not enforced until the import pipeline has stable source identity.

- [ ] **Step 5: Update CLI doc list/remove**

Modify `src/cli/doc.rs`:

```rust
DocCommands::Add {
    collection,
    path,
    skip_existing,
} => {
    let service = DocService::new(
        &config.qdrant,
        &config.embedding,
        &config.vision,
        config.parser.clone(),
    )?;
    let summary = service
        .add_with_summary(&collection, &path, skip_existing)
        .await?;
    info!("成功添加 {} 个 chunks 到 '{}'", summary.chunks, collection);
}
DocCommands::Remove { collection, doc_id } => {
    let service = DocService::new(
        &config.qdrant,
        &config.embedding,
        &config.vision,
        config.parser.clone(),
    )?;
    let deleted = service.remove_document(&collection, &doc_id).await?;
    println!("已删除 {} 个 chunks (doc_id={})", deleted, doc_id);
}
DocCommands::List { collection } => {
    let service = DocService::new(
        &config.qdrant,
        &config.embedding,
        &config.vision,
        config.parser.clone(),
    )?;
    let docs = service.list_documents(&collection, 100).await?;
    if docs.is_empty() {
        println!("没有文档");
    } else {
        println!("{:<38}  {:<24}  {:>6}  {}", "DOC_ID", "FILE", "CHUNKS", "SOURCE");
        for doc in docs {
            println!(
                "{:<38}  {:<24}  {:>6}  {}",
                doc.doc_id, doc.file_name, doc.chunks, doc.source_path
            );
        }
    }
}
```

- [ ] **Step 6: Run tests and check**

Run:

```powershell
cargo test app::doc_service::document_summary_tests
cargo check
```

Expected: pass.

- [ ] **Step 7: Commit**

```powershell
git add src/app/doc_service.rs src/cli/doc.rs
git commit -m "feat: add shared document operations"
```

---

### Task 4: Add UI Facade for Document and Crawl Operations

**Files:**
- Modify: `src/app/ui_facade.rs`
- Test: `src/app/ui_facade.rs`

- [ ] **Step 1: Write pure facade tests for source validation**

Add to `src/app/ui_facade.rs` tests:

```rust
#[test]
fn test_validate_source_rejects_empty_name() {
    let mut source = Source::new("", "https://example.com");
    let err = validate_source_for_save(&source).unwrap_err();
    assert!(err.to_string().contains("name"));
}

#[test]
fn test_validate_source_rejects_empty_url() {
    let mut source = Source::new("Example", "");
    let err = validate_source_for_save(&source).unwrap_err();
    assert!(err.to_string().contains("url"));
}

#[test]
fn test_validate_source_rejects_cookie_without_env() {
    let mut source = Source::new("Example", "https://example.com");
    source.auth = crate::model::config::AuthConfig::Cookie {
        env: String::new(),
    };
    let err = validate_source_for_save(&source).unwrap_err();
    assert!(err.to_string().contains("cookie"));
}

#[test]
fn test_validate_source_accepts_minimal_source() {
    let source = Source::new("Example", "https://example.com");
    validate_source_for_save(&source).unwrap();
}
```

- [ ] **Step 2: Run test and verify it fails**

Run:

```powershell
cargo test app::ui_facade::tests::test_validate_source --features crawl-support
```

Expected: fail because `validate_source_for_save` is missing.

- [ ] **Step 3: Implement source validation and operation DTOs**

Add to `src/app/ui_facade.rs`:

```rust
use crate::app::doc_service::{DocumentSummary, DocService, ImportSummary};
use crate::model::config::{AuthConfig, CrawlConfig, FetcherKind, QdrantConfig, EmbeddingConfig, VisionConfig, ParserConfig};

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
        return Err(AppError::Config(format!("source url 必须是 HTTP(S): {}", source.url)));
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
                return Err(AppError::Config("headers auth 至少需要一个 header".to_string()));
            }
            for (name, value) in headers {
                if name.trim().is_empty() || value.trim().is_empty() {
                    return Err(AppError::Config("headers auth 的 key/value 不能为空".to_string()));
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
```

Add crawl operation behind feature:

```rust
#[cfg(feature = "crawl-support")]
pub async fn run_crawl_for_ui(
    crawl_config: CrawlConfig,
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

    let service = crate::app::crawl_service::CrawlService::new(crawl_config)?;
    let report = service.crawl_all(sources).await;
    Ok(CrawlRunResult {
        success: report.success,
        failed: report.failed,
        errors: report.errors,
    })
}
```

- [ ] **Step 4: Run tests and check**

Run:

```powershell
cargo test app::ui_facade::tests --features crawl-support
cargo check --features tui-support
```

Expected: pass.

- [ ] **Step 5: Commit**

```powershell
git add src/app/ui_facade.rs
git commit -m "feat: add ui facade operations"
```

---

### Task 5: Add TUI State Model and Source Editor Model

**Files:**
- Create: `src/tui/app.rs`
- Create: `src/tui/screens/mod.rs`
- Create: `src/tui/screens/source_editor.rs`
- Modify: `src/tui/mod.rs`
- Test: `src/tui/app.rs`, `src/tui/screens/source_editor.rs`

- [ ] **Step 1: Write UiState tests**

Create `src/tui/app.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_next_tab_wraps() {
        let mut state = UiState::default();
        assert_eq!(state.active_tab, UiTab::Documents);
        state.next_tab();
        assert_eq!(state.active_tab, UiTab::Crawl);
        state.next_tab();
        state.next_tab();
        state.next_tab();
        assert_eq!(state.active_tab, UiTab::Documents);
    }

    #[test]
    fn test_add_job_assigns_incrementing_id() {
        let mut state = UiState::default();
        let first = state.add_job(UiJobKind::Crawl, "Rust Blog", UiJobStatus::Ok, "ok");
        let second = state.add_job(UiJobKind::Import, "docs", UiJobStatus::Failed, "bad");
        assert_eq!(first, 1);
        assert_eq!(second, 2);
        assert_eq!(state.jobs.len(), 2);
    }
}
```

- [ ] **Step 2: Write SourceEditor tests**

Create `src/tui/screens/source_editor.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::{AuthConfig, Source};

    #[test]
    fn test_editor_roundtrip_cookie_source() {
        let mut source = Source::new("Private Wiki", "https://wiki.example.com");
        source.auth = AuthConfig::Cookie {
            env: "PRIVATE_WIKI_COOKIE".to_string(),
        };
        source.selector = Some("main".to_string());

        let editor = SourceEditorState::from_source(&source);
        let converted = editor.to_source().unwrap();

        assert_eq!(converted.name, "Private Wiki");
        assert_eq!(converted.selector.as_deref(), Some("main"));
        assert_eq!(converted.auth, source.auth);
    }

    #[test]
    fn test_editor_rejects_empty_name() {
        let mut editor = SourceEditorState::new();
        editor.url = "https://example.com".to_string();
        let err = editor.to_source().unwrap_err();
        assert!(err.to_string().contains("name"));
    }
}
```

- [ ] **Step 3: Run tests and verify failure**

Run:

```powershell
cargo test tui:: --features tui-support,crawl-support
```

Expected: fail because the state structs are missing.

- [ ] **Step 4: Implement `UiState`**

Add to `src/tui/app.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiTab {
    Documents,
    Crawl,
    Jobs,
    Config,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiJobKind {
    Crawl,
    Import,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiJobStatus {
    Running,
    Ok,
    Failed,
    Skipped,
}

#[derive(Debug, Clone)]
pub struct UiJob {
    pub id: usize,
    pub kind: UiJobKind,
    pub target: String,
    pub status: UiJobStatus,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct UiState {
    pub active_tab: UiTab,
    pub jobs: Vec<UiJob>,
    next_job_id: usize,
    pub status: String,
    pub dirty_sources: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            active_tab: UiTab::Documents,
            jobs: Vec::new(),
            next_job_id: 1,
            status: String::new(),
            dirty_sources: false,
        }
    }
}

impl UiState {
    pub fn next_tab(&mut self) {
        self.active_tab = match self.active_tab {
            UiTab::Documents => UiTab::Crawl,
            UiTab::Crawl => UiTab::Jobs,
            UiTab::Jobs => UiTab::Config,
            UiTab::Config => UiTab::Documents,
        };
    }

    pub fn previous_tab(&mut self) {
        self.active_tab = match self.active_tab {
            UiTab::Documents => UiTab::Config,
            UiTab::Crawl => UiTab::Documents,
            UiTab::Jobs => UiTab::Crawl,
            UiTab::Config => UiTab::Jobs,
        };
    }

    pub fn add_job(
        &mut self,
        kind: UiJobKind,
        target: impl Into<String>,
        status: UiJobStatus,
        message: impl Into<String>,
    ) -> usize {
        let id = self.next_job_id;
        self.next_job_id += 1;
        self.jobs.push(UiJob {
            id,
            kind,
            target: target.into(),
            status,
            message: message.into(),
        });
        id
    }
}
```

- [ ] **Step 5: Implement `SourceEditorState`**

Add to `src/tui/screens/source_editor.rs`:

```rust
use crate::app::ui_facade::validate_source_for_save;
use crate::infra::error::Result;
use crate::model::config::{AuthConfig, ExtractorKind, FetcherKind, Source};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorAuthKind {
    None,
    Cookie,
    Headers,
}

#[derive(Debug, Clone)]
pub struct SourceEditorState {
    pub name: String,
    pub url: String,
    pub fetcher: FetcherKind,
    pub extractor: ExtractorKind,
    pub auth_kind: EditorAuthKind,
    pub cookie_env: String,
    pub headers: Vec<(String, String)>,
    pub selector: String,
    pub xpath: String,
    pub only_main_content: bool,
    pub include_tags: String,
    pub exclude_tags: String,
}

impl SourceEditorState {
    pub fn new() -> Self {
        Self::from_source(&Source::new("", ""))
    }

    pub fn from_source(source: &Source) -> Self {
        let (auth_kind, cookie_env, headers) = match &source.auth {
            AuthConfig::None => (EditorAuthKind::None, String::new(), Vec::new()),
            AuthConfig::Cookie { env } => (EditorAuthKind::Cookie, env.clone(), Vec::new()),
            AuthConfig::Headers { headers } => (
                EditorAuthKind::Headers,
                String::new(),
                headers.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            ),
        };
        Self {
            name: source.name.clone(),
            url: source.url.clone(),
            fetcher: source.fetcher.clone(),
            extractor: source.extractor.clone(),
            auth_kind,
            cookie_env,
            headers,
            selector: source.selector.clone().unwrap_or_default(),
            xpath: source.xpath.clone().unwrap_or_default(),
            only_main_content: source.only_main_content.unwrap_or(true),
            include_tags: source.include_tags.join(","),
            exclude_tags: source.exclude_tags.join(","),
        }
    }

    pub fn to_source(&self) -> Result<Source> {
        let auth = match self.auth_kind {
            EditorAuthKind::None => AuthConfig::None,
            EditorAuthKind::Cookie => AuthConfig::Cookie {
                env: self.cookie_env.trim().to_string(),
            },
            EditorAuthKind::Headers => AuthConfig::Headers {
                headers: self
                    .headers
                    .iter()
                    .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                    .collect::<BTreeMap<_, _>>(),
            },
        };
        let source = Source {
            name: self.name.trim().to_string(),
            url: self.url.trim().to_string(),
            fetcher: self.fetcher.clone(),
            extractor: self.extractor.clone(),
            auth,
            selector: non_empty(self.selector.trim()),
            xpath: non_empty(self.xpath.trim()),
            only_main_content: Some(self.only_main_content),
            include_tags: split_tags(&self.include_tags),
            exclude_tags: split_tags(&self.exclude_tags),
        };
        validate_source_for_save(&source)?;
        Ok(source)
    }
}

fn non_empty(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn split_tags(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(ToString::to_string)
        .collect()
}
```

- [ ] **Step 6: Export modules**

Create `src/tui/screens/mod.rs`:

```rust
pub mod source_editor;
```

Modify `src/tui/mod.rs`:

```rust
pub mod app;
pub mod screens;
```

Keep the existing `run` function in `mod.rs`.

- [ ] **Step 7: Run tests**

Run:

```powershell
cargo test tui:: --features tui-support,crawl-support
cargo check --features tui-support
```

Expected: pass.

- [ ] **Step 8: Commit**

```powershell
git add src/tui/app.rs src/tui/mod.rs src/tui/screens/mod.rs src/tui/screens/source_editor.rs
git commit -m "feat: add tui state models"
```

---

### Task 6: Add Static TUI Rendering Screens

**Files:**
- Create: `src/tui/screens/documents.rs`
- Create: `src/tui/screens/crawl.rs`
- Create: `src/tui/screens/jobs.rs`
- Create: `src/tui/screens/config.rs`
- Modify: `src/tui/screens/mod.rs`
- Modify: `src/tui/mod.rs`

- [ ] **Step 1: Write render smoke tests with ratatui TestBackend**

Add tests in each screen file. Example for `src/tui/screens/jobs.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::{UiJobKind, UiJobStatus, UiState};
    use ratatui::{backend::TestBackend, Terminal};

    #[test]
    fn test_render_jobs_screen_smoke() {
        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut state = UiState::default();
        state.add_job(UiJobKind::Crawl, "Rust Blog", UiJobStatus::Ok, "saved");

        terminal
            .draw(|frame| render_jobs(frame, frame.area(), &state))
            .unwrap();

        let buffer = terminal.backend().buffer();
        let text = format!("{buffer:?}");
        assert!(text.contains("Jobs"));
        assert!(text.contains("Rust Blog"));
    }
}
```

Use the same pattern for Documents, Crawl, and Config. The smoke assertions should check the title text and one representative value.

- [ ] **Step 2: Run tests and verify they fail**

Run:

```powershell
cargo test tui::screens --features tui-support,crawl-support
```

Expected: fail because render functions do not exist.

- [ ] **Step 3: Implement screen exports**

Modify `src/tui/screens/mod.rs`:

```rust
pub mod config;
pub mod crawl;
pub mod documents;
pub mod jobs;
pub mod source_editor;
```

- [ ] **Step 4: Implement documents renderer**

Create `src/tui/screens/documents.rs`:

```rust
use crate::tui::app::UiState;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

pub fn render_documents(frame: &mut Frame<'_>, area: Rect, _state: &UiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(7),
            Constraint::Min(5),
        ])
        .split(area);

    frame.render_widget(
        Paragraph::new("Collection\n> default")
            .block(Block::default().title("Documents").borders(Borders::ALL)),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new("path: ./data/crawled\nskip existing: yes\n[Import Path]")
            .block(Block::default().title("Import").borders(Borders::ALL)),
        chunks[1],
    );
    frame.render_widget(
        Paragraph::new("No documents loaded")
            .block(Block::default().title("Document List").borders(Borders::ALL)),
        chunks[2],
    );
}
```

- [ ] **Step 5: Implement crawl renderer**

Create `src/tui/screens/crawl.rs`:

```rust
use crate::tui::app::UiState;
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

pub fn render_crawl(frame: &mut Frame<'_>, area: Rect, _state: &UiState) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);
    frame.render_widget(
        Paragraph::new("> no sources loaded")
            .block(Block::default().title("Sources").borders(Borders::ALL)),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new("name:\nurl:\nauth:\n[Run Selected] [Edit] [New]")
            .block(Block::default().title("Details").borders(Borders::ALL)),
        chunks[1],
    );
}
```

- [ ] **Step 6: Implement jobs and config renderers**

Create `src/tui/screens/jobs.rs`:

```rust
use crate::tui::app::UiState;
use ratatui::{layout::Rect, widgets::{Block, Borders, Paragraph}, Frame};

pub fn render_jobs(frame: &mut Frame<'_>, area: Rect, state: &UiState) {
    let rows = if state.jobs.is_empty() {
        "No jobs in this session".to_string()
    } else {
        state
            .jobs
            .iter()
            .map(|job| format!("{:?} {} {:?} {}", job.kind, job.target, job.status, job.message))
            .collect::<Vec<_>>()
            .join("\n")
    };
    frame.render_widget(
        Paragraph::new(rows).block(Block::default().title("Jobs").borders(Borders::ALL)),
        area,
    );
}
```

Create `src/tui/screens/config.rs`:

```rust
use crate::tui::app::UiState;
use ratatui::{layout::Rect, widgets::{Block, Borders, Paragraph}, Frame};

pub fn render_config(frame: &mut Frame<'_>, area: Rect, _state: &UiState) {
    frame.render_widget(
        Paragraph::new("config path:\nsources path:\ncrawl output: data/crawled")
            .block(Block::default().title("Config").borders(Borders::ALL)),
        area,
    );
}
```

- [ ] **Step 7: Add top-level renderer**

Modify `src/tui/mod.rs`:

```rust
pub mod app;
pub mod screens;

use app::{UiState, UiTab};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

fn render(frame: &mut Frame<'_>, state: &UiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(2)])
        .split(frame.area());

    frame.render_widget(
        Paragraph::new("[Documents] [Crawl] [Jobs] [Config]")
            .block(Block::default().title("P_RAG UI").borders(Borders::ALL)),
        chunks[0],
    );

    match state.active_tab {
        UiTab::Documents => screens::documents::render_documents(frame, chunks[1], state),
        UiTab::Crawl => screens::crawl::render_crawl(frame, chunks[1], state),
        UiTab::Jobs => screens::jobs::render_jobs(frame, chunks[1], state),
        UiTab::Config => screens::config::render_config(frame, chunks[1], state),
    }

    frame.render_widget(Paragraph::new(state.status.as_str()), chunks[2]);
}
```

- [ ] **Step 8: Run tests**

Run:

```powershell
cargo test tui::screens --features tui-support,crawl-support
cargo check --features tui-support
```

Expected: pass.

- [ ] **Step 9: Commit**

```powershell
git add src/tui/mod.rs src/tui/screens
git commit -m "feat: render tui workbench screens"
```

---

### Task 7: Add Terminal Event Loop and Basic Navigation

**Files:**
- Create: `src/tui/events.rs`
- Modify: `src/tui/mod.rs`
- Test: `src/tui/events.rs`

- [ ] **Step 1: Write event mapping tests**

Create `src/tui/events.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    #[test]
    fn test_map_quit() {
        let event = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::Quit));
    }

    #[test]
    fn test_map_next_tab() {
        let event = KeyEvent::new(KeyCode::Right, KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::NextTab));
    }
}
```

- [ ] **Step 2: Run tests and verify failure**

Run:

```powershell
cargo test tui::events --features tui-support
```

Expected: fail because `UiAction` is missing.

- [ ] **Step 3: Implement event mapping**

Add to `src/tui/events.rs`:

```rust
use crossterm::event::{KeyCode, KeyEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    Quit,
    NextTab,
    PreviousTab,
    RunSelected,
    RunAll,
    ImportPath,
    NewSource,
    Edit,
    Delete,
    Save,
    Cancel,
    None,
}

impl UiAction {
    pub fn from_key(event: KeyEvent) -> Option<Self> {
        match event.code {
            KeyCode::Char('q') => Some(Self::Quit),
            KeyCode::Right => Some(Self::NextTab),
            KeyCode::Left => Some(Self::PreviousTab),
            KeyCode::Char('r') => Some(Self::RunSelected),
            KeyCode::Char('a') => Some(Self::RunAll),
            KeyCode::Char('i') => Some(Self::ImportPath),
            KeyCode::Char('n') => Some(Self::NewSource),
            KeyCode::Char('e') => Some(Self::Edit),
            KeyCode::Char('d') => Some(Self::Delete),
            KeyCode::Char('s') => Some(Self::Save),
            KeyCode::Esc => Some(Self::Cancel),
            _ => None,
        }
    }
}
```

- [ ] **Step 4: Implement event loop**

Modify `src/tui/mod.rs` `run` function:

```rust
use crate::cli::args::UiArgs;
use crate::infra::error::Result;
use crate::model::config::AppConfig;
use crossterm::{
    event::{self, Event},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use std::time::Duration;

pub async fn run(
    _args: UiArgs,
    _config: &AppConfig,
    _config_path: Option<&std::path::Path>,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let mut state = UiState::default();

    let result = loop {
        terminal.draw(|frame| render(frame, &state))?;
        if event::poll(Duration::from_millis(200))? {
            if let Event::Key(key) = event::read()? {
                match events::UiAction::from_key(key) {
                    Some(events::UiAction::Quit) => break Ok(()),
                    Some(events::UiAction::NextTab) => state.next_tab(),
                    Some(events::UiAction::PreviousTab) => state.previous_tab(),
                    Some(action) => state.status = format!("{action:?} pending"),
                    None => {}
                }
            }
        }
    };

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}
```

Also add:

```rust
pub mod events;
```

- [ ] **Step 5: Run tests and feature check**

Run:

```powershell
cargo test tui::events --features tui-support
cargo check --features tui-support
```

Expected: pass.

- [ ] **Step 6: Manual launch smoke test**

Run:

```powershell
cargo run --features tui-support -- ui
```

Expected: TUI opens, left/right switches tabs, `q` exits cleanly.

- [ ] **Step 7: Commit**

```powershell
git add src/tui/mod.rs src/tui/events.rs
git commit -m "feat: add tui event loop"
```

---

### Task 8: Wire Crawl Sources into TUI State and Actions

**Files:**
- Modify: `src/tui/app.rs`
- Modify: `src/tui/mod.rs`
- Modify: `src/tui/screens/crawl.rs`
- Test: `src/tui/app.rs`

- [ ] **Step 1: Add source state tests**

Add to `src/tui/app.rs` tests:

```rust
#[test]
fn test_load_sources_sets_selection_to_first_source() {
    let mut state = UiState::default();
    state.set_sources(vec![
        crate::model::config::Source::new("A", "https://a.example"),
        crate::model::config::Source::new("B", "https://b.example"),
    ]);

    assert_eq!(state.selected_source_index, Some(0));
    assert_eq!(state.selected_source().unwrap().name, "A");
}
```

- [ ] **Step 2: Run test and verify failure**

Run:

```powershell
cargo test tui::app::tests::test_load_sources --features tui-support,crawl-support
```

Expected: fail because source state methods are missing.

- [ ] **Step 3: Extend UiState**

Modify `UiState` in `src/tui/app.rs`:

```rust
pub sources: Vec<crate::model::config::Source>,
pub selected_source_index: Option<usize>,
pub sources_path: Option<std::path::PathBuf>,
```

Initialize these fields in `Default`.

Add methods:

```rust
pub fn set_sources(&mut self, sources: Vec<crate::model::config::Source>) {
    self.sources = sources;
    self.selected_source_index = if self.sources.is_empty() { None } else { Some(0) };
}

pub fn selected_source(&self) -> Option<&crate::model::config::Source> {
    self.selected_source_index.and_then(|idx| self.sources.get(idx))
}

pub fn selected_source_mut(&mut self) -> Option<&mut crate::model::config::Source> {
    self.selected_source_index.and_then(|idx| self.sources.get_mut(idx))
}
```

- [ ] **Step 4: Load sources on startup**

Modify `src/tui/mod.rs` `run` after creating state:

```rust
let ctx = crate::app::ui_facade::UiContext::from_config(
    config,
    config_path,
    args.sources.clone(),
);
state.sources_path = Some(ctx.sources_path.clone());
match crate::app::ui_facade::load_sources_file(&ctx.sources_path) {
    Ok(sources) => state.set_sources(sources.sources),
    Err(e) => state.status = e.to_string(),
}
```

Make sure `args`, `config`, and `config_path` are no longer underscored in the signature.

- [ ] **Step 5: Render actual sources**

Modify `src/tui/screens/crawl.rs`:

```rust
let source_rows = if state.sources.is_empty() {
    "no sources loaded".to_string()
} else {
    state
        .sources
        .iter()
        .enumerate()
        .map(|(idx, source)| {
            let prefix = if Some(idx) == state.selected_source_index { ">" } else { " " };
            format!("{prefix} {:<24} {:<10} {:?}", source.name, auth_label(&source.auth), source.fetcher)
        })
        .collect::<Vec<_>>()
        .join("\n")
};
```

Add helper:

```rust
fn auth_label(auth: &crate::model::config::AuthConfig) -> &'static str {
    match auth {
        crate::model::config::AuthConfig::None => "none",
        crate::model::config::AuthConfig::Cookie { .. } => "cookie",
        crate::model::config::AuthConfig::Headers { .. } => "headers",
    }
}
```

Render details from `state.selected_source()`.

- [ ] **Step 6: Add run selected action**

In the event loop match for `UiAction::RunSelected`:

```rust
Some(events::UiAction::RunSelected) => {
    if let Some(source) = state.selected_source().cloned() {
        let result = crate::app::ui_facade::run_crawl_for_ui(
            config.crawl.clone(),
            &[source.clone()],
        )
        .await;
        match result {
            Ok(report) => {
                state.add_job(
                    UiJobKind::Crawl,
                    source.name,
                    if report.failed == 0 { UiJobStatus::Ok } else { UiJobStatus::Failed },
                    format!("{} success, {} failed", report.success, report.failed),
                );
            }
            Err(e) => {
                state.add_job(UiJobKind::Crawl, source.name, UiJobStatus::Failed, e.to_string());
            }
        }
    } else {
        state.status = "No source selected".to_string();
    }
}
```

Import `UiJobKind` and `UiJobStatus`.

- [ ] **Step 7: Run tests/check**

Run:

```powershell
cargo test tui::app::tests --features tui-support,crawl-support
cargo check --features tui-support,crawl-support
```

Expected: pass.

- [ ] **Step 8: Manual smoke test**

Run:

```powershell
cargo run --features tui-support,crawl-support -- ui
```

Expected: Crawl tab displays existing sources if `sources.toml` exists; `r` on no source shows a status message.

- [ ] **Step 9: Commit**

```powershell
git add src/tui/app.rs src/tui/mod.rs src/tui/screens/crawl.rs
git commit -m "feat: connect crawl sources to tui"
```

---

### Task 9: Add Source Create/Edit/Delete/Save Actions

**Files:**
- Modify: `src/tui/app.rs`
- Modify: `src/tui/mod.rs`
- Modify: `src/tui/screens/source_editor.rs`
- Modify: `src/tui/screens/crawl.rs`
- Test: `src/tui/app.rs`, `src/tui/screens/source_editor.rs`

- [ ] **Step 1: Add source mutation tests**

Add to `src/tui/app.rs` tests:

```rust
#[test]
fn test_add_source_marks_dirty() {
    let mut state = UiState::default();
    state.add_source(crate::model::config::Source::new("A", "https://a.example"));
    assert!(state.dirty_sources);
    assert_eq!(state.sources.len(), 1);
    assert_eq!(state.selected_source_index, Some(0));
}

#[test]
fn test_delete_selected_source_marks_dirty() {
    let mut state = UiState::default();
    state.set_sources(vec![crate::model::config::Source::new("A", "https://a.example")]);
    let removed = state.delete_selected_source();
    assert!(removed.is_some());
    assert!(state.dirty_sources);
    assert!(state.sources.is_empty());
}
```

- [ ] **Step 2: Add editor input tests**

Add to `src/tui/screens/source_editor.rs` tests:

```rust
#[test]
fn test_editor_updates_active_text_field() {
    let mut editor = SourceEditorState::new();
    editor.active_field = EditorField::Name;
    editor.handle_text_input('A');
    editor.handle_text_input('B');
    assert_eq!(editor.name, "AB");
}

#[test]
fn test_editor_backspace_updates_active_text_field() {
    let mut editor = SourceEditorState::new();
    editor.active_field = EditorField::Url;
    editor.url = "https://example.co".to_string();
    editor.handle_backspace();
    editor.handle_text_input('m');
    assert_eq!(editor.url, "https://example.cm");
}

#[test]
fn test_editor_next_field_moves_focus() {
    let mut editor = SourceEditorState::new();
    editor.active_field = EditorField::Name;
    editor.next_field();
    assert_eq!(editor.active_field, EditorField::Url);
}
```

- [ ] **Step 3: Run tests and verify failure**

Run:

```powershell
cargo test tui::app::tests::test_add_source --features tui-support,crawl-support
cargo test tui::screens::source_editor::tests::test_editor --features tui-support,crawl-support
```

Expected: fail because mutation methods and editor input methods are missing.

- [ ] **Step 4: Implement mutation methods**

Add to `src/tui/app.rs`:

```rust
pub fn add_source(&mut self, source: crate::model::config::Source) {
    self.sources.push(source);
    self.selected_source_index = Some(self.sources.len() - 1);
    self.dirty_sources = true;
}

pub fn replace_selected_source(&mut self, source: crate::model::config::Source) {
    if let Some(idx) = self.selected_source_index {
        if let Some(slot) = self.sources.get_mut(idx) {
            *slot = source;
            self.dirty_sources = true;
        }
    }
}

pub fn delete_selected_source(&mut self) -> Option<crate::model::config::Source> {
    let idx = self.selected_source_index?;
    if idx >= self.sources.len() {
        return None;
    }
    let removed = self.sources.remove(idx);
    self.selected_source_index = if self.sources.is_empty() {
        None
    } else {
        Some(idx.min(self.sources.len() - 1))
    };
    self.dirty_sources = true;
    Some(removed)
}
```

- [ ] **Step 5: Add editable source editor fields**

Extend `src/tui/screens/source_editor.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorField {
    Name,
    Url,
    CookieEnv,
    Selector,
    XPath,
    IncludeTags,
    ExcludeTags,
}
```

Add field to `SourceEditorState`:

```rust
pub active_field: EditorField,
```

Initialize it in `from_source`:

```rust
active_field: EditorField::Name,
```

Add methods:

```rust
impl SourceEditorState {
    pub fn next_field(&mut self) {
        self.active_field = match self.active_field {
            EditorField::Name => EditorField::Url,
            EditorField::Url => EditorField::CookieEnv,
            EditorField::CookieEnv => EditorField::Selector,
            EditorField::Selector => EditorField::XPath,
            EditorField::XPath => EditorField::IncludeTags,
            EditorField::IncludeTags => EditorField::ExcludeTags,
            EditorField::ExcludeTags => EditorField::Name,
        };
    }

    pub fn previous_field(&mut self) {
        self.active_field = match self.active_field {
            EditorField::Name => EditorField::ExcludeTags,
            EditorField::Url => EditorField::Name,
            EditorField::CookieEnv => EditorField::Url,
            EditorField::Selector => EditorField::CookieEnv,
            EditorField::XPath => EditorField::Selector,
            EditorField::IncludeTags => EditorField::XPath,
            EditorField::ExcludeTags => EditorField::IncludeTags,
        };
    }

    pub fn handle_text_input(&mut self, ch: char) {
        self.active_text_field_mut().push(ch);
    }

    pub fn handle_backspace(&mut self) {
        self.active_text_field_mut().pop();
    }

    fn active_text_field_mut(&mut self) -> &mut String {
        match self.active_field {
            EditorField::Name => &mut self.name,
            EditorField::Url => &mut self.url,
            EditorField::CookieEnv => &mut self.cookie_env,
            EditorField::Selector => &mut self.selector,
            EditorField::XPath => &mut self.xpath,
            EditorField::IncludeTags => &mut self.include_tags,
            EditorField::ExcludeTags => &mut self.exclude_tags,
        }
    }
}
```

This is intentionally a small text editor: one active field, printable characters append, Backspace removes one character, Tab/Shift+Tab moves field. Header key/value editing can be represented in the `headers` string later if the first implementation keeps headers out of the keyboard path; do not claim full header editing until it is implemented.

- [ ] **Step 6: Add editor mode to UiState**

Add to `UiState`:

```rust
pub source_editor: Option<crate::tui::screens::source_editor::SourceEditorState>,
```

Initialize to `None`.

Add:

```rust
pub fn open_new_source_editor(&mut self) {
    self.source_editor = Some(crate::tui::screens::source_editor::SourceEditorState::new());
}

pub fn open_selected_source_editor(&mut self) {
    self.source_editor = self
        .selected_source()
        .map(crate::tui::screens::source_editor::SourceEditorState::from_source);
}

pub fn close_source_editor(&mut self) {
    self.source_editor = None;
}
```

- [ ] **Step 7: Extend event mapping for editor input**

Modify `src/tui/events.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    Quit,
    NextTab,
    PreviousTab,
    RunSelected,
    RunAll,
    ImportPath,
    NewSource,
    Edit,
    Delete,
    Save,
    Cancel,
    EditorNextField,
    EditorPreviousField,
    EditorBackspace,
    EditorSubmit,
    EditorChar(char),
    None,
}
```

Update `from_key`:

```rust
KeyCode::Tab => Some(Self::EditorNextField),
KeyCode::BackTab => Some(Self::EditorPreviousField),
KeyCode::Backspace => Some(Self::EditorBackspace),
KeyCode::Enter => Some(Self::EditorSubmit),
KeyCode::Char(ch) => Some(Self::EditorChar(ch)),
```

Keep command keys like `q`, `r`, `a`, `i`, `n`, `e`, `d`, `s` mapped before the generic `KeyCode::Char(ch)` branch when no editor is open. In the event loop, if `state.source_editor.is_some()`, editor actions take priority over global shortcuts except `Esc`.

- [ ] **Step 8: Wire actions**

In `src/tui/mod.rs` event loop:

```rust
Some(events::UiAction::NewSource) => state.open_new_source_editor(),
Some(events::UiAction::Edit) => state.open_selected_source_editor(),
Some(events::UiAction::Delete) => {
    if let Some(source) = state.delete_selected_source() {
        state.status = format!("Deleted source {}", source.name);
    }
}
Some(events::UiAction::Save) => {
    if let Some(path) = state.sources_path.clone() {
        match crate::app::ui_facade::save_sources_file(&path, &state.sources) {
            Ok(()) => {
                state.dirty_sources = false;
                state.status = format!("Saved {}", path.display());
            }
            Err(e) => state.status = e.to_string(),
        }
    } else {
        state.status = "No sources path configured".to_string();
    }
}
Some(events::UiAction::Cancel) => state.close_source_editor(),
```

At the top of the key handling block, add an editor branch:

```rust
if state.source_editor.is_some() {
    match events::UiAction::from_key(key) {
        Some(events::UiAction::Cancel) => {
            state.close_source_editor();
        }
        Some(events::UiAction::EditorNextField) => {
            state.source_editor.as_mut().unwrap().next_field();
        }
        Some(events::UiAction::EditorPreviousField) => {
            state.source_editor.as_mut().unwrap().previous_field();
        }
        Some(events::UiAction::EditorBackspace) => {
            state.source_editor.as_mut().unwrap().handle_backspace();
        }
        Some(events::UiAction::EditorChar(ch)) => {
            state.source_editor.as_mut().unwrap().handle_text_input(ch);
        }
        Some(events::UiAction::EditorSubmit) => {
            let source = state.source_editor.as_ref().unwrap().to_source();
            match source {
                Ok(source) => {
                    if state.selected_source_index.is_some() {
                        state.replace_selected_source(source);
                    } else {
                        state.add_source(source);
                    }
                    state.close_source_editor();
                    state.status = "Source updated; press s to save sources.toml".to_string();
                }
                Err(e) => state.status = e.to_string(),
            }
        }
        _ => {}
    }
    continue;
}
```

When opening a new source editor, set `selected_source_index = None` before `open_new_source_editor()` so Enter inserts instead of replacing:

```rust
Some(events::UiAction::NewSource) => {
    state.selected_source_index = None;
    state.open_new_source_editor();
}
```

- [ ] **Step 9: Render editable source editor**

In `src/tui/screens/crawl.rs`, if `state.source_editor.is_some()`, render a right-side paragraph titled `Source Editor` with fields. The first version can be read-only rendering of editor state:

```rust
if let Some(editor) = &state.source_editor {
    let content = format!(
        "{name_prefix}name: {}\n{url_prefix}url: {}\n{cookie_prefix}cookie env: {}\n{selector_prefix}selector: {}\n{xpath_prefix}xpath: {}\n{include_prefix}include_tags: {}\n{exclude_prefix}exclude_tags: {}\nauth: {:?}\nEnter=apply  Tab=next field  Esc=cancel",
        editor.name,
        editor.url,
        editor.cookie_env,
        editor.selector,
        editor.xpath,
        editor.include_tags,
        editor.exclude_tags,
        editor.auth_kind,
        name_prefix = if editor.active_field == EditorField::Name { "> " } else { "  " },
        url_prefix = if editor.active_field == EditorField::Url { "> " } else { "  " },
        cookie_prefix = if editor.active_field == EditorField::CookieEnv { "> " } else { "  " },
        selector_prefix = if editor.active_field == EditorField::Selector { "> " } else { "  " },
        xpath_prefix = if editor.active_field == EditorField::XPath { "> " } else { "  " },
        include_prefix = if editor.active_field == EditorField::IncludeTags { "> " } else { "  " },
        exclude_prefix = if editor.active_field == EditorField::ExcludeTags { "> " } else { "  " },
    );
    frame.render_widget(
        Paragraph::new(content).block(Block::default().title("Source Editor").borders(Borders::ALL)),
        chunks[1],
    );
    return;
}
```

- [ ] **Step 10: Run tests/check**

Run:

```powershell
cargo test tui::app::tests --features tui-support,crawl-support
cargo check --features tui-support,crawl-support
```

Expected: pass.

- [ ] **Step 11: Manual source editing smoke test**

Run:

```powershell
cargo run --features tui-support,crawl-support -- ui --sources .tmp-ui-sources.toml
```

Expected:

- `n` opens source editor.
- Typing edits `name`.
- `Tab` moves to `url`.
- `Enter` applies the source when fields are valid.
- `s` saves `.tmp-ui-sources.toml`.
- The saved TOML can be loaded by `P_RAG.exe crawl --sources .tmp-ui-sources.toml`.

- [ ] **Step 12: Commit**

```powershell
git add src/tui/app.rs src/tui/mod.rs src/tui/screens/crawl.rs src/tui/screens/source_editor.rs
git commit -m "feat: manage crawl sources in tui"
```

---

### Task 10: Wire Documents Page to Collections and Import Actions

**Files:**
- Modify: `src/tui/app.rs`
- Modify: `src/tui/mod.rs`
- Modify: `src/tui/screens/documents.rs`
- Modify: `src/app/ui_facade.rs`
- Test: `src/tui/app.rs`

- [ ] **Step 1: Add document state tests**

Add to `src/tui/app.rs`:

```rust
#[test]
fn test_set_collections_selects_first() {
    let mut state = UiState::default();
    state.set_collections(vec!["default".to_string(), "private".to_string()]);
    assert_eq!(state.selected_collection(), Some("default"));
}
```

- [ ] **Step 2: Run test and verify failure**

Run:

```powershell
cargo test tui::app::tests::test_set_collections --features tui-support
```

Expected: fail because document state is missing.

- [ ] **Step 3: Add collection/document state**

Add to `UiState`:

```rust
pub collections: Vec<String>,
pub selected_collection_index: Option<usize>,
pub import_path: String,
pub skip_existing: bool,
```

Initialize:

```rust
collections: Vec::new(),
selected_collection_index: None,
import_path: String::from("./data/crawled"),
skip_existing: true,
```

Methods:

```rust
pub fn set_collections(&mut self, collections: Vec<String>) {
    self.collections = collections;
    self.selected_collection_index = if self.collections.is_empty() { None } else { Some(0) };
}

pub fn selected_collection(&self) -> Option<&str> {
    self.selected_collection_index
        .and_then(|idx| self.collections.get(idx))
        .map(String::as_str)
}
```

- [ ] **Step 4: Add collection facade**

In `src/app/ui_facade.rs`:

```rust
pub async fn list_collections_for_ui(config: &AppConfig) -> Result<Vec<String>> {
    let service = crate::app::collection_service::CollectionService::new(&config.qdrant)?;
    service.list().await
}
```

- [ ] **Step 5: Load collections on startup**

In `src/tui/mod.rs` after state setup:

```rust
match crate::app::ui_facade::list_collections_for_ui(config).await {
    Ok(collections) => state.set_collections(collections),
    Err(e) => state.status = e.to_string(),
}
```

- [ ] **Step 6: Render documents page from state**

Modify `src/tui/screens/documents.rs`:

```rust
let collections = if state.collections.is_empty() {
    "no collections".to_string()
} else {
    state
        .collections
        .iter()
        .enumerate()
        .map(|(idx, name)| {
            let prefix = if Some(idx) == state.selected_collection_index { ">" } else { " " };
            format!("{prefix} {name}")
        })
        .collect::<Vec<_>>()
        .join("\n")
};
```

Render `state.import_path` and `state.skip_existing`.

- [ ] **Step 7: Wire import action**

In event loop for `UiAction::ImportPath`:

```rust
Some(events::UiAction::ImportPath) => {
    if let Some(collection) = state.selected_collection().map(ToString::to_string) {
        let path = std::path::PathBuf::from(&state.import_path);
        match crate::app::ui_facade::import_documents_for_ui(
            config,
            &collection,
            &path,
            state.skip_existing,
        )
        .await
        {
            Ok(summary) => {
                state.add_job(
                    UiJobKind::Import,
                    collection,
                    UiJobStatus::Ok,
                    format!("{} chunks imported", summary.chunks),
                );
            }
            Err(e) => {
                state.add_job(UiJobKind::Import, collection, UiJobStatus::Failed, e.to_string());
            }
        }
    } else {
        state.status = "No collection selected".to_string();
    }
}
```

- [ ] **Step 8: Run tests/check**

Run:

```powershell
cargo test tui::app::tests --features tui-support
cargo check --features tui-support,crawl-support
```

Expected: pass.

- [ ] **Step 9: Manual smoke test**

Run:

```powershell
cargo run --features tui-support,crawl-support -- ui
```

Expected: Documents tab shows collection load error if Qdrant is unavailable, without crashing the TUI.

- [ ] **Step 10: Commit**

```powershell
git add src/tui/app.rs src/tui/mod.rs src/tui/screens/documents.rs src/app/ui_facade.rs
git commit -m "feat: connect documents to tui"
```

---

### Task 11: Polish Exit Safety, Status Messages, and Feature Behavior

**Files:**
- Modify: `src/tui/mod.rs`
- Modify: `src/tui/app.rs`
- Modify: `src/cli/ui.rs`
- Test: `src/tui/app.rs`

- [ ] **Step 1: Add dirty exit test**

Add to `src/tui/app.rs`:

```rust
#[test]
fn test_quit_requires_confirmation_when_dirty() {
    let mut state = UiState::default();
    state.dirty_sources = true;
    assert!(state.needs_quit_confirmation());
}
```

- [ ] **Step 2: Run test and verify failure**

Run:

```powershell
cargo test tui::app::tests::test_quit_requires_confirmation --features tui-support
```

Expected: fail because `needs_quit_confirmation` is missing.

- [ ] **Step 3: Implement quit safety**

Add to `UiState`:

```rust
pub confirm_quit: bool,
```

Initialize `false`.

Add:

```rust
pub fn needs_quit_confirmation(&self) -> bool {
    self.dirty_sources && !self.confirm_quit
}
```

In event loop:

```rust
Some(events::UiAction::Quit) => {
    if state.needs_quit_confirmation() {
        state.confirm_quit = true;
        state.status = "Unsaved sources. Press q again to quit without saving.".to_string();
    } else {
        break Ok(());
    }
}
Some(events::UiAction::Cancel) => {
    state.confirm_quit = false;
    state.close_source_editor();
}
```

- [ ] **Step 4: Improve no-feature behavior**

Confirm `src/cli/ui.rs` still compiles with:

```powershell
cargo run --no-default-features -- ui
```

Expected: exits with a clear `ui 功能未启用，请使用 tui-support feature 编译` error, not a compile error.

- [ ] **Step 5: Run checks**

Run:

```powershell
cargo test tui::app::tests --features tui-support
cargo check --no-default-features
cargo check --features tui-support,crawl-support
```

Expected: pass.

- [ ] **Step 6: Commit**

```powershell
git add src/tui/app.rs src/tui/mod.rs src/cli/ui.rs
git commit -m "feat: harden tui session behavior"
```

---

### Task 12: Final Verification and Documentation Update

**Files:**
- Modify if needed: `cli-reference.md`
- Modify if needed: `report/` or leave unchanged if project reports are not part of this implementation

- [ ] **Step 1: Run full verification**

Run:

```powershell
cargo check --no-default-features
cargo check
cargo check --features tui-support,crawl-support
cargo test
cargo test --features tui-support,crawl-support
```

Expected:

- `cargo check --no-default-features`: pass.
- `cargo check`: pass.
- `cargo check --features tui-support,crawl-support`: pass.
- `cargo test`: pass.
- `cargo test --features tui-support,crawl-support`: pass.

- [ ] **Step 2: Run manual TUI smoke test**

Run:

```powershell
cargo run --features tui-support,crawl-support -- ui
```

Expected:

- TUI starts.
- `←` / `→` switches tabs.
- Crawl tab renders sources or a readable missing-sources state.
- Documents tab renders collections or a readable Qdrant error.
- `q` exits and restores the terminal.

- [ ] **Step 3: Update CLI reference if maintained**

If `cli-reference.md` is maintained in this repo, add:

```markdown
### `ui`

Starts the optional terminal workbench for document import and crawl source management.

```bash
P_RAG.exe ui [--sources ./sources.toml]
```

This command requires the `tui-support` feature. Without it, the command returns a clear configuration error.
```

- [ ] **Step 4: Check git diff**

Run:

```powershell
git status --short
git diff --stat
```

Expected: only files related to TUI, UI facade, document operations, and optional docs are modified.

- [ ] **Step 5: Commit documentation if changed**

```powershell
git add cli-reference.md
git commit -m "docs: document tui command"
```

Skip this commit if no documentation was changed.

---

## Self-Review

Spec coverage:

- `P_RAG.exe ui`: Task 1 and Task 7.
- Optional `tui-support`, not default: Task 1 and Task 11.
- Shared app layer instead of CLI shelling: Task 2, Task 3, Task 4.
- Documents import/list/delete: Task 3 and Task 10.
- Crawl source read/run/save: Task 2, Task 4, Task 8, Task 9.
- Structured source editing: Task 5 and Task 9.
- Jobs/session result tracking: Task 5 and Task 6.
- Config display: Task 6.
- Low overhead constraints: Task 1, Task 7, Task 11.
- Testing and manual verification: each task plus Task 12.

Known implementation boundaries:

- First version implements simple field editing for source text fields. Header auth key/value editing can be expanded after the basic source editor is stable; until then, existing header sources remain viewable and saveable through the underlying model, but the keyboard path should not claim full header table editing.
- `skip_existing` is surfaced but not enforced because current import logic does not have stable dedupe semantics.
- `doc list/remove` become real document-level operations by grouping/deleting Qdrant points by `doc_id`.
