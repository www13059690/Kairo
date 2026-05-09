# TUI Focus Highlight Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add FocusZone tracking, styled tab bar, highlighted source list/editor fields, and Up/Down/Tab navigation to the TUI.

**Architecture:** Add a `FocusZone` enum to `UiState` that tracks which UI area has focus. Rendering uses `ratatui::text::Span`/`Line` with `Style` for background-color highlighting. `Tab`/`Shift+Tab` cycles focus zones; `Up`/`Down` navigates within the focused zone.

**Tech Stack:** Rust 2024, ratatui 0.29, crossterm 0.28

---

### Task 1: Add FocusZone enum and focus navigation to UiState

**Files:**
- Modify: `src/tui/app.rs`
- Test: inline tests in `src/tui/app.rs`

- [ ] **Step 1: Add FocusZone enum**

After the `UiTab` enum (line 7), add:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusZone {
    TabBar,
    SourceList,
    DetailPane,
    Editor,
}
```

- [ ] **Step 2: Add focus field to UiState**

In the `UiState` struct, add after `confirm_quit` (line 48):

```rust
    pub focus: FocusZone,
```

In `Default for UiState`, add after `confirm_quit: false` (line 68):

```rust
            focus: FocusZone::TabBar,
```

- [ ] **Step 3: Add focus navigation methods**

In the `impl UiState` block, add these methods after `previous_tab` (after line 89):

```rust
    pub fn focusable_zones(&self) -> Vec<FocusZone> {
        match self.active_tab {
            UiTab::Crawl if self.source_editor.is_some() => {
                vec![FocusZone::TabBar, FocusZone::Editor]
            }
            UiTab::Crawl => {
                vec![FocusZone::TabBar, FocusZone::SourceList, FocusZone::DetailPane]
            }
            _ => vec![FocusZone::TabBar],
        }
    }

    pub fn next_focus(&mut self) {
        let zones = self.focusable_zones();
        if let Some(pos) = zones.iter().position(|z| *z == self.focus) {
            self.focus = zones[(pos + 1) % zones.len()];
        }
    }

    pub fn prev_focus(&mut self) {
        let zones = self.focusable_zones();
        if let Some(pos) = zones.iter().position(|z| *z == self.focus) {
            self.focus = zones[(pos + zones.len() - 1) % zones.len()];
        }
    }

    pub fn move_source_up(&mut self) {
        if let Some(idx) = self.selected_source_index {
            if idx > 0 {
                self.selected_source_index = Some(idx - 1);
            }
        }
    }

    pub fn move_source_down(&mut self) {
        if let Some(idx) = self.selected_source_index {
            if idx + 1 < self.sources.len() {
                self.selected_source_index = Some(idx + 1);
            }
        }
    }
```

Also update `next_tab` and `previous_tab` to reset focus to `TabBar`. Add `self.focus = FocusZone::TabBar;` as the first line in both methods.

- [ ] **Step 4: Add tests**

In the `mod tests` block, add:

```rust
    #[test]
    fn test_focusable_zones_non_crawl() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Documents;
        assert_eq!(state.focusable_zones(), vec![FocusZone::TabBar]);
    }

    #[test]
    fn test_focusable_zones_crawl() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        assert_eq!(
            state.focusable_zones(),
            vec![FocusZone::TabBar, FocusZone::SourceList, FocusZone::DetailPane]
        );
    }

    #[test]
    fn test_focusable_zones_crawl_with_editor() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        state.open_new_source_editor();
        assert_eq!(
            state.focusable_zones(),
            vec![FocusZone::TabBar, FocusZone::Editor]
        );
    }

    #[test]
    fn test_next_focus_wraps() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        state.focus = FocusZone::TabBar;
        state.next_focus();
        assert_eq!(state.focus, FocusZone::SourceList);
        state.next_focus();
        assert_eq!(state.focus, FocusZone::DetailPane);
        state.next_focus();
        assert_eq!(state.focus, FocusZone::TabBar);
    }

    #[test]
    fn test_prev_focus_wraps() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        state.focus = FocusZone::TabBar;
        state.prev_focus();
        assert_eq!(state.focus, FocusZone::DetailPane);
    }

    #[test]
    fn test_next_tab_resets_focus() {
        let mut state = UiState::default();
        state.active_tab = UiTab::Crawl;
        state.focus = FocusZone::SourceList;
        state.next_tab();
        assert_eq!(state.focus, FocusZone::TabBar);
    }

    #[test]
    fn test_move_source_down() {
        let mut state = UiState::default();
        state.set_sources(vec![
            crate::model::config::Source::new("A", "https://a.example"),
            crate::model::config::Source::new("B", "https://b.example"),
        ]);
        assert_eq!(state.selected_source_index, Some(0));
        state.move_source_down();
        assert_eq!(state.selected_source_index, Some(1));
        state.move_source_down();
        assert_eq!(state.selected_source_index, Some(1)); // stays at end
    }

    #[test]
    fn test_move_source_up() {
        let mut state = UiState::default();
        state.set_sources(vec![
            crate::model::config::Source::new("A", "https://a.example"),
            crate::model::config::Source::new("B", "https://b.example"),
        ]);
        state.selected_source_index = Some(1);
        state.move_source_up();
        assert_eq!(state.selected_source_index, Some(0));
        state.move_source_up();
        assert_eq!(state.selected_source_index, Some(0)); // stays at start
    }
