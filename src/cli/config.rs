use crate::cli::args::ConfigCommands;
use crate::infra::config::load_config;
use crate::infra::error::Result;

pub async fn handle(
    command: ConfigCommands,
    config_path: Option<&std::path::Path>,
) -> Result<()> {
    match command {
        ConfigCommands::Show => {
            let config = load_config(config_path)?;
            println!("{}", toml::to_string_pretty(&config).unwrap_or_default());
        }
    }
    Ok(())
}
