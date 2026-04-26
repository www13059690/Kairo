use clap::Parser;
use qdrant_cli::cli::args::{Cli, Commands};
use qdrant_cli::infra::config::load_config;
use tracing::Level;

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    // Initialize tracing
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(if cli.verbose {
            Level::DEBUG
        } else {
            Level::INFO
        })
        .finish();
    let _ = tracing::subscriber::set_global_default(subscriber);

    // Load configuration
    let config = match load_config(cli.config.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("配置加载失败: {}", e);
            std::process::exit(1);
        }
    };

    // Dispatch commands
    let result = match cli.command {
        Commands::Collection { command } => {
            qdrant_cli::cli::collection::handle(command, &config).await
        }
        Commands::Doc { command } => {
            qdrant_cli::cli::doc::handle(command, &config).await
        }
        Commands::Ask(args) => {
            qdrant_cli::cli::ask::handle(args, &config).await
        }
        Commands::Config { command } => {
            qdrant_cli::cli::config::handle(command, cli.config.as_deref()).await
        }
    };

    if let Err(e) = result {
        eprintln!("错误: {}", e);
        std::process::exit(1);
    }
}
