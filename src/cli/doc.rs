use crate::app::doc_service::DocService;
use crate::cli::args::DocCommands;
use crate::infra::error::Result;
use crate::model::config::AppConfig;
use tracing::info;

pub async fn handle(command: DocCommands, config: &AppConfig) -> Result<()> {
    match command {
        DocCommands::Add {
            collection,
            path,
            skip_existing: _,
        } => {
            let service = DocService::new(
                &config.qdrant,
                &config.embedding,
                &config.vision,
                config.parser.clone(),
            )?;
            let chunks = service.add(&collection, &path).await?;
            info!("成功添加 {} 个 chunks 到 '{}'", chunks, collection);
        }
        DocCommands::Remove {
            collection: _,
            doc_id: _,
        } => {
            println!("文档移除功能暂未实现");
        }
        DocCommands::List { collection: _ } => {
            println!("文档列表功能暂未实现");
        }
    }

    Ok(())
}
