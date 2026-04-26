use crate::cli::args::ConfigCommands;
use crate::infra::config::{load_config, save_config};
use crate::infra::error::Result;
use crate::model::config::AppConfig;

pub async fn handle(
    command: ConfigCommands,
    config_path: Option<&std::path::Path>,
) -> Result<()> {
    match command {
        ConfigCommands::Init => {
            let default = AppConfig::default();
            save_config(&default, config_path)?;
            println!("配置文件已初始化");
        }
        ConfigCommands::Show => {
            let config = load_config(config_path)?;
            println!("{}", toml::to_string_pretty(&config).unwrap_or_default());
        }
    }
    Ok(())
}
