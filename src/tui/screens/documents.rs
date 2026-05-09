use crate::tui::app::{FocusZone, UiState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::Style,
    widgets::{Block, Borders, Paragraph},
};

pub fn render_documents(frame: &mut Frame<'_>, area: Rect, state: &UiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(7),
            Constraint::Min(5),
        ])
        .split(area);

    let collections = if state.collections.is_empty() {
        "no collections".to_string()
    } else {
        state
            .collections
            .iter()
            .enumerate()
            .map(|(idx, name)| {
                let prefix = if Some(idx) == state.selected_collection_index {
                    ">"
                } else {
                    " "
                };
                format!("{prefix} {name}")
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let import = format!(
        "path: {}\nskip existing: {}\n[Import Path]",
        state.import_path,
        if state.skip_existing { "yes" } else { "no" }
    );

    frame.render_widget(
        Paragraph::new(collections)
            .block(Block::default().title("Documents").borders(Borders::ALL)),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new(import).block(Block::default().title("Import").borders(Borders::ALL)),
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
        let mut state = UiState::default();
        state.set_collections(vec!["default".to_string()]);

        terminal
            .draw(|frame| render_documents(frame, frame.area(), &state))
            .unwrap();

        let buffer = terminal.backend().buffer();
        let text = format!("{buffer:?}");
        assert!(text.contains("Documents"));
        assert!(text.contains("default"));
    }
}
