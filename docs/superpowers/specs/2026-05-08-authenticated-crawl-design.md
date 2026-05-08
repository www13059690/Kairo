# 需要登录网站的 CRW-first 爬取设计文档

> **日期**: 2026-05-08
> **项目**: P_RAG
> **范围**: 在现有 `crawl` 功能上增加 trait-based、CRW-first 的可扩展抓取架构
> **状态**: 基础版设计，等待用户审阅

---

## 1. 背景

当前 `P_RAG` 已经有基础爬取能力：

- `src/cli/crawl.rs` 负责解析 `crawl` 命令、读取 `sources.toml`。
- `src/app/crawl_service.rs` 使用 `reqwest` 请求单个 URL。
- `crw_extract::readability::extract_metadata` 提取标题。
- `crw_extract::markdown::html_to_markdown` 将 HTML 转成 Markdown。
- Markdown 保存到 `data/crawled/{source}/{title}.md`，之后可用 `doc add` 导入 RAG。

这个实现适合公开静态页面，但不适合需要登录的网站。登录网站通常涉及 Cookie、Header token、SSO、验证码、2FA、前端路由、JS 渲染和会话过期。第一版不追求一次解决所有情况，而是先建立稳定的架构边界，让后续接入 CRW renderer、CRW server 或浏览器 profile 时不需要重写主流程。

## 2. 设计目标

基础版目标：

1. 将抓取流程改成 trait-based 架构，拆分“获取页面”“提取内容”“保存文件”三个职责。
2. 以 CRW 生态为主线，内容提取从低阶 `html_to_markdown` 升级为 `crw_extract::extract` 高阶管线。
3. 保留当前公开网页抓取能力，默认行为兼容现有 `sources.toml`。
4. 第一版支持需要登录但页面不复杂的网站：通过环境变量提供 Cookie 或 Header。
5. 为 CRW renderer、CRW server、浏览器登录态预留扩展点，但不在第一版实现复杂浏览器登录。
6. 所有敏感认证信息不写入 `sources.toml`，只通过环境变量读取。

非目标：

1. 第一版不实现用户名密码自动登录。
2. 第一版不实现验证码、短信、2FA、企业 SSO 的自动处理。
3. 第一版不实现浏览器 profile 持久化登录态。
4. 第一版不实现多页面深度 crawl、站内链接递归、调度系统。
5. 第一版不引入外部 CRW server 作为必需运行时依赖。

## 3. 推荐方案

采用 **trait-based + CRW-first**：

```text
CrawlService
  -> PageFetcher      获取页面 HTML
  -> ContentExtractor 使用 CRW 提取 Markdown、标题、links
  -> PageStore        保存 Markdown 文件
```

这样主流程只依赖抽象能力，不绑定具体工具。公开网页可以继续使用 HTTP fetcher；需要 Cookie 或 Header 的登录网页也可以先走 HTTP fetcher；需要 JS 渲染时后续新增 CRW renderer fetcher；如果未来决定运行 CRW server，也可以新增 CRW server fetcher。

## 4. 核心接口

### 4.1 PageFetcher

`PageFetcher` 只负责把 `Source` 变成 HTML 页面，不做 Markdown 转换。

```rust
#[async_trait::async_trait]
pub trait PageFetcher: Send + Sync {
    async fn fetch(&self, source: &Source) -> Result<FetchedPage>;
}
```

基础数据结构：

```rust
#[derive(Debug, Clone)]
pub struct FetchedPage {
    pub source_url: String,
    pub final_url: String,
    pub html: String,
    pub status: Option<u16>,
    pub elapsed_ms: u64,
    pub rendered_with: RenderedWith,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderedWith {
    Http,
    CrwRenderer,
    CrwServer,
    BrowserProfile,
}
```

`rendered_with` 用于记录页面是怎么拿到的，后续可写进 metadata，方便排查“这个页面是不是经过 JS 渲染”。

### 4.2 ContentExtractor

`ContentExtractor` 只负责从 HTML 中提取适合 RAG 的内容。

```rust
pub trait ContentExtractor: Send + Sync {
    fn extract(&self, source: &Source, page: &FetchedPage) -> Result<ExtractedPage>;
}
```

基础数据结构：

```rust
#[derive(Debug, Clone)]
pub struct ExtractedPage {
    pub title: String,
    pub markdown: String,
    pub links: Vec<String>,
}
```

第一版只实现 `CrwContentExtractor`。它使用 CRW 原生高阶管线：

