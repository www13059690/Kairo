# LLM Interaction Recorder Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Record all LLM interactions (RAG, crawl, debug) to rolling JSONL files under `~/.kairo/log/llm_record/` with 100MB cap and semantic continuity.

**Architecture:** A public `provider::llm::chat()` function wraps all LLM calls, taking an `&mut LlmRecorder` that writes JSONL records. The recorder uses sequence-numbered files (001-100, 1MB each) with rotation. Each caller (RagService, CrawlService, debug CLI) owns a recorder instance.

**Tech Stack:** `chrono` (new), `serde_json` (existing), `std::fs` (rolling files)

---

### Task 1: Add chrono dependency and LogConfig

**Files:**
- Modify: `Cargo.toml:6` — add chrono
- Modify: `src/model/config.rs` — add `LogConfig`, add `log` field to `AppConfig`

- [ ] **Step 1: Add chrono to Cargo.toml**

In `Cargo.toml`, add after line 6 (`serde_json = "1"`):

```toml
chrono = "0.4"
```

- [ ] **Step 2: Add LogConfig to model/config.rs**

Add `use chrono;` is not needed — we'll use it in recorder.rs. Add `LogConfig` struct and defaults after the existing config structs (after `CrawlConfig`):

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogConfig {
    #[serde(default = "default_log_dir")]
    pub dir: String,
    #[serde(default = "default_llm_max_file_size")]
    pub llm_max_file_size: u64,
    #[serde(default = "default_llm_max_files")]
    pub llm_max_files: usize,
}

fn default_log_dir() -> String {
    "~/.kairo/log".to_string()
}

fn default_llm_max_file_size() -> u64 {
    1_048_576 // 1MB
}

fn default_llm_max_files() -> usize {
    100
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            dir: default_log_dir(),
            llm_max_file_size: default_llm_max_file_size(),
            llm_max_files: default_llm_max_files(),
        }
    }
}
```

- [ ] **Step 3: Add log field to AppConfig**

In the `AppConfig` struct, add after the `weak_llm` field:

```rust
    #[serde(default)]
    pub log: LogConfig,
```

- [ ] **Step 4: Verify build compiles**

Run: `cargo build 2>&1 | head -20`
Expected: compiles without errors (LogConfig has serde defaults so existing configs still parse)

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml src/model/config.rs
git commit -m "feat(log): add chrono dep and LogConfig struct"
```

---

### Task 2: Create LlmRecord and LlmRecorder

**Files:**
- Create: `src/provider/llm/recorder.rs`
- Modify: `src/provider/llm/mod.rs` — add `pub mod recorder;`

- [ ] **Step 1: Create recorder.rs with LlmRecord**

Create `src/provider/llm/recorder.rs`:

```rust
use crate::infra::error::{AppError, Result};
use crate::model::chat::ChatMessage;
use serde::Serialize;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::PathBuf;

#[derive(Debug, Serialize)]
pub struct LlmRecord {
    pub timestamp: String,
    pub source: String,
    pub provider: String,
    pub latency_ms: u64,
    pub messages: Vec<ChatMessage>,
    pub response: String,
}
```

- [ ] **Step 2: Add LlmRecorder struct**

Append to `recorder.rs`:

```rust
pub struct LlmRecorder {
    log_dir: PathBuf,
    max_file_size: u64,
    max_files: usize,
    current_writer: Option<BufWriter<File>>,
    current_size: u64,
    current_index: usize,
}
```

- [ ] **Step 3: Implement LlmRecorder::new**

Append to `recorder.rs`:

