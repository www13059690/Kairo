use P_RAG::cli::args::{Cli, Commands};
use P_RAG::infra::config::load_config;
use clap::Parser;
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
        Commands::Collection { command } => P_RAG::cli::collection::handle(command, &config).await,
        Commands::Doc { command } => P_RAG::cli::doc::handle(command, &config).await,
        Commands::Ask(args) => P_RAG::cli::ask::handle(args, &config).await,
        Commands::Config { command } => {
            P_RAG::cli::config::handle(command, cli.config.as_deref()).await
        }
        Commands::Debug { command, out_dir } => {
            P_RAG::cli::debug::handle(command, &config, out_dir).await
        }
        Commands::Data {
            collection,
            command,
        } => P_RAG::cli::data::handle(&collection, command, &config).await,
        Commands::Search(args) => P_RAG::cli::search::handle(args, &config).await,
        Commands::Crawl(args) => {
            P_RAG::cli::crawl::handle(args, &config, cli.config.as_deref()).await
        }
        Commands::Ui(args) => P_RAG::cli::ui::handle(args, &config, cli.config.as_deref()).await,
    };

    if let Err(e) = result {
        eprintln!("错误: {}", e);
        std::process::exit(1);
    }
}
