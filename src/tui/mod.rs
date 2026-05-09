pub mod app;
pub mod events;
pub mod screens;

use crate::cli::args::UiArgs;
use crate::infra::error::Result;
use crate::model::config::AppConfig;
use app::{UiJobKind, UiJobStatus, UiState, UiTab};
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
    args: UiArgs,
    config: &AppConfig,
    config_path: Option<&std::path::Path>,
) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    let mut state = UiState::default();
    let ctx =
        crate::app::ui_facade::UiContext::from_config(config, config_path, args.sources.clone());
    state.sources_path = Some(ctx.sources_path.clone());
    match crate::app::ui_facade::load_sources_file(&ctx.sources_path) {
        Ok(sources) => state.set_sources(sources.sources),
        Err(e) => state.status = e.to_string(),
    }

    let result = loop {
        terminal.draw(|frame| render(frame, &state))?;
        if event::poll(Duration::from_millis(200))? {
            if let Event::Key(key) = event::read()? {
                match events::UiAction::from_key(key) {
                    Some(events::UiAction::Quit) => break Ok(()),
                    Some(events::UiAction::NextTab) => state.next_tab(),
                    Some(events::UiAction::PreviousTab) => state.previous_tab(),
                    Some(events::UiAction::RunSelected) => {
                        if let Some(source) = state.selected_source().cloned() {
                            let result = crate::app::ui_facade::run_crawl_for_ui(
                                config.crawl.clone(),
                                &[source.clone()],
                            )
                            .await;
                            match result {
                                Ok(report) => {
                                    state.add_job(
                                        UiJobKind::Crawl,
                                        source.name,
                                        if report.failed == 0 {
                                            UiJobStatus::Ok
                                        } else {
                                            UiJobStatus::Failed
                                        },
                                        format!(
                                            "{} success, {} failed",
                                            report.success, report.failed
                                        ),
                                    );
                                }
                                Err(e) => {
                                    state.add_job(
                                        UiJobKind::Crawl,
                                        source.name,
                                        UiJobStatus::Failed,
                                        e.to_string(),
                                    );
                                }
                            }
                        } else {
                            state.status = "No source selected".to_string();
                        }
                    }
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
