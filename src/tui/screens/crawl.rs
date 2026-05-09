use crate::tui::app::{FocusZone, UiState};
use crate::tui::screens::source_editor::EditorField;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

pub fn render_crawl(frame: &mut Frame<'_>, area: Rect, state: &UiState) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);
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
    let details = state
        .selected_source()
        .map(|source| {
            format!(
                "name: {}\nurl: {}\nauth: {}\nfetcher: {:?}\n[Run Selected] [Edit] [New]",
                source.name,
                source.url,
                auth_label(&source.auth),
                source.fetcher
            )
        })
        .unwrap_or_else(|| "name:\nurl:\nauth:\n[Run Selected] [Edit] [New]".to_string());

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
    if let Some(editor) = &state.source_editor {
        let content = format!(
            "{name_prefix}name: {}\n{url_prefix}url: {}\n{cookie_prefix}cookie env: {}\n{selector_prefix}selector: {}\n{xpath_prefix}xpath: {}\n{include_prefix}include_tags: {}\n{exclude_prefix}exclude_tags: {}\nauth: {:?}\nEnter=apply  Tab=next field  Esc=cancel",
            editor.name,
            editor.url,
            editor.cookie_env,
            editor.selector,
            editor.xpath,
            editor.include_tags,
            editor.exclude_tags,
            editor.auth_kind,
            name_prefix = if editor.active_field == EditorField::Name {
                "> "
            } else {
                "  "
            },
            url_prefix = if editor.active_field == EditorField::Url {
                "> "
            } else {
                "  "
            },
            cookie_prefix = if editor.active_field == EditorField::CookieEnv {
                "> "
            } else {
                "  "
            },
            selector_prefix = if editor.active_field == EditorField::Selector {
                "> "
            } else {
                "  "
            },
            xpath_prefix = if editor.active_field == EditorField::XPath {
                "> "
            } else {
                "  "
            },
            include_prefix = if editor.active_field == EditorField::IncludeTags {
                "> "
            } else {
                "  "
            },
            exclude_prefix = if editor.active_field == EditorField::ExcludeTags {
                "> "
            } else {
                "  "
            },
        );
        frame.render_widget(
            Paragraph::new(content).block(
                Block::default()
                    .title("Source Editor")
                    .borders(Borders::ALL),
            ),
            chunks[1],
        );
        return;
    }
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
}

fn auth_label(auth: &crate::model::config::AuthConfig) -> &'static str {
    match auth {
        crate::model::config::AuthConfig::None => "none",
        crate::model::config::AuthConfig::Cookie { .. } => "cookie",
        crate::model::config::AuthConfig::Headers { .. } => "headers",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::UiState;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn test_render_crawl_screen_smoke() {
        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let state = UiState::default();

        terminal
            .draw(|frame| render_crawl(frame, frame.area(), &state))
            .unwrap();

        let buffer = terminal.backend().buffer();
        let text = format!("{buffer:?}");
        assert!(text.contains("Sources"));
        assert!(text.contains("no sources"));
    }
}
