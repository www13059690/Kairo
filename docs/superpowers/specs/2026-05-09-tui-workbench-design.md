# P_RAG TUI 资料入库工作台设计

> 日期：2026-05-09  
> 项目：P_RAG  
> 范围：新增一个低开销 TUI，用于文档导入和爬取管理  
> 状态：设计已确认，等待实现计划

## 1. 背景

P_RAG 当前主要通过 CLI 使用，已经有文档管理、RAG 问答、调试命令、Qdrant 数据命令和网页爬取能力。最近的爬取改造已经把公开网页抓取、Cookie/Header 登录态抓取和 CRW-first 内容提取接入到 `crawl` 命令中。

用户希望为项目增加一定的可视化界面，但尽可能不增加性能消耗，也不大幅改变现有依赖架构。经过方案比较，第一版选择 TUI，而不是 Local Web 或完整 GUI。

这次 TUI 的定位不是替代 CLI，也不是重新做一套业务逻辑。它是一个资料入库工作台，重点打通两条路径：

1. 管理和执行网页爬取，把外部内容保存为 Markdown。
2. 管理文档导入，把文件或爬取结果导入指定 collection。

## 2. 目标

第一版目标：

1. 新增 `P_RAG.exe ui`，启动一个终端交互界面。
2. TUI 作为薄界面，复用 app 层能力，不通过 shell 反调 CLI 命令。
3. 支持文档导入：选择 collection、输入文件或目录路径、设置 `skip_existing`、执行导入并查看结果。
4. 支持文档管理：查看 collection 中已有文档，并删除指定文档。
5. 支持爬取管理：读取 `sources.toml`，选择 source 执行 crawl，查看结果和错误明细。
6. 支持结构化编辑 `sources.toml`：新增、编辑、删除 source，并保存回 TOML。
7. 保持资源占用低：不引入 Web server，不引入浏览器运行时，不做后台常驻服务。

非目标：

1. 第一版不做 Local Web。
2. 第一版不做文档内容预览。
3. 第一版不做完整文件浏览器。
4. 第一版不做后台 watcher。
5. 第一版不做复杂任务队列和并行任务调度。
6. 第一版不实现 `crw-renderer`、`crw-server`、`browser-profile` fetcher，只展示预留值或禁止启用。
7. 第一版不承诺保留 `sources.toml` 原始注释和手写排版。

## 3. 推荐方案

采用 **TUI thin shell + shared app facade + structured source editor**。

整体思路：

```text
CLI command
  -> app services / app facade

TUI command
  -> app services / app facade
```

CLI 和 TUI 不互相调用。CLI 继续处理命令行参数，TUI 负责事件循环和界面状态，两者都调用同一层 app 能力。这样可以避免 TUI 通过 `std::process::Command` 反调 `P_RAG.exe doc add` 或 `P_RAG.exe crawl`，也方便在 TUI 里拿到结构化错误和任务结果。

TUI 使用 `ratatui + crossterm`，放进可选 feature：

```toml
tui-support = ["dep:ratatui", "dep:crossterm"]
```

为了尽量不影响现有构建，`tui-support` 第一版不加入 default feature。未启用该 feature 时，`ui` 命令返回明确的配置错误；启用后才编译 TUI 相关依赖和界面模块。

## 4. 架构设计

新增模块建议：

```text
src/app/
  ui_facade.rs

src/tui/
  mod.rs
  app.rs
  events.rs
  screens/
    mod.rs
    documents.rs
    crawl.rs
    source_editor.rs
    jobs.rs
    config.rs
```

`src/app/ui_facade.rs` 是 CLI 和 TUI 之间的共享编排层。它不负责绘制界面，只把当前 CLI 中已经能做的业务动作包装成更适合 TUI 调用的函数。

建议的 facade 能力：