```rust
impl LlmRecorder {
    pub fn new(log_dir: PathBuf, max_file_size: u64, max_files: usize) -> Result<Self> {
        fs::create_dir_all(&log_dir)
            .map_err(|e| AppError::Config(format!("创建日志目录失败: {e}")))?;

        let (index, size) = Self::find_latest_file(&log_dir, max_file_size)?;

        let mut recorder = Self {
            log_dir,
            max_file_size,
            max_files,
            current_writer: None,
            current_size: size,
            current_index: index,
        };

        if recorder.current_writer.is_none() {
            recorder.open_new_file()?;
        }

        Ok(recorder)
    }

    fn file_path(log_dir: &PathBuf, index: usize) -> PathBuf {
        log_dir.join(format!("llm_record_{:03}.jsonl", index))
    }

    fn find_latest_file(log_dir: &PathBuf, max_file_size: u64) -> Result<(usize, u64)> {
        let mut max_index = 0;
        let mut max_size = 0u64;

        if log_dir.exists() {
            for entry in fs::read_dir(log_dir)
                .map_err(|e| AppError::Config(format!("读取日志目录失败: {e}")))?
            {
                let entry = entry.map_err(|e| AppError::Config(format!("读取目录项失败: {e}")))?;
                let name = entry.file_name().to_string_lossy().to_string();

                if let Some(idx) = parse_file_index(&name) {
                    let meta = entry.metadata().map_err(|e| {
                        AppError::Config(format!("读取文件元数据失败: {e}"))
                    })?;
                    let size = meta.len();

                    if idx > max_index {
                        max_index = idx;
                        max_size = size;
                    }
                }
            }
        }

        if max_index == 0 {
            Ok((1, 0))
        } else if max_size >= max_file_size {
            // Current file is full, next index
            Ok((max_index + 1, 0))
        } else {
            // Resume writing to the latest file
            Ok((max_index, max_size))
        }
    }
```

- [ ] **Step 4: Add file open and rotation methods**

Append to `recorder.rs`:

```rust
    fn open_new_file(&mut self) -> Result<()> {
        // Wrap around if exceeding max_files
        if self.current_index > self.max_files {
            self.current_index = 1;
        }

        let path = Self::file_path(&self.log_dir, self.current_index);

        // Delete if already exists (we're recycling this slot)
        if path.exists() {
            fs::remove_file(&path)
                .map_err(|e| AppError::Config(format!("删除旧日志文件失败: {e}")))?;
        }

        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| AppError::Config(format!("打开日志文件失败: {e}")))?;

        self.current_writer = Some(BufWriter::new(file));
        self.current_size = 0;
        Ok(())
    }

    fn rotate(&mut self) -> Result<()> {
        // Flush and close current file
        if let Some(writer) = &mut self.current_writer {
            writer.flush().map_err(|e| AppError::Config(format!("刷新日志文件失败: {e}")))?;
        }
        self.current_writer = None;

        self.current_index += 1;
        if self.current_index > self.max_files {
            // Delete the file we're about to overwrite
            let oldest = Self::file_path(&self.log_dir, 1);
            if oldest.exists() {
                fs::remove_file(&oldest)
                    .map_err(|e| AppError::Config(format!("删除旧日志文件失败: {e}")))?;
            }
        }

        self.open_new_file()
    }
}
```

- [ ] **Step 5: Add write method**

Append to `recorder.rs`:

```rust
impl LlmRecorder {
    pub fn write(&mut self, record: &LlmRecord) -> Result<()> {
        let line = serde_json::to_string(record)
            .map_err(|e| AppError::Config(format!("序列化日志记录失败: {e}")))?;
        let bytes = line.as_bytes();
        let record_size = bytes.len() as u64 + 1; // +1 for newline

        // If this record would overflow AND current file is not empty, rotate
        if self.current_size + record_size > self.max_file_size && self.current_size > 0 {
            self.rotate()?;
        }

        if let Some(writer) = &mut self.current_writer {
            writer.write_all(bytes)
                .map_err(|e| AppError::Config(format!("写入日志失败: {e}")))?;
            writer.write_all(b"\n")
                .map_err(|e| AppError::Config(format!("写入日志换行失败: {e}")))?;
            writer.flush()
                .map_err(|e| AppError::Config(format!("刷新日志失败: {e}")))?;
            self.current_size += record_size;
        }

        Ok(())
    }
}
```

- [ ] **Step 6: Add helper function**

Append to `recorder.rs`:

```rust
fn parse_file_index(name: &str) -> Option<usize> {
    // Match "llm_record_NNN.jsonl"
    let name = name.strip_prefix("llm_record_")?;
    let name = name.strip_suffix(".jsonl")?;
    name.parse::<usize>().ok()
}
```

- [ ] **Step 7: Register module in provider/llm/mod.rs**

Add at the top of `src/provider/llm/mod.rs`:

```rust
pub mod recorder;
```

