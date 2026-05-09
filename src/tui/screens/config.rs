use crate::tui::app::{FocusZone, UiState};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    widgets::{Block, Borders, Paragraph},
};

pub fn render_config(frame: &mut Frame<'_>, area: Rect, _state: &UiState) {
    frame.render_widget(
        Paragraph::new("config path:\nsources path:\ncrawl output: data/crawled")
            .block(Block::default().title("Config").borders(Borders::ALL)),
        area,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::UiState;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn test_render_config_screen_smoke() {
        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let state = UiState::default();

        terminal
            .draw(|frame| render_config(frame, frame.area(), &state))
            .unwrap();

        let buffer = terminal.backend().buffer();
        let text = format!("{buffer:?}");
        assert!(text.contains("Config"));
        assert!(text.contains("data/crawled"));
    }
}