```text
load_ui_context(config_path)
  -> 当前 config、config 路径、默认 sources.toml 路径、crawl output_dir

list_collections()
  -> collection 列表

list_documents(collection)
  -> 文档列表

import_documents(collection, path, skip_existing)
  -> 导入结果

remove_document(collection, doc_id)
  -> 删除结果

load_sources(path, config_path)
  -> SourcesConfig

save_sources(path, sources)
  -> 保存结果

run_crawl(sources, crawl_config)
  -> CrawlReport
```

如果已有能力已经在 app service 中存在，facade 只做轻量转发。如果某些逻辑目前写在 `src/cli/*.rs` 中，则抽到 app 层，让 CLI 和 TUI 共用。

依赖方向保持：

```text
cli -> app -> infra / model
tui -> app -> infra / model
```

`app` 不能依赖 `cli` 或 `tui`。`tui` 不直接依赖 Qdrant 客户端、parser、crawl 细节实现，而是通过 app service 或 facade 调用。

## 5. TUI 页面结构

第一版提供四个 tab：

```text
[Documents] [Crawl] [Jobs] [Config]
```

全局布局：

```text
┌ P_RAG UI ─────────────────────────────────────────────┐
│ [Documents] [Crawl] [Jobs] [Config]                   │
├───────────────────────────────────────────────────────┤
│ main content                                          │
├───────────────────────────────────────────────────────┤
│ status / shortcuts / latest error                     │
└───────────────────────────────────────────────────────┘
```

键盘约定：

| 按键 | 行为 |
| --- | --- |
| `Tab` / `Shift+Tab` | 切换焦点区域 |
| `←` / `→` | 切换 tab |
| `↑` / `↓` | 列表移动 |
| `Enter` | 执行当前选中动作或进入编辑 |
| `e` | 编辑当前 source |
| `n` | 新增 source |
| `d` | 删除当前 source 或文档，需确认 |
| `r` | 运行当前 source crawl |
| `a` | 运行全部 source crawl |
| `i` | 导入当前路径 |
| `s` | 保存 sources 修改 |
| `Esc` | 退出弹窗或取消编辑 |
| `q` | 退出 TUI，存在未保存修改时先确认 |

第一版不需要鼠标支持。

## 6. Documents 页面

Documents 页围绕文档导入和 collection 文档列表设计。

草图：

```text
[Documents]

Collection
> my-notes
  private-wiki
  default

Import
  path:          ./data/crawled
  skip existing: [x]
  action:        [Import Path]

Documents
  id/title/path                         status
> 018f...  ./data/crawled/wiki/a.md     imported
  022a...  ./notes/rust.pdf             imported

Result
  imported: 12, skipped: 3, failed: 1
```

第一版能力：

1. 列出 collection。
2. 选择目标 collection。
3. 输入文件或目录路径。
4. 切换 `skip_existing`。
5. 执行导入。
6. 展示本次导入结果，包括成功、跳过、失败和错误。
7. 展示 collection 中已有文档列表。
8. 删除选中文档，删除前弹出确认。
9. 从 Crawl 页带入输出目录，快速导入刚爬取的 Markdown。

不做：

1. 不做文件内容预览。
2. 不做完整文件浏览器。
3. 不做 embedding 细粒度进度条。
4. 不做批量编辑文档 metadata。

导入执行策略：

```text
用户选择 collection 和 path
  -> TUI 调用 import_documents(collection, path, skip_existing)
  -> app 层执行现有 doc add 逻辑
  -> 返回结构化结果
  -> TUI 更新 Result 和 Jobs
```

导入任务第一版串行执行。执行期间当前页面进入 running 状态，禁用重复提交。

## 7. Crawl 页面

Crawl 页围绕 `sources.toml` 管理和爬取执行设计。

草图：

```text
[Crawl]

Sources
> Private Wiki      cookie   http   last: failed 401
  Rust Blog         none     http   last: ok
  Private Docs      headers  http   last: not run

Details
  name:        Private Wiki
  url:         https://wiki.example.com/page
  fetcher:     http
  extractor:   crw
  auth:        cookie env=PRIVATE_WIKI_COOKIE
  selector:    main
  output:      data/crawled/private-wiki

Actions
  [Run Selected] [Run All] [Edit] [New] [Delete] [Import Output]
```

