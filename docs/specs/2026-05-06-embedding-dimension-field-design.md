# Embedding Request Dimension 字段

## 问题

`doc add` 成功报告添加了 chunks，但 Qdrant 中实际 points 为 0。根因是 embedding provider 生成的向量维度与 Qdrant collection 配置的维度不匹配，Qdrant gRPC 层面接受了请求但写入时丢弃数据。

## 方案

在支持 `dimension` 参数的 embedding API 请求中添加该字段，使返回的向量维度与配置一致。

### 改动范围

**OpenAI (`src/provider/embedding/openai.rs`)**
- `EmbeddingRequest` 新增 `dimensions: Option<usize>` 字段（`#[serde(skip_serializing_if = "Option::is_none")]`）
- `embed()` 构造请求时传入 `Some(self.dimension)`
- 仅 `text-embedding-3-small` 和 `text-embedding-3-large` 支持此参数，旧模型 `text-embedding-ada-002` 不支持，设为 `None`

**Qwen/DashScope (`src/provider/embedding/qwen.rs`)**
- DashScope API 不支持 dimension 参数，保持不变

**Local/Ollama (`src/provider/embedding/local.rs`)**
- Ollama 不支持 dimension 参数，保持不变

### 不改动

- `EmbeddingProvider` trait 不变
- `EmbeddingConfig` 不变（已有 `model` 字段，dimension 由 provider 根据 model 推断）