```

- [ ] **Step 5: Run tests**

Run: `cargo test --lib tui::app -- --nocapture`
Expected: all tests pass (including 8 new ones)

- [ ] **Step 6: Commit**

```bash
git add src/tui/app.rs
git commit -m "feat(tui): add FocusZone enum and focus navigation to UiState"
```

---

### Task 2: Add focus-related UiAction variants and key bindings

**Files:**
- Modify: `src/tui/events.rs`
- Test: inline tests in `src/tui/events.rs`

- [ ] **Step 1: Add new UiAction variants**

In the `UiAction` enum, add after `Save` (line 15):

```rust
    NextFocus,
    PrevFocus,
    MoveUp,
    MoveDown,
```

- [ ] **Step 2: Update from_key**

Replace the `from_key` method body. Add these match arms before `KeyCode::Esc`:

```rust
            KeyCode::Tab => Some(Self::NextFocus),
            KeyCode::BackTab => Some(Self::PrevFocus),
            KeyCode::Up => Some(Self::MoveUp),
            KeyCode::Down => Some(Self::MoveDown),
```

- [ ] **Step 3: Update from_editor_key**

Add `Up`/`Down` to `from_editor_key`. Add these arms before `KeyCode::Esc`:

```rust
            KeyCode::Up => Some(Self::EditorPreviousField),
            KeyCode::Down => Some(Self::EditorNextField),
```

- [ ] **Step 4: Add tests**

In the `mod tests` block, add:

```rust
    #[test]
    fn test_map_tab_to_next_focus() {
        let event = KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::NextFocus));
    }

    #[test]
    fn test_map_backtab_to_prev_focus() {
        let event = KeyEvent::new(KeyCode::BackTab, KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::PrevFocus));
    }

    #[test]
    fn test_map_up_to_move_up() {
        let event = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::MoveUp));
    }

    #[test]
    fn test_map_down_to_move_down() {
        let event = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(UiAction::from_key(event), Some(UiAction::MoveDown));
    }

    #[test]
    fn test_editor_up_maps_to_previous_field() {
        let event = KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(
            UiAction::from_editor_key(event),
            Some(UiAction::EditorPreviousField)
        );
    }

    #[test]
    fn test_editor_down_maps_to_next_field() {
        let event = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        assert_eq!(
            UiAction::from_editor_key(event),
            Some(UiAction::EditorNextField)
        );
    }
