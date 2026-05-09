use crate::cli::args::Commands;
use std::{fs::OpenOptions, io, path::Path, path::PathBuf, sync::Mutex};
use tracing::Level;
use tracing_subscriber::fmt::writer::BoxMakeWriter;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogDestination {
    Terminal,
    File(PathBuf),
}

pub fn init_tracing(command: &Commands, verbose: bool) {
    let destination = log_destination_for_command(command);
    let use_ansi = matches!(destination, LogDestination::Terminal);
    let writer = make_writer(destination);
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(log_level(verbose))
        .with_ansi(use_ansi)
        .with_writer(writer)
        .finish();
    let _ = tracing::subscriber::set_global_default(subscriber);
}

pub fn log_destination_for_command(command: &Commands) -> LogDestination {
    match command {
        Commands::Ui(_) => LogDestination::File(crate::infra::config::data_dir().join("tui.log")),
        _ => LogDestination::Terminal,
    }
}

fn log_level(verbose: bool) -> Level {
    if verbose { Level::DEBUG } else { Level::INFO }
}

fn make_writer(destination: LogDestination) -> BoxMakeWriter {
    match destination {
        LogDestination::Terminal => BoxMakeWriter::new(std::io::stderr),
        LogDestination::File(path) => match open_log_file(&path) {
            Ok(file) => BoxMakeWriter::new(Mutex::new(file)),
            Err(_) => BoxMakeWriter::new(std::io::sink),
        },
    }
}

fn open_log_file(path: &Path) -> io::Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::args::Cli;
    use clap::Parser;

    #[test]
    fn test_ui_command_uses_file_log_destination() {
        let cli = Cli::parse_from(["qdrant-cli", "ui"]);

        assert_eq!(
            log_destination_for_command(&cli.command),
            LogDestination::File(crate::infra::config::data_dir().join("tui.log"))
        );
    }

    #[test]
    fn test_non_ui_command_uses_terminal_log_destination() {
        let cli = Cli::parse_from(["qdrant-cli", "collection", "list"]);

        assert_eq!(
            log_destination_for_command(&cli.command),
            LogDestination::Terminal
        );
    }

    #[test]
    fn test_open_log_file_creates_parent_directory() {
        let dir = std::env::temp_dir().join("p_rag_tui_log_test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("nested").join("tui.log");

        let _file = open_log_file(&path).unwrap();

        assert!(path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
