use crate::app::rag_service;
use crate::cli::args::DebugCommands;
use crate::infra::error::Result;
use crate::model::chat::ChatMessage;
use crate::model::config::AppConfig;
use crate::parser::registry::ParserRegistry;
use crate::store::client::StoreClient;
use crate::store::vector::VectorOps;
use serde::Serialize;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use tokio::fs;

pub async fn handle(command: DebugCommands, config: &AppConfig, out_dir: PathBuf) -> Result<()> {
    match command {
        DebugCommands::Parse { path } => handle_parse(&path, config, &out_dir).await,
        DebugCommands::Embed { path } => handle_embed(&path, config, &out_dir).await,
        DebugCommands::Vision { path } => handle_vision(&path, config, &out_dir).await,
        DebugCommands::Search {
            collection,
            question,
        } => handle_search(&collection, &question, config, &out_dir).await,
        DebugCommands::Prompt {
            collection,
            question,
        } => handle_prompt(&collection, &question, config, &out_dir).await,
        DebugCommands::Chat {
            collection,
            question,
        } => handle_chat(&collection, &question, config, &out_dir).await,
    }
}

/// -------- parse --------

async fn handle_parse(path: &Path, config: &AppConfig, out_dir: &Path) -> Result<()> {
    let registry = ParserRegistry::new();
    let doc = registry.parse_file(path, &config.parser).await?;

    let dir = out_dir.join("parse");
    fs::create_dir_all(&dir).await?;
    let out_path = dir.join(file_stem_json(path));
    write_json(&out_path, &doc).await?;
    println!("-> {}", out_path.display());
    Ok(())
}

/// -------- vision --------

async fn handle_vision(path: &Path, config: &AppConfig, out_dir: &Path) -> Result<()> {
    let provider = crate::provider::vision::create_provider(&config.vision)?;
    let description = provider.describe(path).await?;

    let output = serde_json::json!({
        "image_path": path.to_string_lossy(),
        "description": description,
    });

    let dir = out_dir.join("vision");
    fs::create_dir_all(&dir).await?;
    let out_path = dir.join(file_stem_json(path));
    write_json(&out_path, &output).await?;
    println!("-> {}", out_path.display());
    Ok(())
}

/// -------- embed --------

async fn handle_embed(path: &Path, config: &AppConfig, out_dir: &Path) -> Result<()> {
    let registry = ParserRegistry::new();
    let doc = registry.parse_file(path, &config.parser).await?;

    let texts: Vec<&str> = doc.chunks.iter().map(|c| c.content.as_str()).collect();
    let provider = crate::provider::embedding::create_provider(&config.embedding)?;
    let embeddings = provider.embed(&texts).await?;

    let chunks_with_embeddings: Vec<serde_json::Value> = doc
        .chunks
        .iter()
        .zip(embeddings.iter())
        .map(|(chunk, vec)| {
            serde_json::json!({
                "content": chunk.content,
                "index": chunk.index,
                "embedding": vec,
            })
        })
        .collect();

    let output = serde_json::json!({
        "source_path": doc.metadata.source_path.to_string_lossy(),
        "chunks": chunks_with_embeddings,
    });

    let dir = out_dir.join("embed");
    fs::create_dir_all(&dir).await?;
    let out_path = dir.join(file_stem_json(path));
    write_json(&out_path, &output).await?;
    println!("-> {}", out_path.display());
    Ok(())
}

/// -------- search --------