```

- [ ] **Step 5: Run tests**

Run: `cargo test --lib tui::events -- --nocapture`
Expected: all tests pass (including 6 new ones)

- [ ] **Step 6: Commit**

```bash
git add src/tui/events.rs
git commit -m "feat(tui): add focus navigation key bindings (Tab/BackTab/Up/Down)"
```

---

### Task 3: Style the tab bar with focus-aware highlighting

**Files:**
- Modify: `src/tui/mod.rs`

- [ ] **Step 1: Add style imports**

At the top of `src/tui/mod.rs`, update the ratatui import block (lines 14-19):

```rust
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};
```

Also add the `FocusZone` import (line 8):

```rust
use app::{FocusZone, UiJobKind, UiJobStatus, UiState, UiTab};
```

- [ ] **Step 2: Replace tab bar rendering**

Replace the `render` function's tab bar rendering (lines 32-36):

```rust
    let tabs = ["Documents", "Crawl", "Jobs", "Config"];
    let tab_names = [UiTab::Documents, UiTab::Crawl, UiTab::Jobs, UiTab::Config];
    let tab_spans: Vec<Span> = tab_names
        .iter()
        .zip(tabs.iter())
        .map(|(tab, name)| {
            let is_active = *tab == state.active_tab;
            let is_focused = state.focus == FocusZone::TabBar;
            let style = if is_active && is_focused {
                Style::new().bg(Color::Cyan).fg(Color::Black).add_modifier(Modifier::BOLD)
            } else if is_active {
                Style::new().bg(Color::DarkGray).fg(Color::White)
            } else {
                Style::new().fg(Color::Gray)
            };
            Span::styled(format!("[{name}] "), style)
        })
        .collect();

    frame.render_widget(
        Paragraph::new(Line::from(tab_spans))
            .block(Block::default().title("Kairo").borders(Borders::ALL)),
        chunks[0],
    );
```

- [ ] **Step 3: Verify it compiles**

Run: `cargo check`
Expected: compiles successfully

- [ ] **Step 4: Commit**

```bash
git add src/tui/mod.rs
git commit -m "feat(tui): style tab bar with focus-aware highlighting"
```

---

### Task 4: Style crawl source list with focus-aware highlighting

**Files:**
- Modify: `src/tui/screens/crawl.rs`

- [ ] **Step 1: Add style imports**

At the top of `src/tui/screens/crawl.rs`, update imports:

```rust
use crate::tui::app::{FocusZone, UiState};
use crate::tui::screens::source_editor::EditorField;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};
```

- [ ] **Step 2: Replace source list rendering with styled lines**

Replace the source list block (lines 14-36) with:

```rust
    let source_focus = state.focus == FocusZone::SourceList;
    let source_lines: Vec<Line> = if state.sources.is_empty() {
        vec![Line::from("no sources loaded")]
    } else {
        state
            .sources
            .iter()
            .enumerate()
            .map(|(idx, source)| {
                let is_selected = Some(idx) == state.selected_source_index;
                let text = format!(
                    " {:<24} {:<10} {:?}",
                    source.name,
                    auth_label(&source.auth),
                    source.fetcher
                );
                let style = if is_selected && source_focus {
                    Style::new().bg(Color::Cyan).fg(Color::Black).add_modifier(Modifier::BOLD)
                } else if is_selected {
                    Style::new().bg(Color::DarkGray).fg(Color::White)
                } else {
                    Style::new().fg(Color::Gray)
                };
                Line::from(Span::styled(text, style))
            })
            .collect()
    };
```

- [ ] **Step 3: Replace source block rendering with focus-aware border**

Replace the source block render call (lines 50-53) with:

```rust
    let source_border_style = if source_focus {
        Style::new().fg(Color::Cyan)
    } else {
        Style::default()
    };
    let source_border_type = if source_focus {
        BorderType::Thick
    } else {
        BorderType::Plain
    };
    frame.render_widget(
        Paragraph::new(source_lines).block(
            Block::default()
                .title("Sources")
                .borders(Borders::ALL)
                .border_type(source_border_type)
                .border_style(source_border_style),
        ),
        chunks[0],
    );
```

- [ ] **Step 4: Add focus-aware border to details/editor block**

Update the details rendering (lines 111-114). The detail pane gets a focus-aware border when it's focused. Replace:

```rust
    frame.render_widget(
        Paragraph::new(details).block(Block::default().title("Details").borders(Borders::ALL)),
        chunks[1],
    );
