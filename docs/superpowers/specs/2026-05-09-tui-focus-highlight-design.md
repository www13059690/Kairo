# TUI 焦点高亮设计

> 日期：2026-05-09
> 项目：Kairo
> 范围：为 TUI 界面添加焦点区域追踪和选中项高亮

## 1. 背景

当前 TUI 全部使用无样式 `Paragraph` 渲染，没有任何颜色。标签栏是硬编码字符串 `"[Documents] [Crawl] [Jobs] [Config]"`，不随 `active_tab` 变化。Source 列表用 `">"` 前缀指示选中项，无颜色区分。编辑器字段同理。`Up`/`Down` 方向键未绑定，`selected_source_index` 初始化后无法通过键盘改变。

## 2. 目标

1. 引入 `FocusZone` 枚举追踪当前焦点所在的 UI 区域
2. 选中项使用背景色高亮（`bg: Cyan`），未选中项使用默认前景色
3. 获得焦点的区域边框加粗加色，失去焦点的区域边框变灰
4. 支持 `Tab`/`Shift+Tab` 在焦点区域间循环
5. 支持 `Up`/`Down` 在列表区域移动选中项
6. 为后续 Documents 页面的 collection 列表导航铺路

## 3. FocusZone 枚举

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusZone {
    TabBar,
    SourceList,
    DetailPane,
    Editor,
}
```

`UiState` 新增 `focus: FocusZone` 字段，默认值 `FocusZone::TabBar`。

### 焦点可用区域（动态）

焦点循环只在当前屏幕可用的 zone 之间进行：

| 当前屏幕 | 可用 zones |
|---|---|
| 非 Crawl 标签 | `[TabBar]` |
| Crawl 标签，编辑器关闭 | `[TabBar, SourceList, DetailPane]` |
| Crawl 标签，编辑器打开 | `[TabBar, Editor]` |

`Tab` 键循环到下一个可用 zone，`Shift+Tab` 反向循环。切换标签页时 `focus` 重置为 `TabBar`。

### 焦点切换方法

```rust
impl UiState {
    fn focusable_zones(&self) -> Vec<FocusZone> { ... }
    pub fn next_focus(&mut self) { ... }
    pub fn prev_focus(&mut self) { ... }
}
```

## 4. 视觉样式

### 标签栏

使用 `ratatui::text::{Line, Span}` 渲染，不再使用硬编码字符串。

| 状态 | 样式 |
|---|---|
| 当前标签 + 焦点在 TabBar | `Span::styled("[Documents]", Style::new().bg(Cyan).fg(Black).add_modifier(BOLD))` |
| 当前标签 + 焦点不在 TabBar | `Span::styled("[Documents]", Style::new().bg(DarkGray).fg(White))` |
| 非当前标签 | `Span::styled("[Documents]", Style::new().fg(Gray))` |

### Source 列表

每一行是一个 `Line`，选中行根据焦点状态应用样式。

| 状态 | 样式 |
|---|---|
| 选中行 + 焦点在 SourceList | `Style::new().bg(Cyan).fg(Black)` |
| 选中行 + 焦点不在 SourceList | `Style::new().bg(DarkGray).fg(White)` |
| 未选中行 | `Style::new().fg(Gray)` |

去掉 `">"` 前缀，选中行通过背景色区分。

### 编辑器字段

同 Source 列表的样式规则，活动字段应用背景色。

### 边框

| 状态 | 边框样式 |
|---|---|
| 焦点所在的 Block | `BorderType::Thick` + 边框颜色（如 `Cyan`） |
| 非焦点 Block | `BorderType::Plain` + 默认颜色 |

## 5. 键盘映射

### 普通模式（更新后）

| 键 | 行为 |
|---|---|
| `Left` / `Right` | 切换 tab（焦点自动回到 TabBar） |
| `Up` / `Down` | SourceList 焦点时移动选中 source；Editor 焦点时移动活动字段 |
| `Tab` | 焦点切到下一个 zone |
| `Shift+Tab` | 焦点切到上一个 zone |
| `q` | 退出 |
| `r` | 运行选中 source |
| `a` | 运行全部 |
| `n` | 新建 source（打开编辑器，焦点切到 Editor） |
| `e` | 编辑选中 source（打开编辑器，焦点切到 Editor） |
| `d` | 删除选中 source |
| `s` | 保存 sources |
| `i` | 导入路径 |
| `Enter` | SourceList 焦点时打开编辑选中 source |
| `Esc` | 关闭编辑器（焦点回到 SourceList） |

### 编辑器模式

| 键 | 行为 |
|---|---|
| `Up` / `Down` | 移动活动字段（替代原来的 `Tab`/`BackTab`） |
| `Tab` / `BackTab` | 保留，也可移动字段 |
| `Enter` | 提交当前字段 |
| `Backspace` | 删除字符 |
| `Esc` | 关闭编辑器 |
| 其他字符 | 插入字符 |

## 6. 需要修改的文件

| 文件 | 变更内容 |
|---|---|
| `src/tui/app.rs` | 新增 `FocusZone` 枚举；`UiState` 加 `focus` 字段；新增 `focusable_zones()`、`next_focus()`、`prev_focus()` 方法 |
| `src/tui/events.rs` | `UiAction` 新增 `NextFocus`、`PrevFocus`、`MoveUp`、`MoveDown`；更新 `from_key` 映射；更新 `from_editor_key` |
| `src/tui/mod.rs` | 标签栏渲染改用 styled `Span`；主 Block 边框根据焦点状态变化；处理新的 `UiAction` |
| `src/tui/screens/crawl.rs` | Source 列表改用 styled `Line`；编辑器字段改用 styled `Line`；Block 边框根据焦点变化 |
| `src/tui/screens/documents.rs` | Block 边框根据焦点变化（铺路） |
| `src/tui/screens/jobs.rs` | Block 边框根据焦点变化 |
| `src/tui/screens/config.rs` | Block 边框根据焦点变化 |

## 7. 不变项

- 现有功能键（`r`/`e`/`d`/`n`/`s`/`a`/`i`）的行为逻辑不变
- 其他屏幕的渲染逻辑不变（仅边框样式可能变）
- `UiTab` 枚举不变
- `SourceEditorState` 的字段列表不变
- ratatui 版本不变（0.29）
- crossterm 版本不变（0.28）

## 8. 测试

1. `UiState` 焦点切换：`next_focus()`/`prev_focus()` 在不同屏幕配置下循环正确
2. `UiState` 标签切换后焦点重置为 `TabBar`
3. `Up`/`Down` 在 SourceList 焦点时正确修改 `selected_source_index`（含边界：0 不再减、最大值不再增）
4. `Up`/`Down` 在 Editor 焦点时正确修改 `active_field`
5. `n`/`e` 打开编辑器时焦点切到 `Editor`
6. `Esc` 关闭编辑器时焦点回到 `SourceList`

## 9. 验证

```bash
cargo test --lib tui::app
cargo run -- ui
# 1. Left/Right 切换标签，确认选中标签高亮，其他标签灰色
# 2. Tab 切换焦点区域，确认边框变色
# 3. Crawl 页 Up/Down 移动 source 选中项，确认高亮跟随
# 4. n 打开编辑器，确认焦点切到编辑器，字段高亮
# 5. Esc 关闭编辑器，确认焦点回到 SourceList
# 6. 非 Crawl 标签时 Tab 不进入 SourceList/Editor
```