第一版能力：

1. 读取默认 `sources.toml`，也允许从启动参数指定路径。
2. 列出所有 source。
3. 显示 source 的 `name`、`auth type`、`fetcher` 和最近一次运行结果。
4. 查看选中 source 的详情。
5. 执行选中 source。
6. 执行全部 source。
7. 新增、编辑、删除 source。
8. 保存 `sources.toml`。
9. 将 crawl 输出目录传给 Documents 页，用于后续导入。
10. 展示 crawl 错误明细，包括认证失败、空 HTML、空 Markdown、未实现 fetcher 等。

运行策略：

```text
用户选择 source
  -> TUI 调用 run_crawl([source], crawl_config)
  -> CrawlService 顺序执行 fetch/extract/store
  -> 返回 CrawlReport
  -> TUI 更新 source last status 和 Jobs
```

`Run All` 仍然串行执行，沿用 `delay_ms`。第一版不做取消任务。如果后续要取消，需要给 crawl pipeline 增加 cancellation token，不放进第一版。

## 8. Source 编辑器

第一版使用结构化表单，不直接编辑原始 TOML 文本。

字段：

```text
name
url
fetcher
extractor
auth type
cookie env
headers
selector
xpath
only_main_content
include_tags
exclude_tags
```

字段行为：

| 字段 | 行为 |
| --- | --- |
| `name` | 必填，不能为空。 |
| `url` | 必填，保存前校验 URL 格式。 |
| `fetcher` | 枚举：`http`、`crw-renderer`、`crw-server`、`browser-profile`。第一版只允许运行 `http`。 |
| `extractor` | 枚举：第一版只有 `crw`。 |
| `auth type` | 枚举：`none`、`cookie`、`headers`。 |
| `cookie env` | `auth type = cookie` 时必填。 |
| `headers` | `auth type = headers` 时显示 key/value 列表。 |
| `selector` | 可选 CSS selector。 |
| `xpath` | 可选 XPath。 |
| `only_main_content` | 布尔值，默认 true。 |
| `include_tags` | 可选，逗号分隔或列表编辑。 |
| `exclude_tags` | 可选，逗号分隔或列表编辑。 |

保存策略：

1. TUI 读取 `SourcesConfig` 后在内存中编辑。
2. 保存前校验字段。
3. 保存时用 `toml::to_string_pretty` 写回文件。
4. 不写入真实 Cookie 或 token，只保存环境变量名或 `${ENV_NAME}` 占位符。
5. 保存成功后清除 dirty 标记。

明确代价：

1. 第一版不保留原 `sources.toml` 注释。
2. 第一版不保留手写排版。
3. 如果用户需要保留注释，后续可以增加“打开外部编辑器”或“原文编辑高级模式”。

## 9. Jobs 页面

Jobs 页只记录当前 TUI 会话中的操作结果，不做持久化任务系统。

草图：

```text
[Jobs]

time       type     target          status   message
10:30:12   crawl    Private Wiki    failed   HTTP 401, auth may be invalid
10:32:01   crawl    Rust Blog       ok       data/crawled/rust-blog/...
10:33:10   import   private-wiki    ok       imported 12, skipped 3
```

记录内容：

```rust
struct UiJob {
    id: usize,
    started_at: SystemTime,
    finished_at: Option<SystemTime>,
    kind: UiJobKind,
    target: String,
    status: UiJobStatus,
    message: String,
}
```

第一版状态：

```text
running
ok
failed
skipped
```

Jobs 页用于用户确认刚才发生了什么，也用于从失败结果跳回对应页面。它不替代日志系统。

## 10. Config 页面

Config 页第一版只读为主，展示路径和关键配置。

内容：

```text
config path:     ...
sources path:    ...
crawl output:    data/crawled
timeout:         30s
delay:           1000ms
user_agent:      P_RAG/0.1.0
```

