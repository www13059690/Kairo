pub mod app;
pub mod events;
pub mod screens;

use crate::cli::args::UiArgs;
use crate::infra::error::Result;
use crate::model::config::AppConfig;
use app::{FocusZone, UiJobKind, UiJobStatus, UiState, UiTab};
use crossterm::{
    event::{self, Event},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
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

    let tabs = ["Documents", "Crawl", "Jobs", "Config"];
    let tab_names = [UiTab::Documents, UiTab::Crawl, UiTab::Jobs, UiTab::Config];
    let tab_spans: Vec<Span> = tab_names
        .iter()
        .zip(tabs.iter())
        .map(|(tab, name)| {
            let is_active = *tab == state.active_tab;
            let is_focused = state.focus == FocusZone::TabBar;
            let style = if is_active && is_focused {
                Style::new().bg(Color::Cyan).fg(Color::Black).add_modifier(Modifier::BOLD)
            } else if is_active {
                Style::new().bg(Color::DarkGray).fg(Color::White)
            } else {
                Style::new().fg(Color::Gray)
            };
            Span::styled(format!("[{name}] "), style)
        })
        .collect();

    frame.render_widget(
        Paragraph::new(Line::from(tab_spans))
            .block(Block::default().title("Kairo").borders(Borders::ALL)),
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
    match crate::app::ui_facade::list_collections_for_ui(config).await {
        Ok(collections) => state.set_collections(collections),
        Err(e) => state.status = e.to_string(),
    }

    let result = loop {
        terminal.draw(|frame| render(frame, &state))?;
        if event::poll(Duration::from_millis(200))? {
            if let Event::Key(key) = event::read()? {
                if state.source_editor.is_some() {
                    match events::UiAction::from_editor_key(key) {
                        Some(events::UiAction::Cancel) => {
                            state.close_source_editor();
                            state.focus = FocusZone::SourceList;
                        }
                        Some(events::UiAction::EditorNextField) => {
                            state.source_editor.as_mut().unwrap().next_field();
                        }
                        Some(events::UiAction::EditorPreviousField) => {
                            state.source_editor.as_mut().unwrap().previous_field();
                        }
                        Some(events::UiAction::EditorBackspace) => {
                            state.source_editor.as_mut().unwrap().handle_backspace();
                        }
                        Some(events::UiAction::EditorChar(ch)) => {
                            state.source_editor.as_mut().unwrap().handle_text_input(ch);
                        }
                        Some(events::UiAction::EditorSubmit) => {
                            let source = state.source_editor.as_ref().unwrap().to_source();
                            match source {
                                Ok(source) => {
                                    if state.selected_source_index.is_some() {
                                        state.replace_selected_source(source);
                                    } else {
                                        state.add_source(source);
                                    }
                                    state.close_source_editor();
                                    state.status =
                                        "Source updated; press s to save sources.toml".to_string();
                                }
                                Err(e) => state.status = e.to_string(),
                            }
                        }
                        _ => {}
                    }
                    continue;
                }

                match events::UiAction::from_key(key) {
                    Some(events::UiAction::Quit) => {
                        if state.needs_quit_confirmation() {
                            state.confirm_quit = true;
                            state.status = "Unsaved sources. Press q again to quit without saving."
                                .to_string();
                        } else {
                            break Ok(());
                        }
                    }
                    Some(events::UiAction::NextTab) => state.next_tab(),
                    Some(events::UiAction::PreviousTab) => state.previous_tab(),
                    Some(events::UiAction::NextFocus) => state.next_focus(),
                    Some(events::UiAction::PrevFocus) => state.prev_focus(),
                    Some(events::UiAction::MoveUp) => match state.focus {
                        FocusZone::SourceList => state.move_source_up(),
                        _ => {}
                    },
                    Some(events::UiAction::MoveDown) => match state.focus {
                        FocusZone::SourceList => state.move_source_down(),
                        _ => {}
                    },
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
                    Some(events::UiAction::NewSource) => {
                        state.selected_source_index = None;
                        state.open_new_source_editor();
                        state.focus = FocusZone::Editor;
                    }
                    Some(events::UiAction::Edit) => {
                        state.open_selected_source_editor();
                        if state.source_editor.is_some() {
                            state.focus = FocusZone::Editor;
                        }
                    }
                    Some(events::UiAction::Delete) => {
                        if let Some(source) = state.delete_selected_source() {
                            state.status = format!("Deleted source {}", source.name);
                        }
                    }
                    Some(events::UiAction::Save) => {
                        if let Some(path) = state.sources_path.clone() {
                            match crate::app::ui_facade::save_sources_file(&path, &state.sources) {
                                Ok(()) => {
                                    state.dirty_sources = false;
                                    state.status = format!("Saved {}", path.display());
                                }
                                Err(e) => state.status = e.to_string(),
                            }
                        } else {
                            state.status = "No sources path configured".to_string();
                        }
                    }
                    Some(events::UiAction::ImportPath) => {
                        if let Some(collection) =
                            state.selected_collection().map(ToString::to_string)
                        {
                            let path = std::path::PathBuf::from(&state.import_path);
                            match crate::app::ui_facade::import_documents_for_ui(
                                config,
                                &collection,
                                &path,
                                state.skip_existing,
                            )
                            .await
                            {
                                Ok(summary) => {
                                    state.add_job(
                                        UiJobKind::Import,
                                        collection,
                                        UiJobStatus::Ok,
                                        format!("{} chunks imported", summary.chunks),
                                    );
                                }
                                Err(e) => {
                                    state.add_job(
                                        UiJobKind::Import,
                                        collection,
                                        UiJobStatus::Failed,
                                        e.to_string(),
                                    );
                                }
                            }
                        } else {
                            state.status = "No collection selected".to_string();
                        }
                    }
                    Some(events::UiAction::Cancel) => {
                        state.confirm_quit = false;
                        if state.source_editor.is_some() {
                            state.close_source_editor();
                            state.focus = FocusZone::SourceList;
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