async fn handle_search(
    collection: &str,
    question: &str,
    config: &AppConfig,
    out_dir: &Path,
) -> Result<()> {
    let client = StoreClient::new(&config.qdrant)?;
    let provider = crate::provider::embedding::create_provider(&config.embedding)?;

    let query_embeddings = provider.embed(&[question]).await?;
    let query_vector = query_embeddings.into_iter().next().unwrap_or_default();

    let vector_ops = VectorOps::new(&client);
    let results = vector_ops
        .search(collection, query_vector.clone(), config.rag.top_k)
        .await?;

    let output = serde_json::json!({
        "collection": collection,
        "question": question,
        "query_vector": query_vector,
        "results": results,
    });

    let dir = out_dir.join("search");
    fs::create_dir_all(&dir).await?;
    let out_path = dir.join(question_filename(collection, question));
    write_json(&out_path, &output).await?;
    println!("-> {}", out_path.display());
    Ok(())
}

/// -------- prompt --------

async fn handle_prompt(
    collection: &str,
    question: &str,
    config: &AppConfig,
    out_dir: &Path,
) -> Result<()> {
    let client = StoreClient::new(&config.qdrant)?;
    let provider = crate::provider::embedding::create_provider(&config.embedding)?;

    let query_embeddings = provider.embed(&[question]).await?;
    let query_vector = query_embeddings.into_iter().next().unwrap_or_default();

    let vector_ops = VectorOps::new(&client);
    let results = vector_ops
        .search(collection, query_vector, config.rag.top_k)
        .await?;

    let context = rag_service::build_context(&results);
    let history = rag_service::RagService::load_history(collection).await?;

    let mut messages = vec![ChatMessage::system(&config.rag.system_prompt)];
    messages.extend(history.messages);
    messages.push(ChatMessage::user(format!(
        "以下是与问题相关的文档片段：\n\n{context}\n\n用户问题：{question}"
    )));

    let output = serde_json::json!({
        "collection": collection,
        "question": question,
        "search_results": results,
        "messages": messages,
    });

    let dir = out_dir.join("prompt");
    fs::create_dir_all(&dir).await?;
    let out_path = dir.join(question_filename(collection, question));
    write_json(&out_path, &output).await?;
    println!("-> {}", out_path.display());
    Ok(())
}

/// -------- chat --------

async fn handle_chat(
    collection: &str,
    question: &str,
    config: &AppConfig,
    out_dir: &Path,
) -> Result<()> {
    let client = StoreClient::new(&config.qdrant)?;
    let embed_provider = crate::provider::embedding::create_provider(&config.embedding)?;
    let llm_provider = crate::provider::llm::create_provider(&config.llm)?;

    let query_embeddings = embed_provider.embed(&[question]).await?;
    let query_vector: Vec<f32> = query_embeddings.into_iter().next().unwrap_or_default();

    let vector_ops = VectorOps::new(&client);
    let results = vector_ops
        .search(collection, query_vector.clone(), config.rag.top_k)
        .await?;

    let context = rag_service::build_context(&results);
    let history = rag_service::RagService::load_history(collection).await?;

    let mut messages = vec![ChatMessage::system(&config.rag.system_prompt)];
    messages.extend(history.messages);
    messages.push(ChatMessage::user(format!(
        "以下是与问题相关的文档片段：\n\n{context}\n\n用户问题：{question}"
    )));

    let answer = llm_provider.chat(&messages).await?;

    let output = serde_json::json!({
        "collection": collection,
        "question": question,
        "query_vector": query_vector,
        "search_results": results,
        "context": context,
        "messages": messages,
        "answer": answer,
    });

    let dir = out_dir.join("chat");
    fs::create_dir_all(&dir).await?;
    let out_path = dir.join(question_filename(collection, question));
    write_json(&out_path, &output).await?;
    println!("-> {}", out_path.display());
    Ok(())
}

/// -------- helpers --------

fn file_stem_json(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy())
        .unwrap_or_else(|| std::borrow::Cow::Borrowed("unknown"));
    format!("{}.json", stem)
}

fn question_filename(collection: &str, question: &str) -> String {
    format!("{}_{}.json", collection, short_hash(question))
}

fn short_hash(s: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

async fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let json = serde_json::to_string_pretty(value)?;
    fs::write(path, json).await?;
    Ok(())
}
