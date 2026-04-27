# RAG Pipeline Debug Commands Design

> **日期**: 2026-04-27  
> **项目**: P_RAG  
> **状态**: 设计已确认，待实现规划

---

## 1. 动机

当前 RAG 流程（文档导入和问答）对用户是不透明的。用户输入文档或问题，只能看到最终结果，无法观察中间产物的正确性。需要一组调试命令将管道每步拆解为独立可运行的指令，输出到文件以便检查。

## 2. 设计目标

- 复用现有 provider/service 组件，不修改业务逻辑
- 产物以 JSON 文件写入 `.debug/` 目录（可通过 `--out-dir` 覆盖）
- 每一步可独立执行，输入仅需文件和/或问题文本
- 需要 Qdrant 的步骤（search/prompt/chat）需要目标 collection 已存在

## 3. 命令结构

```
P_RAG debug <subcommand> [--out-dir <dir>]

子命令：
  parse   — 解析文档，输出 chunks
  vision  — 对图片生成描述
  embed   — 解析文档并生成向量嵌入
  search  — 向量化问题并在 collection 中检索
  prompt  — 构建完整 LLM prompt（含上下文和历史）
  chat    — 完整 RAG 流程，每步产物分别落盘
```

全局选项 `--config`、`--verbose` 自动可用。

### 3.1 子命令定义

```rust
enum DebugCommands {
    /// 解析文档，输出 ParsedDocument
    Parse { path: PathBuf },

    /// 解析文档并生成向量嵌入
    Embed { path: PathBuf },

    /// 对图片生成描述（调用 VisionProvider）
    Vision { path: PathBuf },

    /// 向量化问题 + Qdrant 检索
    Search { collection: String, question: String },

    /// 构建完整 LLM prompt（检索 + 拼上下文 + 历史消息）
    Prompt { collection: String, question: String },

    /// 完整 RAG 流程，每步产物全落盘
    Chat { collection: String, question: String },
}
```

## 4. 输出规范

### 4.1 目录结构

默认输出根目录为 `.debug/`，可通过 `--out-dir` 覆盖。

```
.debug/
├── parse/
│   └── <file-stem>.json
├── embed/
│   └── <file-stem>.json
├── vision/
│   └── <file-stem>.json
├── search/
│   └── <collection>_<hash8>.json
├── prompt/
│   └── <collection>_<hash8>.json
└── chat/
    └── <collection>_<hash8>.json
```

- `<file-stem>`: 不含扩展名的文件名
- `<hash8>`: question 文本 SHA256 前 8 位十六进制

### 4.2 各产物 JSON Schema

**`parse` — ParsedDocument**:
```json
{
  "chunks": [{"content": "...", "index": 0}],
  "metadata": {
    "source_path": "/abs/path/to/file.txt",
    "doc_type": "text",
    "file_name": "file.txt"
  }
}
```

**`vision` — 图片描述**:
```json
{
  "image_path": "/abs/path/to/photo.png",
  "description": "这张图片展示了..."
}
```

**`embed` — 文档 + 向量**:
```json
{
  "source_path": "/abs/path/to/file.txt",
  "chunks": [
    {
      "content": "...",
      "index": 0,
      "embedding": [0.123, -0.456, ...]
    }
  ]
}
```

**`search` — 检索结果**:
```json
{
  "collection": "my-collection",
  "question": "项目用了什么数据库？",
  "query_vector": [0.1, 0.2, ...],
  "results": [
    {
      "score": 0.85,
      "text": "本项目使用 Qdrant...",
      "doc_id": "uuid",
      "chunk_index": 0,
      "source_path": "/path/to/doc.md",
      "file_name": "doc.md",
      "doc_type": "markdown"
    }
  ]
}
```

**`prompt` — LLM 消息列表**:
```json
{
  "collection": "my-collection",
  "question": "项目用了什么数据库？",
  "search_results": [...],
  "messages": [
    {"role": "system", "content": "你是..."},
    {"role": "user", "content": "历史消息..."},
    {"role": "assistant", "content": "历史回答..."},
    {"role": "user", "content": "以下是与问题相关的文档片段：\n\n...\n\n用户问题：..."}
  ]
}
```

**`chat` — 完整流程**:
```json
{
  "collection": "my-collection",
  "question": "项目用了什么数据库？",
  "query_vector": [...],
  "search_results": [...],
  "context": "[1] 来源: ...\n内容: ...",
  "messages": [...],
  "answer": "根据文档..."
}
```

## 5. 实现方案

### 5.1 需要改动的文件

| 文件 | 操作 | 说明 |
|------|------|------|
| `src/cli/args.rs` | 修改 | 新增 `DebugCommands` 枚举，`Commands` 增加 `Debug` 变体 |
| `src/cli/debug.rs` | 新建 | 所有 debug 子命令 handler：解析参数 → 调用底层组件 → 写文件 |
| `src/cli/mod.rs` | 修改 | 加 `pub mod debug;` |
| `src/main.rs` | 修改 | 加 `Commands::Debug` 分发分支 |

`app/`、`provider/`、`store/` 层不变。

### 5.2 组件复用方式

debug handler 直接从 config 构造所需的 provider/service 实例，调用现有公开 API：

| 子命令 | 复用的组件 |
|--------|-----------|
| `parse` | `ParserRegistry` + config |
| `vision` | `VisionProvider` 工厂函数 |
| `embed` | `ParserRegistry` + `EmbeddingProvider` 工厂函数 |
| `search` | `StoreClient` + `VectorOps` + `EmbeddingProvider` |
| `prompt` | `search` 所用组件 + `build_context` 逻辑 + `load_history` |
| `chat` | `prompt` 所用组件 + `LlmProvider` |

### 5.3 关键实现细节

- `search`/`prompt`/`chat` 加载对话历史（`RagService::load_history`），让 debug 产出的 prompt 与真实 ask 模式一致
- prompt 构建复用 `rag_service.rs` 中 `build_context` 的逻辑（将其改为 `pub(crate)` 可见）
- debug handler 的文件写入失败不应静默：打印错误到 stderr 并以非零退出码退出
- 向量数据较大时（几千维浮点数），JSON 文件会显著膨胀。可接受——这是调试用途，不是生产路径
- `search` 命令不需要 `LlmProvider`

## 6. 不做的事

- 不引入新的依赖
- 不修改任何 `app/` 层业务逻辑
- 不增加 dry-run 或管道暂停能力——每个命令独立运行
- 不支持 `--top-k` 等参数覆盖（使用配置文件中的值）
- 不覆盖已存在的输出文件：如果文件存在则直接覆盖（debug 场景，不重要的幂等性）

---

*文档结束。*
