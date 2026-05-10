# LLM 交互日志记录器 - 设计规格

## 问题

当前所有 LLM 交互（RAG 问答、爬取筛选、debug 命令）都没有持久化记录。调试时无法回溯 LLM 的输入输出，排查问题困难。

**用户故事**：作为用户，我希望所有与 LLM 的交互过程自动记录到本地文件，便于回溯、调试和分析。日志采用滚动策略，总大小不超过 100MB，单条记录不跨文件。

## 设计决策

| 决策 | 选择 | 理由 |
|------|------|------|
| 拦截方式 | 公共聊天函数 | 在 provider 层提供统一入口，所有调用方通过该函数调用 |
| 日志格式 | JSON Lines | 每行一条 JSON 记录，方便程序解析和查询 |
| 记录内容 | 消息 + 元数据 | 输入消息、输出回复、时间戳、模型名、provider、耗时、调用来源 |
| 滚动策略 | 序号轮转 | 100 个文件，每个 1MB，满了删最旧的重新写 |
| 语义连贯 | 整条写入 | 先序列化完整记录，再一次性写入，保证单条不跨文件 |

## 数据结构

### LlmRecord（单条日志记录）

```rust
// provider/llm/recorder.rs

use serde::Serialize;
use crate::model::chat::ChatMessage;

#[derive(Debug, Serialize)]
pub struct LlmRecord {
    pub timestamp: String,          // ISO 8601 UTC
    pub source: String,             // 调用来源: "rag", "crawl", "debug"
    pub provider: String,           // provider 名称
    pub latency_ms: u64,            // 耗时（毫秒）
    pub messages: Vec<ChatMessage>, // 输入消息
    pub response: String,           // LLM 回复
}
```

### LlmRecorder（日志记录器）

```rust
use std::path::PathBuf;
use std::fs::File;
use std::io::Write;

pub struct LlmRecorder {
    log_dir: PathBuf,           // ~/.kairo/log/llm_record/
    max_file_size: u64,         // 单文件上限，默认 1MB (1_048_576)
    max_files: usize,           // 最大文件数，默认 100
    current_file: Option<File>, // 当前写入的文件
    current_size: u64,          // 当前文件已写入大小
    current_index: usize,       // 当前文件序号 (1-based)
}
```

## 配置

### config.toml

```toml
[log]
dir = "~/.kairo/log"         # 日志根目录（可选，默认 ~/.kairo/log）
llm_max_file_size = 1048576  # 单文件上限字节数（可选，默认 1MB）
llm_max_files = 100          # 最大文件数（可选，默认 100）
```

### AppConfig 新增字段

```rust
pub struct AppConfig {
    // ... 现有字段 ...
    #[serde(default)]
    pub log: LogConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogConfig {
    #[serde(default = "default_log_dir")]
    pub dir: String,
    #[serde(default = "default_llm_max_file_size")]
    pub llm_max_file_size: u64,
    #[serde(default = "default_llm_max_files")]
    pub llm_max_files: usize,
}
```

## 目录结构

```
~/.kairo/
  config.toml
  sources.toml
  log/
    llm_record/
      llm_record_001.jsonl
      llm_record_002.jsonl
      ...
      llm_record_100.jsonl
```

## 模块设计

### 1. LlmRecorder（provider/llm/recorder.rs）

#### 初始化

```rust
impl LlmRecorder {
    pub fn new(log_dir: PathBuf, max_file_size: u64, max_files: usize) -> Result<Self> {
        // 1. 创建目录（如不存在）
        // 2. 扫描目录，找到最大的文件序号
        // 3. 打开该文件（追加模式），记录当前大小
        // 4. 如果目录为空，从 001 开始
    }
}
```

#### 写入逻辑

```rust
impl LlmRecorder {
    pub fn write(&mut self, record: &LlmRecord) -> Result<()> {
        // 1. 序列化记录为完整 JSON 行
        let line = serde_json::to_string(record)?;
        let bytes = line.as_bytes();

        // 2. 检查当前文件是否能容纳这条记录
        if self.current_size + bytes.len() as u64 > self.max_file_size {
            self.rotate()?;
        }

        // 3. 写入当前文件
        if let Some(file) = &mut self.current_file {
            file.write_all(bytes)?;
            file.write_all(b"\n")?;
            file.flush()?;
            self.current_size += bytes.len() as u64 + 1;
        }

        Ok(())
    }

    fn rotate(&mut self) -> Result<()> {
        // 1. 关闭当前文件
        // 2. 计算下一个序号
        // 3. 如果超过 max_files，删除最旧的文件
        // 4. 创建新文件
    }
}
```

