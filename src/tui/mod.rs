pub mod app;
pub mod screens;

use crate::cli::args::UiArgs;
use crate::infra::error::Result;
use crate::model::config::AppConfig;

pub async fn run(
    _args: UiArgs,
    _config: &AppConfig,
    _config_path: Option<&std::path::Path>,
) -> Result<()> {
    println!("P_RAG TUI skeleton");
    Ok(())
}
