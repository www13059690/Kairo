# Qdrant Data Commands Design

> **日期**: 2026-04-28
> **项目**: P_RAG
> **状态**: 设计已确认，待实现规划

---

## 1. 动机

现有命令覆盖了集合 CRUD（`collection`）、文档导入流程（`doc`）、RAG 问答（`ask`）和管道调试（`debug`），但缺少直接查看和操作 Qdrant 中原始 point 数据的能力。用户需要一条命令直接查询"Qdrant 里存了什么"并执行基本的数据清理操作。

## 2. 设计目标

- 新建顶级 `data` 子命令，直接操作 Qdrant point 数据
- 支持查看类操作（list / show / count）和写入类操作（delete / delete-by-doc）
- 不走 `app/` 业务层，直接使用 `StoreClient` + `VectorOps`，与 `debug.rs` 风格一致
- JSON 和表格两种输出格式

## 3. 命令结构

```
qdrant-cli data <collection> <subcommand> [options]
```

`collection` 是第一个位置参数，所有子命令共享。

### 3.1 子命令定义

```rust
#[derive(Subcommand)]
pub enum DataCommands {
    /// 分页列出 points（cursor-based 翻页）
    List {
        /// 返回数量
        #[arg(long, default_value = "50")]
        limit: u64,
        /// 翻页游标（上一页返回的 next_cursor 值）
        #[arg(long)]
        cursor: Option<String>,
        /// JSON 格式输出
        #[arg(long)]
        json: bool,
        /// 包含向量
        #[arg(long)]
        with_vector: bool,
    },
    /// 查看单个 point 详情
    Show {
        /// Point ID (UUID)
        id: String,
        /// JSON 格式输出
        #[arg(long)]
        json: bool,
        /// 包含向量
        #[arg(long)]
        with_vector: bool,
    },
    /// 统计 point 数量
    Count {
        /// 按 doc_id 分组统计
        #[arg(long)]
        by_doc: bool,
    },
    /// 删除单个 point
    Delete {
        /// Point ID (UUID)
        id: String,
    },
    /// 按 doc_id 批量删除
    DeleteByDoc {
        /// 文档 ID
        doc_id: String,
        /// 跳过确认
        #[arg(long)]
        force: bool,
    },
}
```

### 3.2 Parameters 定义

```
point_id      → String (UUID 格式)
doc_id        → String (UUID 格式)
collection    → String
limit         → u64, default 50
cursor        → Option<String>, 上一页返回的 next_cursor
```

## 4. CLI 输出格式

### `list`

默认表格输出（紧凑）：

```
ID                                     DOC_ID                                FILE           CHUNK  TEXT
abc123-def456...                       f1e2d3c4...                           report.pdf     0      Quantum computing relies on...
abc124-def457...                       f1e2d3c4...                           report.pdf     1      The fundamental unit of...
```

`--json` 输出完整 JSON 数组，含 `next_cursor` 字段供下页使用。`--with-vector` 在 JSON 中包含向量。

`list` 结果始终打印 `next_cursor` 提示（若存在），用户用 `--cursor <value>` 获取下一页。

### `show`

默认逐行打印 payload 字段：
```
ID:          abc123...
Doc ID:      f1e2d3c4...
File:        report.pdf
Source:      /home/user/docs/report.pdf
Doc Type:    pdf
Chunk Index: 0
Text:        Quantum computing relies on...
```

`--json` 输出单条完整 JSON。`--with-vector` 包含向量。

### `count`

普通模式输出一个数字。`--by-doc` 输出表格：
```
DOC_ID                                COUNT
f1e2d3c4...                           42
a1b2c3d4...                           15
```

### `delete`

输出被删除的 point ID。

### `delete-by-doc`

执行前打印匹配的 point 数量并提示确认（除非 `--force`）。

## 5. 实现

### 5.1 Store 层（`src/store/vector.rs`）

新增操作：

```rust
impl<'a> VectorOps<'a> {
    /// 分页列出 points（返回 points + 下一页游标）
    pub async fn list_points(
        &self, collection: &str, cursor: Option<String>, limit: u64,
        with_vector: bool,
    ) -> Result<ScrollResult>;

/// scroll 返回结果
pub struct ScrollResult {
    pub points: Vec<PointDetail>,
    pub next_cursor: Option<String>,
}

    /// 获取单个 point
    pub async fn get_point(
        &self, collection: &str, id: &str,
        with_vector: bool,
    ) -> Result<Option<PointDetail>>;

    /// 获取 point 总数
    pub async fn count_points(&self, collection: &str) -> Result<usize>;

    /// 删除单个 point
    pub async fn delete_point(&self, collection: &str, id: &str) -> Result<bool>;

    /// 按 doc_id 批量删除
    pub async fn delete_by_doc_id(
        &self, collection: &str, doc_id: &str,
    ) -> Result<usize>;
}

/// 单个 point 的完整数据
pub struct PointDetail {
    pub id: String,
    pub payload: HashMap<String, String>,  // 所有非向量字段转为 string
    pub vector: Option<Vec<f32>>,
}
```

### 5.2 CLI 层（`src/cli/data.rs`）

直接调用 `StoreClient::new(&config.qdrant)` + `VectorOps::new(&client)`，不走 `app/` 层。

`count --by-doc` 实现：循环调用 `list_points`（通过 `next_cursor` 翻页）收集所有 point 的 `doc_id` payload，在内存中做 count group by。

### 5.3 文件变更

| 操作 | 文件 |
|------|------|
| 新增 | `src/cli/data.rs` |
| 修改 | `src/cli/args.rs` — 新增 `Commands::Data`、`DataCommands` enum |
| 修改 | `src/cli/mod.rs` — 新增 `pub mod data;` |
| 修改 | `src/main.rs` — 新增 dispatch arm |
| 修改 | `src/store/vector.rs` — 新增方法 + `PointDetail` struct |

## 6. 不做

- 不新增 `app/data_service.rs` — 直接操作 Qdrant 无需业务编排
- 不实现 `update` — Qdrant point update 逻辑复杂，超出"查看 + 删除"范围
- 不新增 `--config` / `--verbose` flag — 全局已提供
- `list` 不做数字 offset pagination — Qdrant 原生仅支持 cursor-based scroll