```

with:

```rust
    let detail_focus = state.focus == FocusZone::DetailPane;
    let detail_border_style = if detail_focus {
        Style::new().fg(Color::Cyan)
    } else {
        Style::default()
    };
    let detail_border_type = if detail_focus {
        BorderType::Thick
    } else {
        BorderType::Plain
    };
    frame.render_widget(
        Paragraph::new(details).block(
            Block::default()
                .title("Details")
                .borders(Borders::ALL)
                .border_type(detail_border_type)
                .border_style(detail_border_style),
        ),
        chunks[1],
    );
```

- [ ] **Step 5: Verify it compiles**

Run: `cargo check`
Expected: compiles successfully

- [ ] **Step 6: Commit**

```bash
git add src/tui/screens/crawl.rs
git commit -m "feat(tui): style source list with focus-aware highlighting"
```

---

### Task 5: Style source editor fields with focus-aware highlighting

**Files:**
- Modify: `src/tui/screens/crawl.rs`

- [ ] **Step 1: Replace editor rendering with styled lines**

Replace the editor rendering block (lines 54-109) with:

```rust
    if let Some(editor) = &state.source_editor {
        let editor_focus = state.focus == FocusZone::Editor;
        let field_style = |is_active: bool| {
            if is_active && editor_focus {
                Style::new().bg(Color::Cyan).fg(Color::Black).add_modifier(Modifier::BOLD)
            } else if is_active {
                Style::new().bg(Color::DarkGray).fg(Color::White)
            } else {
                Style::new().fg(Color::Gray)
            }
        };
        let fields = [
            ("name", &editor.name, EditorField::Name),
            ("url", &editor.url, EditorField::Url),
            ("cookie env", &editor.cookie_env, EditorField::CookieEnv),
            ("selector", &editor.selector, EditorField::Selector),
            ("xpath", &editor.xpath, EditorField::XPath),
            ("include_tags", &editor.include_tags, EditorField::IncludeTags),
            ("exclude_tags", &editor.exclude_tags, EditorField::ExcludeTags),
        ];
        let lines: Vec<Line> = fields
            .iter()
            .map(|(label, value, field)| {
                let is_active = editor.active_field == *field;
                Line::from(Span::styled(
                    format!("{label}: {value}"),
                    field_style(is_active),
                ))
            })
            .chain(std::iter::once(Line::from(Span::styled(
                format!("auth: {:?}", editor.auth_kind),
                Style::new().fg(Color::Gray),
            ))))
            .chain(std::iter::once(Line::from(Span::styled(
                "Enter=apply  Up/Down=field  Esc=cancel",
                Style::new().fg(Color::DarkGray),
            ))))
            .collect();
        let border_style = if editor_focus {
            Style::new().fg(Color::Cyan)
        } else {
            Style::default()
        };
        let border_type = if editor_focus {
            BorderType::Thick
        } else {
            BorderType::Plain
        };
        frame.render_widget(
            Paragraph::new(lines).block(
                Block::default()
                    .title("Source Editor")
                    .borders(Borders::ALL)
                    .border_type(border_type)
                    .border_style(border_style),
            ),
            chunks[1],
        );
        return;
    }
```

- [ ] **Step 2: Verify it compiles**

Run: `cargo check`
Expected: compiles successfully

- [ ] **Step 3: Commit**

```bash
git add src/tui/screens/crawl.rs
git commit -m "feat(tui): style editor fields with focus-aware highlighting"
```

---

### Task 6: Wire focus actions into the event loop

**Files:**
- Modify: `src/tui/mod.rs`

- [ ] **Step 1: Add focus action handling to normal mode**

In the event loop (the `match events::UiAction::from_key(key)` block), add these arms. Insert them after the `PreviousTab` arm (line 124):

```rust
                    Some(events::UiAction::NextFocus) => state.next_focus(),
                    Some(events::UiAction::PrevFocus) => state.prev_focus(),
                    Some(events::UiAction::MoveUp) => match state.focus {
                        FocusZone::SourceList => state.move_source_up(),
                        _ => {}
                    },
                    Some(events::UiAction::MoveDown) => match state.focus {
                        FocusZone::SourceList => state.move_source_down(),
                        _ => {}
                    },
