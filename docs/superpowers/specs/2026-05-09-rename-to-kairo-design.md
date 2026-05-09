# Rename: qdrant-cli → Kairo

## Overview

将项目从 `qdrant-cli` / `P_RAG` 重命名为 `Kairo`（命令行：`kairo`）。同时将配置目录从平台约定路径（`~/.config/qdrant-cli/`）简化为 `~/.kairo/`。

## 目标

1. 所有用户可见的名称统一为 `Kairo` / `kairo`
2. 配置和数据目录统一到 `~/.kairo/`
3. 保持 `qdrant-client` 库依赖不变
4. 历史文档同步更新

## 变更清单

### 1. Cargo.toml

```toml
# Before
name = "P_RAG"

# After
name = "kairo"
```

### 2. CLI 命令名 — `src/cli/args.rs`

```rust
// Before
#[command(name = "qdrant-cli")]

// After
#[command(name = "kairo")]
```

测试中的 `parse_from(["qdrant-cli", ...])` 全部改为 `parse_from(["kairo", ...])`（第 287、298 行）。

### 3. 配置目录 — `src/infra/config.rs`

去掉 `directories::ProjectDirs`（它总会插入 `.config/` 层，无法生成 `~/.kairo/`），改为直接拼接 `$HOME/.kairo`：

```rust
// Before
use directories::ProjectDirs;

pub fn config_dir() -> PathBuf {
    ProjectDirs::from("", "", "qdrant-cli")
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf {
    ProjectDirs::from("", "", "qdrant-cli")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

// After
fn home_dir() -> PathBuf {
    #[cfg(unix)]
    { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())) }

    #[cfg(windows)]
    {
        std::env::var("USERPROFILE")
            .or_else(|_| {
                let drive = std::env::var("HOMEDRIVE")?;
                let path = std::env::var("HOMEPATH")?;
                Ok(format!("{drive}{path}"))
            })
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."))
    }
}

pub fn config_dir() -> PathBuf {
    home_dir().join(".kairo")
}

pub fn data_dir() -> PathBuf {
    home_dir().join(".kairo")
}
```

同时移除 `Cargo.toml` 中的 `directories` 依赖（如果其他地方不再使用）。

**实际路径变化：**

| 文件 | 旧路径 | 新路径 |
|------|--------|--------|
| config.toml | `~/.config/qdrant-cli/config.toml` | `~/.kairo/config.toml` |
| sources.toml | `~/.config/qdrant-cli/sources.toml` | `~/.kairo/sources.toml` |
| history | `~/.local/share/qdrant-cli/history/` | `~/.kairo/history/` |

测试中的临时目录名 `qdrant_cli_test_*` 改为 `kairo_test_*`（第 312、341、362、415 行）。

### 4. 测试 — `src/cli/logging.rs`

`parse_from(["qdrant-cli", ...])` 改为 `parse_from(["kairo", ...])`（第 60、70 行）。

### 5. 测试 — `src/cli/crawl.rs`

临时目录 `qdrant_cli_test_crawl_sources` 改为 `kairo_test_crawl_sources`（第 106 行）。

### 6. CLAUDE.md

- 第 23 行：`qdrant-cli` → `kairo`
- 第 49 行：配置路径 `~/.config/qdrant-cli/config.toml` → `~/.kairo/config.toml`
- 第 52 行：历史路径 `~/.local/share/qdrant-cli/history/` → `~/.kairo/history/`

### 7. 历史文档（docs/）

以下文档中的 `qdrant-cli` 引用全部改为 `kairo`：

- `docs/superpowers/specs/2026-04-25-qdrant-rag-design.md`
- `docs/superpowers/specs/2026-04-28-qdrant-data-commands-design.md`
- `docs/superpowers/specs/2026-05-08-crawl-feature-design.md`
- `docs/superpowers/plans/2026-04-25-qdrant-rag-cli.md`
- `docs/superpowers/plans/2026-05-09-tui-workbench.md`

## 不变项

- `qdrant-client` crate 依赖及所有 `use qdrant_client::...` import
- `Cargo.lock`（cargo build 自动更新）
- 仓库目录名 `P_RAG`
- 项目描述中对 Qdrant 的技术说明（如 CLAUDE.md 中 "built on Qdrant"）

## 验证

```bash
cargo build
cargo test
# 确认 ~/.kairo/ 路径正确
```
