# Qwen Embedding Provider Design

> **日期**: 2026-04-28  
> **项目**: P_RAG  
> **状态**: 设计已确认，待实现规划

---

## 1. 动机

当前系统支持 `openai` 和 `local` 两种 embedding provider。用户希望接入阿里云 DashScope 的 Qwen embedding 模型，以支持中文场景下更优的向量表示。

## 2. 设计目标

- 新增 `"qwen"` provider 变体，通过 `EmbeddingConfig.provider` 字段切换
- 复用现有 `EmbeddingConfig` 配置结构（不改 model/config.rs）
- 遵循现有 `EmbeddingProvider` trait 和工厂模式
- DashScope embedding API 为同步接口，无需异步模式

## 3. API 契约

### 3.1 DashScope Embedding API

```
POST https://dashscope.aliyuncs.com/api/v1/services/embeddings/text-embedding/text-embedding
Authorization: Bearer <api_key>
Content-Type: application/json
```

**请求体**：
```json
{
  "model": "text-embedding-v2",
  "input": {
    "texts": ["文本1", "文本2", "文本3"]
  }
}
```

**响应体**：
```json
{
  "output": {
    "embeddings": [
      {"text_index": 0, "embedding": [0.123, -0.456, ...]},
      {"text_index": 1, "embedding": [0.789, -0.012, ...]}
    ]
  },
  "usage": {"total_tokens": 15}
}
```

### 3.2 配置映射

| `EmbeddingConfig` 字段 | DashScope 用途 | 默认值 |
|------------------------|---------------|--------|
| `api_key` | `Authorization: Bearer <key>` | 必需 |
| `model` | 请求体 `model` 字段 | `text-embedding-v2` |
| `base_url` | 覆盖 API 地址 | `https://dashscope.aliyuncs.com` |
| `provider` | 工厂选择 `"qwen"` | — |

### 3.3 维度映射

| model | dimension |
|-------|-----------|
| `text-embedding-v1` | 1536 |
| `text-embedding-v2` | 1536 |
| `text-embedding-v3` | 1024 |
| 未知模型 | 1536 |

## 4. 实现方案

### 4.1 需要改动的文件

| 文件 | 操作 | 说明 |
|------|------|------|
| `src/provider/embedding/qwen.rs` | 新建 | `QwenEmbed` 结构体 + `EmbeddingProvider` trait 实现 |
| `src/provider/embedding/mod.rs` | 修改 | 加 `pub mod qwen;` + 工厂函数加 `"qwen"` 分支 |

`model/config.rs` 不变。`EmbeddingConfig` 现有字段已满足需求。

### 4.2 `QwenEmbed` 结构体

```rust
pub struct QwenEmbed {
    client: HttpClient,
    api_key: String,
    model: String,
    base_url: String,
    dimension: usize,
}
```

### 4.3 配置示例

```toml
[embedding]
provider = "qwen"
api_key = "sk-xxxxxxxx"
model = "text-embedding-v2"
```

## 5. 不做的事

- 不支持 DashScope 异步 embedding API（`text-embedding-async-v1`）
- 不新增依赖
- 不修改 `EmbeddingConfig` 结构体
- 不改变 `doc_service.rs` / `rag_service.rs` / debug 命令 —— 工厂模式透明切换

---

*文档结束。*