```

- [ ] **Step 2: Update NewSource and Edit to set focus to Editor**

In the `NewSource` arm (around line 161), add `state.focus = FocusZone::Editor;` after `state.open_new_source_editor();`:

```rust
                    Some(events::UiAction::NewSource) => {
                        state.selected_source_index = None;
                        state.open_new_source_editor();
                        state.focus = FocusZone::Editor;
                    }
```

In the `Edit` arm (around line 165), add focus change:

```rust
                    Some(events::UiAction::Edit) => {
                        state.open_selected_source_editor();
                        if state.source_editor.is_some() {
                            state.focus = FocusZone::Editor;
                        }
                    }
```

- [ ] **Step 3: Update Cancel to reset focus to SourceList**

In the `Cancel` arm (around line 218), update to:

```rust
                    Some(events::UiAction::Cancel) => {
                        state.confirm_quit = false;
                        if state.source_editor.is_some() {
                            state.close_source_editor();
                            state.focus = FocusZone::SourceList;
                        }
                    }
```

- [ ] **Step 4: Update editor cancel to reset focus**

In the editor key handling, the `Cancel` arm (around line 77) should also reset focus:

```rust
                        Some(events::UiAction::Cancel) => {
                            state.close_source_editor();
                            state.focus = FocusZone::SourceList;
                        }
```

- [ ] **Step 5: Update Enter in SourceList to open editor**

Add an `Enter` key mapping to `from_key` in `events.rs`. Add this arm before `KeyCode::Tab`:

```rust
            KeyCode::Enter => Some(Self::Edit),
```

- [ ] **Step 6: Verify it compiles**

Run: `cargo check`
Expected: compiles successfully

- [ ] **Step 7: Commit**

```bash
git add src/tui/mod.rs src/tui/events.rs
git commit -m "feat(tui): wire focus actions into event loop"
```

---

### Task 7: Add focus-aware borders to Documents, Jobs, Config screens

**Files:**
- Modify: `src/tui/screens/documents.rs`
- Modify: `src/tui/screens/jobs.rs`
- Modify: `src/tui/screens/config.rs`

- [ ] **Step 1: Update documents.rs imports**

Replace imports in `src/tui/screens/documents.rs`:

```rust
use crate::tui::app::{FocusZone, UiState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    widgets::{Block, Borders, Paragraph},
};
```

Note: Documents doesn't have focusable sub-zones yet (focus stays on TabBar when on this screen), so no border style changes needed now. The import change prepares for future focus zones.

- [ ] **Step 2: Update jobs.rs imports**

Replace imports in `src/tui/screens/jobs.rs`:

```rust
use crate::tui::app::{FocusZone, UiState};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    widgets::{Block, Borders, Paragraph},
};
```

- [ ] **Step 3: Update config.rs imports**

Replace imports in `src/tui/screens/config.rs`:

```rust
use crate::tui::app::{FocusZone, UiState};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    widgets::{Block, Borders, Paragraph},
};
```

- [ ] **Step 4: Verify it compiles**

Run: `cargo check`
Expected: compiles successfully

- [ ] **Step 5: Commit**

```bash
git add src/tui/screens/documents.rs src/tui/screens/jobs.rs src/tui/screens/config.rs
git commit -m "chore(tui): prepare screen imports for future focus zones"
```

---

### Task 8: Full verification

- [ ] **Step 1: Run full test suite**

Run: `cargo test 2>&1 | tail -20`
Expected: all tests pass

- [ ] **Step 2: Manual TUI verification**

Run: `cargo run -- ui`
Verify:
1. Tab bar: active tab is highlighted with Cyan background, inactive tabs are Gray
2. Tab → tab bar gets focus (Thick border), Tab again → SourceList focus, Tab again → DetailPane focus
3. Up/Down in SourceList moves the Cyan highlight between sources
4. `n` opens editor with focus on Editor, fields highlighted
5. Up/Down in Editor cycles active field with highlighting
6. `Esc` closes editor, focus returns to SourceList
7. Shift+Tab cycles focus backward
8. Non-Crawl tabs: Tab/Shift+Tab stays on TabBar, Up/Down does nothing

- [ ] **Step 3: Commit any fixes**

If manual testing reveals issues, fix and commit.
