use crate::cli::args::SearchArgs;
use crate::infra::error::{AppError, Result};
use crate::model::config::AppConfig;
use crate::store::client::StoreClient;
use crate::store::vector::VectorOps;

pub async fn handle(args: SearchArgs, config: &AppConfig) -> Result<()> {
    let provider = crate::provider::embedding::create_provider(&config.embedding)?;
    let client = StoreClient::new(&config.qdrant)?;

    let query_embeddings = provider.embed(&[&args.query]).await?;
    let query_vector = query_embeddings
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Embed("No embedding returned".into()))?;

    let vector_ops = VectorOps::new(&client);
    let results = vector_ops
        .search(&args.collection, query_vector, args.top_k)
        .await?;

    if results.is_empty() {
        println!("未找到相关结果。");
        return Ok(());
    }

    if args.json {
        println!("{}", serde_json::to_string_pretty(&results)?);
    } else {
        for (i, r) in results.iter().enumerate() {
            let doc_short = if r.doc_id.len() > 8 {
                &r.doc_id[..8]
            } else {
                &r.doc_id
            };
            let text_preview: String = r.text.chars().take(200).collect();
            println!(
                "[{}] score: {:.3} | {} | doc: {}",
                i + 1,
                r.score,
                r.file_name,
                doc_short
            );
            println!("    {}", text_preview);
            println!();
        }
    }

    Ok(())
}
