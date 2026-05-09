use crate::tui::app::UiState;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Block, Borders, Paragraph},
};

pub fn render_documents(frame: &mut Frame<'_>, area: Rect, _state: &UiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(7),
            Constraint::Min(5),
        ])
        .split(area);

    frame.render_widget(
        Paragraph::new("Collection\n> default")
            .block(Block::default().title("Documents").borders(Borders::ALL)),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new("path: ./data/crawled\nskip existing: yes\n[Import Path]")
            .block(Block::default().title("Import").borders(Borders::ALL)),
        chunks[1],
    );
    frame.render_widget(
        Paragraph::new("No documents loaded").block(
            Block::default()
                .title("Document List")
                .borders(Borders::ALL),
        ),
        chunks[2],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::UiState;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn test_render_documents_screen_smoke() {
        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let state = UiState::default();

        terminal
            .draw(|frame| render_documents(frame, frame.area(), &state))
            .unwrap();

        let buffer = terminal.backend().buffer();
        let text = format!("{buffer:?}");
        assert!(text.contains("Documents"));
        assert!(text.contains("default"));
    }
}