#### 文件轮转规则

- 文件序号：001 ~ 100（3 位数字补零）
- 当前文件写满（超过 1MB）时，关闭当前文件，打开下一个序号的文件
- 当序号达到 100 时，删除 `llm_record_001.jsonl`，重新从 001 开始
- 启动时扫描目录，找到序号最大且未满的文件作为当前文件
- 如果所有文件都满了或目录为空，从 001 开始

#### 语义连贯保证

- `write()` 方法先将整条记录序列化为完整的 JSON 字符串
- 检查大小后一次性写入（`write_all`）
- 如果单条记录超过 1MB（极端情况），仍完整写入当前文件，然后立即轮转
- 绝不会把一条记录拆分到两个文件

### 2. 公共聊天函数（provider/llm/mod.rs）

```rust
pub async fn chat(
    provider: &dyn LlmProvider,
    messages: &[ChatMessage],
    source: &str,
    recorder: &mut LlmRecorder,
) -> Result<String> {
    let start = std::time::Instant::now();
    let response = provider.chat(messages).await;
    let elapsed = start.elapsed();

    // 无论成功失败都记录
    let record = LlmRecord {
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
        // 日志写入失败不影响正常业务
        eprintln!("LLM 日志写入失败: {e}");
    }

    response
}
```

### 3. 调用方改造

#### rag_service.rs

```rust
// 构造函数新增 recorder 参数
pub fn new(config: &AppConfig, recorder: LlmRecorder) -> Result<Self> { ... }

// 调用改为
let answer = provider::llm::chat(
    &*self.llm_provider,
    &messages,
    "rag",
    &mut self.recorder,
).await?;
```

#### crawl/filter.rs

```rust
// LlmContentFilter 新增 recorder 字段
pub struct LlmContentFilter {
    llm: Box<dyn LlmProvider>,
    prompt: ListingFilterPrompt,
    recorder: LlmRecorder,
}

// 调用改为
let response = provider::llm::chat(
    &*self.llm,
    &messages,
    "crawl",
    &mut self.recorder,
).await?;
```

#### cli/debug.rs

```rust
// 创建临时 recorder
let mut recorder = LlmRecorder::new(log_dir, max_file_size, max_files)?;
let answer = provider::llm::chat(
    &*llm_provider,
    &messages,
    "debug",
    &mut recorder,
).await?;
```

### 4. Recorder 初始化点

LlmRecorder 在应用启动时创建一次，通过 AppConfig 传入各服务：

```rust
// cli/mod.rs 或 main 初始化点
let log_dir = dirs::home_dir()
    .unwrap_or_default()
    .join(".kairo/log/llm_record");
let recorder = LlmRecorder::new(
    log_dir,
    config.log.llm_max_file_size,
    config.log.llm_max_files,
)?;
```

## 错误处理

| 场景 | 行为 |
|------|------|
| 日志目录不存在 | 自动创建 |
| 日志文件写入失败 | 打印 stderr 警告，不影响业务 |
| 单条记录超过 1MB | 完整写入当前文件，然后轮转 |
| 启动时目录已有文件 | 扫描找到最新未满的文件继续写入 |
| JSON 序列化失败 | 跳过该条记录，打印警告 |
| LLM 调用失败 | 仍然记录（response 字段标记为 [ERROR]） |

## 依赖

| Crate | 用途 | 状态 |
|-------|------|------|
| `chrono` | 时间戳格式化 | 需要新增 |
| `serde_json` | JSON 序列化 | 已有 |

## 文件清单

### 新建文件

| 路径 | 用途 |
|------|------|
| `src/provider/llm/recorder.rs` | LlmRecorder + LlmRecord |
| `src/provider/llm/mod.rs` (修改) | 公共 chat() 函数 |

### 修改文件

| 路径 | 变更 |
|------|------|
| `src/model/config.rs` | 新增 LogConfig，AppConfig 新增 log 字段 |
| `src/provider/llm/mod.rs` | 新增 pub async fn chat() |
| `src/app/rag_service.rs` | 使用公共 chat()，持有 recorder |
| `src/app/crawl/filter.rs` | 使用公共 chat()，持有 recorder |
| `src/cli/debug.rs` | 使用公共 chat()，创建临时 recorder |
| `src/infra/config.rs` | 初始化 recorder |
| `Cargo.toml` | 新增 chrono 依赖 |