第一版可以允许切换 `sources.toml` 路径，但不直接编辑全局 `config.toml`。配置编辑牵涉字段较多，留到后续。

## 11. 错误处理

错误展示原则：

1. TUI 底部状态栏显示最近一条错误。
2. 当前页面的结果区域显示与当前操作相关的错误。
3. Jobs 页保留本次会话中的错误历史。
4. 敏感信息不展示：Cookie、Authorization、API key、展开后的环境变量值都不能出现在 UI 中。
5. 保存 `sources.toml` 失败时保留内存中的编辑内容，允许用户修改路径或重试。

典型错误：

| 场景 | TUI 行为 |
| --- | --- |
| `sources.toml` 不存在 | Crawl 页显示空列表和创建入口。 |
| source 校验失败 | Source 编辑器停留在当前字段，显示错误。 |
| Cookie 环境变量缺失 | Crawl 结果显示缺失的环境变量名。 |
| HTTP 401/403 | Crawl 结果显示认证可能失效或权限不足。 |
| Markdown 为空 | 提示检查 `selector`、`only_main_content` 或 JS 渲染需求。 |
| 导入路径不存在 | Documents 页显示路径错误，不创建 job success。 |
| Qdrant 连接失败 | Documents 页和 Jobs 页显示连接错误。 |

## 12. 性能和资源约束

第一版控制成本的方式：

1. TUI 只在用户执行 `ui` 命令时启动。
2. 不启动 HTTP server。
3. 不加载浏览器。
4. 不做后台 watcher。
5. 不做并发任务队列。
6. 文档列表和 source 列表按需刷新。
7. 任务执行期间只刷新必要区域。

TUI 依赖只进入 `tui-support` feature，不影响关闭该 feature 的构建。

## 13. 测试策略

单元测试：

1. `UiState` tab 切换、焦点切换、dirty 标记。
2. Source 表单到 `Source` 的转换。
3. `Source` 校验：空 name、空 URL、非法 URL、cookie env 缺失、headers 缺失。
4. `SourcesConfig` 保存前序列化。
5. Job 状态追加和更新。

集成测试：

1. facade 加载 `sources.toml`。
2. facade 保存 source 后可再次读取。
3. TUI 调用的 document import facade 复用现有导入逻辑。
4. TUI 调用的 crawl facade 复用现有 `CrawlService`。

手动验证：

1. `P_RAG.exe ui` 可启动和退出。
2. Crawl 页可读取现有 `sources.toml`。
3. 可新增一个公开 source，保存后文件可被 CLI `crawl` 使用。
4. 可运行公开 source 并生成 Markdown。
5. 可把 crawl 输出目录带入 Documents 页。
6. 可导入该目录到指定 collection。

## 14. 后续扩展

第一版稳定后，可以按优先级扩展：

1. Source 原文编辑或外部编辑器集成，用于保留注释。
2. 文件浏览器。
3. 文档内容预览。
4. crawl 任务取消。
5. CRW renderer fetcher。
6. Browser profile fetcher。
7. 更细粒度的导入进度。
8. 持久化 job history。

## 15. 决策记录

| 决策 | 选择 | 理由 |
| --- | --- | --- |
| 界面形态 | TUI | 比 Local Web 更轻，不需要服务和浏览器，适合当前 CLI 项目。 |
| 架构方式 | TUI 和 CLI 共用 app 层 | 避免 TUI 反调 CLI，错误和结果可以结构化处理。 |
| source 编辑 | 结构化表单 | 比原文编辑更稳，字段校验更直接。 |
| 注释保留 | 第一版不保证 | 使用 `toml::to_string_pretty` 简化实现，后续再补高级模式。 |
| 任务执行 | 第一版串行 | 减少状态复杂度，复用当前 crawl/doc 行为。 |
| 功能范围 | Documents + Crawl | 贴合资料入库工作流，避免第一版做成大而全的控制台。 |
