use kairo::cli::args::{Cli, Commands};
use kairo::infra::config::load_config;
use clap::Parser;

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    kairo::cli::logging::init_tracing(&cli.command, cli.verbose);

    // Auto-init default config dir (skip if custom path specified)
    if cli.config.is_none() {
        if let Err(e) = kairo::infra::config::ensure_initialized() {
            eprintln!("初始化配置目录失败: {}", e);
        }
    }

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
        Commands::Collection { command } => kairo::cli::collection::handle(command, &config).await,
        Commands::Doc { command } => kairo::cli::doc::handle(command, &config).await,
        Commands::Ask(args) => kairo::cli::ask::handle(args, &config).await,
        Commands::Config { command } => {
            kairo::cli::config::handle(command, cli.config.as_deref()).await
        }
        Commands::Debug { command, out_dir } => {
            kairo::cli::debug::handle(command, &config, out_dir).await
        }
        Commands::Data {
            collection,
            command,
        } => kairo::cli::data::handle(&collection, command, &config).await,
        Commands::Search(args) => kairo::cli::search::handle(args, &config).await,
        Commands::Crawl(args) => {
            kairo::cli::crawl::handle(args, &config, cli.config.as_deref()).await
        }
        Commands::Ui(args) => kairo::cli::ui::handle(args, &config, cli.config.as_deref()).await,
    };

    if let Err(e) = result {
        eprintln!("错误: {}", e);
        std::process::exit(1);
    }
}