```rust
crw_extract::extract(crw_extract::ExtractOptions {
    raw_html: &page.html,
    source_url: &page.final_url,
    status_code: page.status.unwrap_or(200),
    elapsed_ms: page.elapsed_ms,
    formats: &[crw_core::types::OutputFormat::Markdown, crw_core::types::OutputFormat::Links],
    rendered_with: Some(page.rendered_with.as_str().to_string()),
    only_main_content: source.only_main_content.unwrap_or(true),
    include_tags: &source.include_tags,
    exclude_tags: &source.exclude_tags,
    css_selector: source.selector.as_deref(),
    xpath: source.xpath.as_deref(),
    chunk_strategy: None,
    query: None,
    filter_mode: None,
    top_k: None,
})
```

当前 `crw-extract 0.3.5` 的 `ExtractOptions` 引用了 `crw_core::types::OutputFormat`，基础版实现需要在 `Cargo.toml` 中显式加入 `crw-core = "0.3.6"`，与当前 lockfile 中的 `crw-core` 版本保持一致。

### 4.3 PageStore

`PageStore` 负责落盘，保留当前按 source 分目录保存的行为。

```rust
#[async_trait::async_trait]
pub trait PageStore: Send + Sync {
    async fn save(&self, source: &Source, page: &ExtractedPage) -> Result<PathBuf>;
}
```

第一版实现 `MarkdownFileStore`：

```text
data/crawled/
  private-wiki/
    some-title.md
```

文件名仍然使用当前 `sanitize_filename` 和 `sanitize_dir_name` 规则。

## 5. 第一版组件

### 5.1 CrawlService

`CrawlService` 从“直接请求 + 直接转换 + 直接保存”改成编排器：

```text
for source in sources:
  fetcher = fetcher_registry.resolve(source.fetcher)
  fetched = fetcher.fetch(source)
  extracted = extractor.extract(source, fetched)
  path = store.save(source, extracted)
  report.success += 1
```

它继续负责：

- 遍历 sources。
- 打印进度。
- 失败后记录错误并跳过。
- 按 `delay_ms` 控制请求间隔。
- 返回 `CrawlReport`。

它不再直接依赖 `reqwest::Client` 和 `crw_extract` 的具体调用细节。

### 5.2 HttpFetcher

`HttpFetcher` 是第一版主力 fetcher：

```text
职责：
- 用 reqwest 请求 URL
- 设置 timeout 和 user_agent
- 应用 Cookie/Header 认证信息
- 跟随重定向
- 返回最终 HTML、状态码、final_url
```

适用场景：

- 公开网页。
- 登录后复制 Cookie 即可访问的网页。
- 使用 `Authorization`、`X-API-Key` 等 Header 即可访问的网页。

不适用场景：

- 内容完全由 JS 渲染，HTTP 返回的是空壳 HTML。
- 必须执行前端代码才能生成真实内容。
- 必须通过浏览器指纹、复杂 SSO、验证码或 2FA 才能访问。

### 5.3 CrwContentExtractor

`CrwContentExtractor` 负责 CRW-first 内容处理。

相比当前实现，它应该优先使用 `crw_extract::extract`，让 CRW 处理：

- HTML 清理。
- Readability 正文抽取。
- Markdown 输出。
- Metadata 提取。
- Links 提取。
- CSS selector 或 XPath 限定内容区域。

如果 `crw_extract::extract` 返回空 Markdown，错误信息应提示用户可能需要：

- 配置 `selector`。
- 设置 `only_main_content = false`。
- 后续切换到 CRW renderer fetcher。

### 5.4 MarkdownFileStore

`MarkdownFileStore` 从当前 `CrawlService::save_markdown` 提取出来。

它只关心：

- 输出目录。
- source 目录名。
- title 文件名。
- 创建目录。
- 写入 Markdown。

后续如果要保存 front matter、JSON sidecar、原始 HTML 或截图，可以新增 store 或扩展 store 配置。

## 6. 配置设计

### 6.1 Source 保持兼容

当前配置仍然有效：

```toml
[[sources]]
name = "Rust Blog"
url = "https://blog.rust-lang.org"
```

等价于：

```toml
[[sources]]
name = "Rust Blog"
url = "https://blog.rust-lang.org"
fetcher = "http"
extractor = "crw"
only_main_content = true
```

