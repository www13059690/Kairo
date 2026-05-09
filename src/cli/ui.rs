use crate::cli::args::UiArgs;
#[cfg(not(feature = "tui-support"))]
use crate::infra::error::AppError;
use crate::infra::error::Result;
use crate::model::config::AppConfig;

pub async fn handle(
    args: UiArgs,
    config: &AppConfig,
    config_path: Option<&std::path::Path>,
) -> Result<()> {
    #[cfg(not(feature = "tui-support"))]
    {
        let _ = (args, config, config_path);
        return Err(AppError::Config(
            "ui 功能未启用，请使用 tui-support feature 编译".to_string(),
        ));
    }

    #[cfg(feature = "tui-support")]
    {
        crate::tui::run(args, config, config_path).await
    }
}