- [ ] **Step 8: Verify build compiles**

Run: `cargo build 2>&1 | head -20`
Expected: compiles without errors

- [ ] **Step 9: Commit**

```bash
git add src/provider/llm/recorder.rs src/provider/llm/mod.rs
git commit -m "feat(log): add LlmRecord and LlmRecorder with rolling files"
```

---

### Task 3: Add tests for LlmRecorder

**Files:**
- Modify: `src/provider/llm/recorder.rs` — add `#[cfg(test)] mod tests`

- [ ] **Step 1: Add test module to recorder.rs**

Append to `src/provider/llm/recorder.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::chat::{ChatMessage, Role};

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kairo_recorder_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_record(source: &str) -> LlmRecord {
        LlmRecord {
            timestamp: "2026-05-11T00:00:00Z".to_string(),
            source: source.to_string(),
            provider: "openai".to_string(),
            latency_ms: 100,
            messages: vec![ChatMessage {
                role: Role::User,
                content: "hello".to_string(),
            }],
            response: "hi".to_string(),
        }
    }

    #[test]
    fn test_recorder_creates_directory() {
        let dir = temp_dir();
        let subdir = dir.join("subdir");
        let _recorder = LlmRecorder::new(subdir.clone(), 1024, 10).unwrap();
        assert!(subdir.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_recorder_writes_record() {
        let dir = temp_dir();
        let mut recorder = LlmRecorder::new(dir.clone(), 1024, 10).unwrap();
        let record = sample_record("test");
        recorder.write(&record).unwrap();

        let content = fs::read_to_string(dir.join("llm_record_001.jsonl")).unwrap();
        assert!(content.contains("\"source\":\"test\""));
        assert!(content.contains("\"response\":\"hi\""));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_recorder_rotates_on_full() {
        let dir = temp_dir();
        // Very small max size to force rotation
        let mut recorder = LlmRecorder::new(dir.clone(), 50, 10).unwrap();

        recorder.write(&sample_record("a")).unwrap();
        recorder.write(&sample_record("b")).unwrap();

        // Second write should have triggered rotation to file 002
        assert!(dir.join("llm_record_002.jsonl").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_recorder_wraps_around() {
        let dir = temp_dir();
        let mut recorder = LlmRecorder::new(dir.clone(), 50, 3).unwrap();

        for i in 0..5 {
            recorder.write(&sample_record(&format!("s{i}"))).unwrap();
        }

        // With max_files=3, after file 3 it should wrap to file 1
        assert!(dir.join("llm_record_001.jsonl").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_recorder_resumes_on_restart() {
        let dir = temp_dir();
        {
            let mut recorder = LlmRecorder::new(dir.clone(), 1024, 10).unwrap();
            recorder.write(&sample_record("first")).unwrap();
        }
        // Simulate restart
        {
            let mut recorder = LlmRecorder::new(dir.clone(), 1024, 10).unwrap();
            recorder.write(&sample_record("second")).unwrap();
        }

        let content = fs::read_to_string(dir.join("llm_record_001.jsonl")).unwrap();
        assert!(content.contains("first"));
        assert!(content.contains("second"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_parse_file_index() {
        assert_eq!(parse_file_index("llm_record_001.jsonl"), Some(1));
        assert_eq!(parse_file_index("llm_record_100.jsonl"), Some(100));
        assert_eq!(parse_file_index("llm_record_abc.jsonl"), None);
        assert_eq!(parse_file_index("other.jsonl"), None);
        assert_eq!(parse_file_index("llm_record_.jsonl"), None);
    }
}
```

- [ ] **Step 2: Run recorder tests**

Run: `cargo test --lib provider::llm::recorder 2>&1`
Expected: 6 tests pass

- [ ] **Step 3: Commit**

```bash
git add src/provider/llm/recorder.rs
git commit -m "test(log): add LlmRecorder tests"
```

---

### Task 4: Add public chat() function to provider/llm/mod.rs

**Files:**
- Modify: `src/provider/llm/mod.rs` — add `pub async fn chat()`

- [ ] **Step 1: Add chat function**

Add to `src/provider/llm/mod.rs`, after the `create_provider` function:

```rust
/// Public chat function that logs all LLM interactions.
pub async fn chat(
    provider: &dyn LlmProvider,
    messages: &[ChatMessage],
    source: &str,
    recorder: &mut recorder::LlmRecorder,
) -> Result<String> {
    let start = std::time::Instant::now();
    let response = provider.chat(messages).await;
    let elapsed = start.elapsed();

    let record = recorder::LlmRecord {
        timestamp: chrono::Utc::now().to_rfc3339(),
        source: source.to_string(),
        provider: provider.name().to_string(),
        latency_ms: elapsed.as_millis() as u64,
        messages: messages.to_vec(),
        response: match &response {
            Ok(r) => r.clone(),
            Err(e) => format!("[ERROR] {e}"),
        },
    };

    if let Err(e) = recorder.write(&record) {
        eprintln!("LLM 日志写入失败: {e}");
    }

    response
}
```

- [ ] **Step 2: Verify build compiles**

Run: `cargo build 2>&1 | head -20`
Expected: compiles without errors

- [ ] **Step 3: Commit**

```bash
git add src/provider/llm/mod.rs
git commit -m "feat(log): add public chat() function with logging"
```

---

### Task 5: Integrate recorder into RagService

**Files:**
- Modify: `src/app/rag_service.rs` — add recorder field, change `ask` to use `provider::llm::chat()`
- Modify: `src/cli/ask.rs` — pass recorder to RagService::new, make service mutable

- [ ] **Step 1: Add recorder import and field to RagService**

In `src/app/rag_service.rs`, add import:

```rust
use crate::provider::llm::recorder::LlmRecorder;
```

Change the `RagService` struct to add recorder field:

```rust
pub struct RagService {
    client: StoreClient,
    embedding_provider: Box<dyn EmbeddingProvider>,
    llm_provider: Box<dyn LlmProvider>,
    rag_config: RagConfig,
    recorder: LlmRecorder,
}
```

- [ ] **Step 2: Update RagService::new signature**

Change the constructor:

```rust
    pub fn new(
        qdrant_config: &QdrantConfig,
        embedding_config: &EmbeddingConfig,
        llm_config: &LlmConfig,
        rag_config: RagConfig,
        recorder: LlmRecorder,
    ) -> Result<Self> {
        let client = StoreClient::new(qdrant_config)?;
        let embedding_provider =
            crate::provider::embedding::create_provider(embedding_config)?;
        let llm_provider = crate::provider::llm::create_provider(llm_config)?;

        Ok(Self {
            client,
            embedding_provider,
            llm_provider,
            rag_config,
            recorder,
        })
    }
```

- [ ] **Step 3: Update RagService::ask to use public chat()**

Change the `ask` method signature from `&self` to `&mut self`, and replace `self.llm_provider.chat(&messages).await?` with:

```rust
    pub async fn ask(
        &mut self,
        collection: &str,
        question: &str,
        conversation: &mut Conversation,
    ) -> Result<(String, Vec<SearchResult>)> {
        // ... existing embedding and search code unchanged ...

        let answer = crate::provider::llm::chat(
            &*self.llm_provider,
            &messages,
            "rag",
            &mut self.recorder,
        )
        .await?;

        // ... rest unchanged ...
```

- [ ] **Step 4: Update cli/ask.rs to pass recorder and use mut**

In `src/cli/ask.rs`, add import:

```rust
use crate::provider::llm::recorder::LlmRecorder;
```

Update `handle` function — create recorder and pass to RagService, make service mutable:

```rust
pub async fn handle(args: AskArgs, config: &AppConfig) -> Result<()> {
    let mut rag_config = config.rag.clone();
    if let Some(prompt) = args.system_prompt {
        rag_config.system_prompt = prompt;
    }
    rag_config.top_k = args.top_k;

    let log_dir = crate::infra::config::config_dir().join("log/llm_record");
    let recorder = LlmRecorder::new(
        log_dir,
        config.log.llm_max_file_size,
        config.log.llm_max_files,
    )?;

    let mut service = RagService::new(
        &config.qdrant,
        &config.embedding,
        &config.llm,
        rag_config,
        recorder,
    )?;

    // ... rest unchanged, but service.ask() now works with &mut self ...
```