### 6.2 扩展后的 Source

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    pub name: String,
    pub url: String,
    pub fetcher: FetcherKind,
    pub extractor: ExtractorKind,
    pub auth: AuthConfig,
    pub selector: Option<String>,
    pub xpath: Option<String>,
    pub only_main_content: Option<bool>,
    pub include_tags: Vec<String>,
    pub exclude_tags: Vec<String>,
}
```

默认值：

```text
fetcher = "http"
extractor = "crw"
auth = "none"
selector = none
xpath = none
only_main_content = true
include_tags = []
exclude_tags = []
```

### 6.3 认证配置

第一版认证配置只支持 `none`、`cookie`、`headers`。

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum AuthConfig {
    None,
    Cookie { env: String },
    Headers { headers: std::collections::BTreeMap<String, String> },
}
```

`AuthConfig::Cookie` 从环境变量读取完整 Cookie 字符串：

```toml
[[sources]]
name = "Private Wiki"
url = "https://wiki.example.com/page"
fetcher = "http"
extractor = "crw"
auth = { type = "cookie", env = "PRIVATE_WIKI_COOKIE" }
```

运行前用户设置：

```powershell
$env:PRIVATE_WIKI_COOKIE = "sessionid=abc; csrftoken=def"
```

`AuthConfig::Headers` 支持 `${ENV_NAME}` 占位符：

```toml
[[sources]]
name = "Private Docs"
url = "https://docs.example.com/private"
fetcher = "http"
extractor = "crw"
auth = { type = "headers", headers = { Authorization = "Bearer ${DOCS_TOKEN}" } }
```

运行前用户设置：

```powershell
$env:DOCS_TOKEN = "example-token"
```

安全要求：

- 不把 Cookie 或 token 直接写进 `sources.toml`。
- verbose 日志不能打印 Cookie、Authorization 或其他敏感 Header 的完整值。
- 报错时只显示环境变量名，不显示环境变量值。

## 7. CRW-first 策略

基础版 CRW 使用边界：

```text
HttpFetcher:
  负责获取 HTML

CrwContentExtractor:
  负责 HTML -> Markdown / metadata / links
```

后续 CRW renderer 接入边界：

```text
CrwRendererFetcher:
  负责通过 CRW renderer 获取渲染后 HTML

CrwContentExtractor:
  继续复用同一套 CRW 提取逻辑
```

后续 CRW server 接入边界：

```text
CrwServerFetcher:
  调用 CRW /v1/scrape
  如果 CRW server 已返回 Markdown，可直接构造 ExtractedPage
  如果只返回 HTML，则继续交给 CrwContentExtractor
```

这样可以逐步利用 CRW 原生能力，但不把第一版绑定到外部服务或不成熟的登录 profile API 上。

## 8. CLI 行为

现有命令保持不变：

```powershell
.\target\debug\P_RAG.exe crawl
.\target\debug\P_RAG.exe crawl --name "Private Wiki"
.\target\debug\P_RAG.exe crawl --url "https://example.com/article"
```

`--url` 临时源默认使用：

```text
fetcher = http
extractor = crw
auth = none
```

第一版不新增登录命令。需要登录的网站通过 `sources.toml` 配置认证方式，通过环境变量传入 Cookie 或 token。

未来可以新增：

```powershell
.\target\debug\P_RAG.exe crawl auth login --name "Private Wiki"
.\target\debug\P_RAG.exe crawl auth status --name "Private Wiki"
```

但这些命令属于浏览器 profile 阶段，不进入基础版。

## 9. 典型数据流

### 9.1 公开网页

```text
sources.toml
  -> Source { fetcher: http, auth: none }
  -> HttpFetcher GET url
  -> FetchedPage { html, rendered_with: Http }
  -> CrwContentExtractor extract
  -> ExtractedPage { title, markdown, links }
  -> MarkdownFileStore save
```

### 9.2 Cookie 登录网页

```text
用户在浏览器登录
  -> 复制 Cookie 到环境变量
  -> P_RAG 读取 sources.toml
  -> HttpFetcher 从环境变量读取 Cookie
  -> 请求时设置 Cookie header
  -> 服务端返回登录后的 HTML
  -> CRW 提取 Markdown
  -> 保存文件
```

### 9.3 Header token 网页

```text
用户设置 DOCS_TOKEN
  -> Headers auth 展开 Bearer ${DOCS_TOKEN}
  -> HttpFetcher 设置 Authorization
  -> 请求私有页面
  -> CRW 提取内容
```

## 10. 错误处理

