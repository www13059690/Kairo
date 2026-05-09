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
            skip_existing,
        } => {
            let service = DocService::new(
                &config.qdrant,
                &config.embedding,
                &config.vision,
                config.parser.clone(),
            )?;
            let summary = service
                .add_with_summary(&collection, &path, skip_existing)
                .await?;
            info!("成功添加 {} 个 chunks 到 '{}'", summary.chunks, collection);
        }
        DocCommands::Remove { collection, doc_id } => {
            let service = DocService::new(
                &config.qdrant,
                &config.embedding,
                &config.vision,
                config.parser.clone(),
            )?;
            let deleted = service.remove_document(&collection, &doc_id).await?;
            println!("已删除 {} 个 chunks (doc_id={})", deleted, doc_id);
        }
        DocCommands::List { collection } => {
            let service = DocService::new(
                &config.qdrant,
                &config.embedding,
                &config.vision,
                config.parser.clone(),
            )?;
            let docs = service.list_documents(&collection, 100).await?;
            if docs.is_empty() {
                println!("没有文档");
            } else {
                println!(
                    "{:<38}  {:<24}  {:>6}  {}",
                    "DOC_ID", "FILE", "CHUNKS", "SOURCE"
                );
                for doc in docs {
                    println!(
                        "{:<38}  {:<24}  {:>6}  {}",
                        doc.doc_id, doc.file_name, doc.chunks, doc.source_path
                    );
                }
            }
        }
    }

    Ok(())
}
