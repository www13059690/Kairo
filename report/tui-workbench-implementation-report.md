# TUI Workbench 实现报告

日期：2026-05-09

## 实现范围

本次实现为项目增加了一个可选的低开销 TUI 工作台，入口为：

```bash
P_RAG.exe ui [--sources ./sources.toml]
```

该入口由 `tui-support` feature 控制，未加入默认 feature。未启用时，`ui` 命令会返回清晰的配置错误，不会产生编译期缺失模块问题。

## CMD 变更

新增 CLI 命令：

```bash
P_RAG.exe ui
P_RAG.exe ui --sources ./sources.toml
```

相关行为：

- `--sources` 指定 TUI 加载和保存的 crawl source 配置文件。
- 未启用 `tui-support` 时，命令返回：`ui 功能未启用，请使用 tui-support feature 编译`。
- 启用 `tui-support` 后进入终端界面，支持 Documents、Crawl、Jobs、Config 四个页签。

## 实现原理

TUI 采用 `ratatui + crossterm`，只在 `tui-support` feature 下编译。运行时通过 `crossterm` 进入 raw mode 和 alternate screen，用事件循环读取按键，再调用 `ratatui` 渲染当前 `UiState`。

核心状态集中在 `src/tui/app.rs`：

- `UiTab` 管理 Documents、Crawl、Jobs、Config 页签。
- `UiState.sources` 和 `selected_source_index` 管理 `sources.toml` 中的爬取来源。
- `source_editor` 管理 source 新增/编辑时的字段输入。
- `jobs` 记录本次会话中的 crawl/import/delete 结果。
- `dirty_sources + confirm_quit` 防止未保存 source 时误退出。

业务能力不直接写在 TUI 层，而是通过 `src/app/ui_facade.rs` 调用：

- `load_sources_file` / `save_sources_file`
- `run_crawl_for_ui`
- `import_documents_for_ui`
- `list_documents_for_ui`
- `remove_document_for_ui`
- `list_collections_for_ui`

这样 CLI/TUI 能共享同一组应用层能力，避免 TUI 通过 shell 调 CLI。

## 架构变更

新增模块：

- `src/cli/ui.rs`：`ui` 命令 handler。
- `src/app/ui_facade.rs`：面向 CLI/TUI 的共享 facade。
- `src/tui/*`：TUI 状态、事件、渲染页面和 source editor。

修改模块：

- `Cargo.toml`：新增可选依赖 `ratatui`、`crossterm`，新增 `tui-support` feature。
- `src/cli/args.rs`：新增 `Commands::Ui(UiArgs)`。
- `src/main.rs`：新增 `ui` 命令分发。
- `src/lib.rs`：按 feature 导出 `tui` 模块。
- `src/app/doc_service.rs`：新增文档导入摘要、文档聚合列表、按 `doc_id` 删除能力。
- `src/cli/doc.rs`：`doc list/remove` 改为调用真实文档服务，不再是占位输出。
- `src/infra/config.rs`：测试模式下将 data dir 切到 temp，避免单元测试写用户 AppData 导致权限不稳定。

依赖方向保持为：

```text
cli/tui -> app/ui_facade -> app services -> infra/model/store
```

## 已知边界

- source editor 第一版支持文本字段编辑；Header auth 的键值表编辑还没有完整键盘路径。
- `skip_existing` 已进入 facade 和 UI 状态，但底层导入 pipeline 仍缺稳定文档身份，因此暂不做真实去重。
- `crw-renderer`、`crw-server`、`browser-profile` fetcher 仍保持预留状态，TUI 会阻止运行非 `Http` fetcher。
- 交互式 TUI smoke test 未在当前非交互 shell 中执行，避免命令挂起等待按键。

## 验证结果

已执行并通过：

```bash
cargo check --no-default-features
cargo check
cargo check --features tui-support,crawl-support
cargo test
cargo test --features tui-support,crawl-support
```

补充验证：

```bash
cargo check --no-default-features --features tui-support
cargo run --no-default-features -- ui
```

其中 no-feature `ui` 命令按预期返回清晰错误并以 exit code 1 退出。
