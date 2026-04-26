use crate::app::collection_service::CollectionService;
use crate::cli::args::CollectionCommands;
use crate::infra::error::Result;
use crate::model::config::AppConfig;
use qdrant_client::qdrant::Distance;
use tracing::info;

pub async fn handle(command: CollectionCommands, config: &AppConfig) -> Result<()> {
    let service = CollectionService::new(&config.qdrant)?;

    match command {
        CollectionCommands::Create { name, distance } => {
            let dist = parse_distance(&distance)?;
            let embed = crate::provider::embedding::create_provider(&config.embedding)?;
            let dimension = embed.dimension();
            service.create(&name, dimension, dist).await?;
            info!(
                "文档集 '{}' 创建成功 (dimension={}, distance={})",
                name, dimension, distance
            );
        }
        CollectionCommands::List => {
            let collections = service.list().await?;
            if collections.is_empty() {
                println!("没有文档集");
            } else {
                for c in collections {
                    println!("  - {}", c);
                }
            }
        }
        CollectionCommands::Delete { name } => {
            service.delete(&name).await?;
            info!("文档集 '{}' 已删除", name);
        }
        CollectionCommands::Info { name } => {
            let info = service.info(&name).await?;
            println!("文档集: {}", info.name);
            println!("  向量数: {}", info.vectors_count);
            println!("  状态: {}", info.status);
            println!("  维度: {}", info.dimension);
        }
    }

    Ok(())
}

fn parse_distance(s: &str) -> Result<Distance> {
    match s.to_lowercase().as_str() {
        "cosine" => Ok(Distance::Cosine),
        "euclidean" => Ok(Distance::Euclid),
        "dot" => Ok(Distance::Dot),
        _ => Err(crate::infra::error::AppError::Config(format!(
            "不支持的距离度量: {s}"
        ))),
    }
}
