pub mod app;
pub mod screens;

use crate::cli::args::UiArgs;
use crate::infra::error::Result;
use crate::model::config::AppConfig;
use app::{UiState, UiTab};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    widgets::{Block, Borders, Paragraph},
};

#[allow(dead_code)]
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
    println!("P_RAG TUI skeleton");
    Ok(())
}
