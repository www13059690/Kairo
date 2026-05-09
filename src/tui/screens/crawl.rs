use crate::tui::app::UiState;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Block, Borders, Paragraph},
};

pub fn render_crawl(frame: &mut Frame<'_>, area: Rect, state: &UiState) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);
    let source_rows = if state.sources.is_empty() {
        "no sources loaded".to_string()
    } else {
        state
            .sources
            .iter()
            .enumerate()
            .map(|(idx, source)| {
                let prefix = if Some(idx) == state.selected_source_index {
                    ">"
                } else {
                    " "
                };
                format!(
                    "{prefix} {:<24} {:<10} {:?}",
                    source.name,
                    auth_label(&source.auth),
                    source.fetcher
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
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

    frame.render_widget(
        Paragraph::new(source_rows).block(Block::default().title("Sources").borders(Borders::ALL)),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new(details).block(Block::default().title("Details").borders(Borders::ALL)),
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
