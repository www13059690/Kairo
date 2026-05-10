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
            let mut info = format!(
                "name: {}\nurl: {}\nauth: {}\nfetcher: {:?}\ncrawl_mode: {:?}",
                source.name,
                source.url,
                auth_label(&source.auth),
                source.fetcher,
                source.crawl_mode,
            );
            if source.crawl_mode == crate::model::config::CrawlMode::Listing {
                info.push_str(&format!(
                    "\nlink_selector: {}\ninterests: {}\nmax_links: {}",
                    source.link_selector.as_deref().unwrap_or("(none)"),
                    source.interests.join(", "),
                    source.max_links,
                ));
            }
            info.push_str("\n[Run Selected] [Edit] [New]");
            info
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
        let mut fields = vec![
            ("name", &editor.name, EditorField::Name),
            ("url", &editor.url, EditorField::Url),
            ("crawl_mode", &editor.crawl_mode, EditorField::CrawlMode),
            ("cookie env", &editor.cookie_env, EditorField::CookieEnv),
            ("selector", &editor.selector, EditorField::Selector),
            ("xpath", &editor.xpath, EditorField::XPath),
            ("include_tags", &editor.include_tags, EditorField::IncludeTags),
            ("exclude_tags", &editor.exclude_tags, EditorField::ExcludeTags),
        ];
        // Show listing-specific fields only in listing mode
        if editor.crawl_mode == "listing" {
            fields.push(("link_selector", &editor.link_selector, EditorField::LinkSelector));
            fields.push(("interests", &editor.interests, EditorField::Interests));
            fields.push(("max_links", &editor.max_links, EditorField::MaxLinks));
        }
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

    #[test]
    fn test_render_crawl_screen_with_listing_source() {
        let backend = TestBackend::new(80, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut state = UiState::default();
        let mut source = crate::model::config::Source::new("V2EX", "https://v2ex.com");
        source.crawl_mode = crate::model::config::CrawlMode::Listing;
        source.link_selector = Some("a.topic-link".to_string());
        source.interests = vec!["Rust".to_string()];
        state.set_sources(vec![source]);

        terminal
            .draw(|frame| render_crawl(frame, frame.area(), &state))
            .unwrap();

        let buffer = terminal.backend().buffer();
        let text = format!("{buffer:?}");
        assert!(text.contains("V2EX"));
        assert!(text.contains("Listing"));
    }
}