| 场景 | 处理方式 |
| --- | --- |
| auth 环境变量不存在 | 当前 source 失败，提示缺失的环境变量名 |
| auth 环境变量为空 | 当前 source 失败，提示环境变量为空 |
| HTTP 401/403 | 当前 source 失败，提示认证可能失效 |
| HTTP 3xx 后落到登录页 | 不自动判断，保存前由空内容检测兜底 |
| HTML 为空 | 当前 source 失败，提示检查认证或渲染需求 |
| Markdown 为空 | 当前 source 失败，提示配置 selector 或后续使用 renderer |
| selector/xpath 无匹配 | 当前 source 失败，提示选择器无匹配 |
| 单个 source 失败 | 记录错误并继续后续 source |

`CrawlReport` 保持当前成功数、失败数、错误列表的基本形态。

## 11. 测试策略

单元测试：

- `AuthConfig::Cookie` 缺失环境变量时返回配置错误。
- `AuthConfig::Headers` 能正确展开 `${ENV_NAME}`。
- 敏感 Header 的日志脱敏函数不会输出完整值。
- `Source` 只包含 `name` 和 `url` 时能使用默认 fetcher/extractor/auth。
- `sanitize_filename` 和 `sanitize_dir_name` 保持当前行为。

Fetcher 测试：

- 使用本地 mock HTTP 服务验证 `HttpFetcher` 会发送 Cookie。
- 验证 `HttpFetcher` 会发送 Authorization。
- 验证 401/403 会转成可读错误。
- 验证重定向后记录 `final_url`。

Extractor 测试：

- 给定带 `<article>` 的 HTML，`CrwContentExtractor` 能提取 Markdown。
- 给定 selector，只有 selector 匹配区域进入 Markdown。
- 给定空 HTML，返回可读错误。

Service 测试：

- 一个 source 成功、一个 source 失败时，`CrawlReport` 统计正确。
- fetcher 失败时不会调用 extractor/store。
- extractor 失败时不会调用 store。

## 12. 文件结构建议

基础版建议新增或调整：

```text
src/app/crawl_service.rs
  保留 CrawlService 编排逻辑，移除直接 reqwest/crw 调用

src/app/crawl/
  mod.rs
  fetcher.rs        PageFetcher trait、FetchedPage、HttpFetcher
  extractor.rs      ContentExtractor trait、ExtractedPage、CrwContentExtractor
  store.rs          PageStore trait、MarkdownFileStore
  auth.rs           AuthConfig 应用和环境变量展开
```

如果想减少第一版文件数量，也可以先用：

```text
src/app/crawl_service.rs
src/app/crawl_fetcher.rs
src/app/crawl_extractor.rs
src/app/crawl_store.rs
src/app/crawl_auth.rs
```

推荐前者，因为后续 CRW renderer、CRW server、browser profile fetcher 会自然增长。

## 13. 迁移策略

迁移要保证当前公开网页抓取不退化：

1. 先给 `Source` 增加默认字段，保证旧 `sources.toml` 可解析。
2. 抽出 `MarkdownFileStore`，保持保存路径和文件命名不变。
3. 实现 `HttpFetcher`，行为与当前 `scrape_url` 的 HTTP 获取部分一致。
4. 实现 `CrwContentExtractor`，优先使用 `crw_extract::extract`。
5. 改造 `CrawlService` 为编排器。
6. 加入 Cookie/Header auth 测试。
7. 跑现有 crawl 相关测试和 `cargo test`。

## 14. 后续扩展

基础版验证后，优先评估以下方向：

1. **CRW renderer fetcher**：接入 CRW renderer 获取 JS 渲染后的 HTML。
2. **CRW server fetcher**：调用 CRW 的 Firecrawl-compatible API，适合将抓取能力作为独立服务运行。
3. **Browser profile auth**：打开浏览器让用户手动登录一次，后续复用 profile。
4. **登录态健康检查**：检测 401、403、登录页标题或空内容，提示用户更新 Cookie。
5. **原始 HTML sidecar**：保存 `.html` 或 `.json` 便于调试提取失败。

## 15. 决策记录

| 决策 | 选择 | 理由 |
| --- | --- | --- |
| 架构 | trait-based | 让 HTTP、CRW renderer、CRW server、browser profile 可替换 |
| CRW 使用方式 | CRW-first extraction | 当前项目已接入 `crw-extract`，应优先使用其高阶提取管线 |
| 第一版登录支持 | Cookie/Header | 简单、可测试、不需要破解登录流程 |
| 敏感信息存储 | 环境变量 | 避免把 Cookie/token 写入配置文件或仓库 |
| 浏览器登录态 | 后续扩展 | 基础版先验证抓取和提取效果，避免过早引入复杂运行时 |
| 外部 CRW server | 后续扩展 | 不让基础版多一个必需服务依赖 |