Note: Uses `crate::infra::config::config_dir()` which returns `~/.kairo/` (resolved via `USERPROFILE`/`HOME` env vars). No additional crate needed.

- [ ] **Step 5: Verify build compiles**

Run: `cargo build 2>&1 | head -30`
Expected: compiles without errors

- [ ] **Step 6: Run all tests**

Run: `cargo test 2>&1 | tail -20`
Expected: all tests pass

- [ ] **Step 7: Commit**

```bash
git add src/app/rag_service.rs src/cli/ask.rs
git commit -m "feat(log): integrate LLM recorder into RagService"
```

---

### Task 6: Integrate recorder into CrawlService and LlmContentFilter

**Files:**
- Modify: `src/app/crawl/filter.rs` — update `LlmContentFilter::filter` to use `provider::llm::chat()`
- Modify: `src/app/crawl_service.rs` — create recorder, pass to filter
- Modify: `src/app/ui_facade.rs` — update `run_crawl_for_ui` if needed

- [ ] **Step 1: Update LlmContentFilter to use provider::llm::chat()**

In `src/app/crawl/filter.rs`, add import:

```rust
use crate::provider::llm::recorder::LlmRecorder;
```

Update the `ContentFilter` trait to accept a recorder:

```rust
#[async_trait]
pub trait ContentFilter: Send + Sync {
    async fn filter(
        &self,
        links: &[LinkMeta],
        interests: &[String],
        recorder: &mut LlmRecorder,
    ) -> Result<Vec<LinkMeta>>;
}
```

Update `LlmContentFilter::filter` implementation:

```rust
#[async_trait]
impl ContentFilter for LlmContentFilter {
    async fn filter(
        &self,
        links: &[LinkMeta],
        interests: &[String],
        recorder: &mut LlmRecorder,
    ) -> Result<Vec<LinkMeta>> {
        let input = FilterInput { links, interests };
        let messages = self.prompt.build_messages(&input)?;
        let response = crate::provider::llm::chat(
            &*self.llm,
            &messages,
            "crawl",
            recorder,
        )
        .await?;

        match self.prompt.parse_response(&response) {
            Ok(output) if !output.selected_indices.is_empty() => {
                Ok(output
                    .selected_indices
                    .into_iter()
                    .filter_map(|i| links.get(i).cloned())
                    .collect())
            }
            _ => Ok(keyword_filter(links, interests)),
        }
    }
}
```

- [ ] **Step 2: Update filter_with_fallback**

```rust
pub async fn filter_with_fallback(
    filter: &dyn ContentFilter,
    links: &[LinkMeta],
    interests: &[String],
    recorder: &mut LlmRecorder,
) -> Vec<LinkMeta> {
    match filter.filter(links, interests, recorder).await {
        Ok(filtered) if !filtered.is_empty() => filtered,
        _ => keyword_filter(links, interests),
    }
}
```

- [ ] **Step 3: Update LlmContentFilter test calls**

In the test module of `filter.rs`, update all `filter.filter(...)` and `filter_with_fallback(...)` calls to pass a recorder. Create a helper:

```rust
    fn test_recorder() -> LlmRecorder {
        let dir = std::env::temp_dir().join(format!("kairo_filter_test_{}", std::process::id()));
        LlmRecorder::new(dir, 1024, 10).unwrap()
    }
```

Update each test to pass `&mut test_recorder()`:

```rust
    #[tokio::test]
    async fn test_llm_filter_selects_by_index() {
        let mock = MockLlm { response: "[0]".to_string() };
        let filter = LlmContentFilter::new(Box::new(mock));
        let links = sample_links();
        let interests = vec!["Rust".to_string()];
        let mut recorder = test_recorder();

        let result = filter.filter(&links, &interests, &mut recorder).await.unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].title, "Rust ownership guide");
    }
```

Apply the same pattern to all 4 tests.

- [ ] **Step 4: Update CrawlService to create and pass recorder**

In `src/app/crawl_service.rs`, add import:

```rust
use crate::provider::llm::recorder::LlmRecorder;
```

Add `recorder` field to `CrawlService`:

```rust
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
```

Update `CrawlService::new`:

```rust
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
```

Note: Uses `crate::infra::config::config_dir()` for home dir resolution.

- [ ] **Step 5: Update crawl_listing to pass recorder**

