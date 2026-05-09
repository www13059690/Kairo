pub mod app;
pub mod events;
pub mod screens;

use crate::cli::args::UiArgs;
use crate::infra::error::Result;
use crate::model::config::AppConfig;
use app::{UiState, UiTab};
use crossterm::{
    event::{self, Event},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    widgets::{Block, Borders, Paragraph},
};
use std::{io, time::Duration};

fn render(frame: &mut Frame<'_>, state: &UiState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(1),
            Constraint::Length(2),
        ])
        .split(frame.area());

    frame.render_widget(
        Paragraph::new("[Documents] [Crawl] [Jobs] [Config]")
            .block(Block::default().title("P_RAG UI").borders(Borders::ALL)),
        chunks[0],
    );

    match state.active_tab {
        UiTab::Documents => screens::documents::render_documents(frame, chunks[1], state),
        UiTab::Crawl => screens::crawl::render_crawl(frame, chunks[1], state),
        UiTab::Jobs => screens::jobs::render_jobs(frame, chunks[1], state),
        UiTab::Config => screens::config::render_config(frame, chunks[1], state),
    }

    frame.render_widget(Paragraph::new(state.status.as_str()), chunks[2]);
}

pub async fn run(
    _args: UiArgs,
    _config: &AppConfig,
    _config_path: Option<&std::path::Path>,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let mut state = UiState::default();

    let result = loop {
        terminal.draw(|frame| render(frame, &state))?;
        if event::poll(Duration::from_millis(200))? {
            if let Event::Key(key) = event::read()? {
                match events::UiAction::from_key(key) {
                    Some(events::UiAction::Quit) => break Ok(()),
                    Some(events::UiAction::NextTab) => state.next_tab(),
                    Some(events::UiAction::PreviousTab) => state.previous_tab(),
                    Some(action) => state.status = format!("{action:?} pending"),
                    None => {}
                }
            }
        }
    };

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    result
}
