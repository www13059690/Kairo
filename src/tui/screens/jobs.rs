use crate::tui::app::{FocusZone, UiState};
use ratatui::{
    Frame,
    layout::Rect,
    style::Style,
    widgets::{Block, Borders, Paragraph},
};

pub fn render_jobs(frame: &mut Frame<'_>, area: Rect, state: &UiState) {
    let rows = if state.jobs.is_empty() {
        "No jobs in this session".to_string()
    } else {
        state
            .jobs
            .iter()
            .map(|job| {
                format!(
                    "{:?} {} {:?} {}",
                    job.kind, job.target, job.status, job.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    frame.render_widget(
        Paragraph::new(rows).block(Block::default().title("Jobs").borders(Borders::ALL)),
        area,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::{UiJobKind, UiJobStatus, UiState};
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn test_render_jobs_screen_smoke() {
        let backend = TestBackend::new(80, 20);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut state = UiState::default();
        state.add_job(UiJobKind::Crawl, "Rust Blog", UiJobStatus::Ok, "saved");

        terminal
            .draw(|frame| render_jobs(frame, frame.area(), &state))
            .unwrap();

        let buffer = terminal.backend().buffer();
        let text = format!("{buffer:?}");
        assert!(text.contains("Jobs"));
        assert!(text.contains("Rust Blog"));
    }
}