In `crawl_listing`, change the `filter_with_fallback` call:

```rust
    async fn crawl_listing(&mut self, source: &Source) -> Result<CrawlReport> {
        // ... existing code ...

        let filtered = if source.interests.is_empty() {
            println!("  未配置 interests，全选");
            links
        } else {
            let filter = self.filter.as_ref().expect("filter must be initialized");
            let filtered = filter_with_fallback(filter, &links, &source.interests, &mut self.recorder).await;
            println!("  LLM 筛选后 {} 个链接", filtered.len());
            filtered
        };

        // ... rest unchanged ...
    }
```

Note: `crawl_listing` changes from `&self` to `&mut self`.

- [ ] **Step 6: Update crawl_all call**

Since `crawl_listing` is now `&mut self`, the `crawl_all` method should still work since `self` is already `&mut self`.

- [ ] **Step 7: Verify build and tests**

Run: `cargo build 2>&1 | head -30`
Run: `cargo test 2>&1 | tail -20`
Expected: compiles, all tests pass

- [ ] **Step 8: Commit**

```bash
git add src/app/crawl/filter.rs src/app/crawl_service.rs
git commit -m "feat(log): integrate LLM recorder into CrawlService"
```

---

### Task 7: Integrate recorder into debug CLI

**Files:**
- Modify: `src/cli/debug.rs` — update `handle_chat` to use `provider::llm::chat()`

- [ ] **Step 1: Update handle_chat in debug.rs**

Add import at the top:

```rust
use crate::provider::llm::recorder::LlmRecorder;
```

Update `handle_chat` function — create a temporary recorder and use public chat:

```rust
async fn handle_chat(
    collection: &str,
    question: &str,
    config: &AppConfig,
    out_dir: &Path,
) -> Result<()> {
    let client = StoreClient::new(&config.qdrant)?;
    let embed_provider = crate::provider::embedding::create_provider(&config.embedding)?;
    let llm_provider = crate::provider::llm::create_provider(&config.llm)?;

    let log_dir = crate::infra::config::config_dir().join("log/llm_record");
    let mut recorder = LlmRecorder::new(
        log_dir,
        config.log.llm_max_file_size,
        config.log.llm_max_files,
    )?;

    let query_vector = rag_service::embed_query(question, &*embed_provider).await?;
    let results =
        rag_service::search(collection, query_vector.clone(), &client, config.rag.top_k).await?;
    let messages = rag_service::build_messages(collection, question, &results, &config.rag).await?;

    let answer = crate::provider::llm::chat(&*llm_provider, &messages, "debug", &mut recorder).await?;

    let output = serde_json::json!({
        "collection": collection,
        "question": question,
        "query_vector": query_vector,
        "search_results": results,
        "messages": messages,
        "answer": answer,
    });

    let dir = out_dir.join("chat");
    fs::create_dir_all(&dir).await?;
    let out_path = dir.join(question_filename(collection, question));
    write_json(&out_path, &output).await?;
    println!("-> {}", out_path.display());
    Ok(())
}
```

- [ ] **Step 2: Verify build compiles**

Run: `cargo build 2>&1 | head -30`
Expected: compiles without errors

- [ ] **Step 3: Run all tests**

Run: `cargo test 2>&1 | tail -20`
Expected: all tests pass

- [ ] **Step 4: Commit**

```bash
git add src/cli/debug.rs
git commit -m "feat(log): integrate LLM recorder into debug CLI"
```

---

### Task 8: Final verification and cleanup

- [ ] **Step 1: Run full test suite**

Run: `cargo test 2>&1`
Expected: all tests pass (existing + new recorder tests)

- [ ] **Step 2: Run clippy**

Run: `cargo clippy 2>&1 | head -30`
Expected: no warnings

- [ ] **Step 3: Verify feature-gated build**

Run: `cargo build --no-default-features 2>&1 | head -20`
Expected: compiles (recorder has no feature gates)

- [ ] **Step 4: Manual smoke test (optional)**

Run: `cargo run -- config show` to verify the new `log` field appears in config output.

- [ ] **Step 5: Final commit if any fixes needed**

```bash
git add -A
git commit -m "chore(log): final cleanup for LLM recorder"
```
