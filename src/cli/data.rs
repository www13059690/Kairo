use crate::cli::args::DataCommands;
use crate::infra::error::Result;
use crate::model::config::AppConfig;
use crate::store::client::StoreClient;
use crate::store::vector::VectorOps;
use std::collections::HashMap;
use std::io::Write;

pub async fn handle(collection: &str, command: DataCommands, config: &AppConfig) -> Result<()> {
    let client = StoreClient::new(&config.qdrant)?;
    let ops = VectorOps::new(&client);

    match command {
        DataCommands::List {
            limit,
            cursor,
            json,
            with_vector,
        } => handle_list(&ops, collection, limit, cursor, json, with_vector).await,
        DataCommands::Show {
            id,
            json,
            with_vector,
        } => handle_show(&ops, collection, &id, json, with_vector).await,
        DataCommands::Count { by_doc } => handle_count(&ops, collection, by_doc).await,
        DataCommands::Delete { id } => handle_delete(&ops, collection, &id).await,
        DataCommands::DeleteByDoc { doc_id, force } => {
            handle_delete_by_doc(&ops, collection, &doc_id, force).await
        }
    }
}

/// -------- list --------

async fn handle_list(
    ops: &VectorOps<'_>,
    collection: &str,
    limit: u64,
    cursor: Option<String>,
    json: bool,
    with_vector: bool,
) -> Result<()> {
    let result = ops
        .list_points(collection, cursor.clone(), limit, with_vector)
        .await?;

    if result.points.is_empty() {
        println!("没有 points");
        if cursor.is_some() {
            println!("（已到达末尾）");
        }
        return Ok(());
    }

    if json {
        let output = serde_json::to_string_pretty(&serde_json::json!({
            "points": &result.points,
            "next_cursor": &result.next_cursor,
        }))?;
        println!("{}", output);
    } else {
        // Table header
        println!(
            "{:<38}  {:<38}  {:<20}  {:>5}  {}",
            "ID", "DOC_ID", "FILE", "CHUNK", "TEXT"
        );
        for p in &result.points {
            let text = truncate(p.payload.get("text").map(|s| s.as_str()).unwrap_or(""), 60);
            println!(
                "{:<38}  {:<38}  {:<20}  {:>5}  {}",
                p.id,
                p.payload.get("doc_id").map(|s| s.as_str()).unwrap_or(""),
                p.payload
                    .get("file_name")
                    .map(|s| s.as_str())
                    .unwrap_or(""),
                p.payload
                    .get("chunk_index")
                    .map(|s| s.as_str())
                    .unwrap_or(""),
                text,
            );
        }
    }

    // Always print next_cursor hint
    if let Some(ref next) = result.next_cursor {
        eprintln!(
            "下一页: --cursor {}   (共 {} 条)",
            next,
            result.points.len()
        );
    } else {
        eprintln!("(共 {} 条，已到末尾)", result.points.len());
    }

    Ok(())
}

/// -------- show --------

async fn handle_show(
    ops: &VectorOps<'_>,
    collection: &str,
    id: &str,
    json: bool,
    with_vector: bool,
) -> Result<()> {
    match ops.get_point(collection, id, with_vector).await? {
        Some(point) => {
            if json {
                println!("{}", serde_json::to_string_pretty(&point)?);
            } else {
                println!("ID:          {}", point.id);
                println!(
                    "Doc ID:      {}",
                    point.payload.get("doc_id").map(|s| s.as_str()).unwrap_or("-")
                );
                println!(
                    "File:        {}",
                    point
                        .payload
                        .get("file_name")
                        .map(|s| s.as_str())
                        .unwrap_or("-")
                );
                println!(
                    "Source:      {}",
                    point
                        .payload
                        .get("source_path")
                        .map(|s| s.as_str())
                        .unwrap_or("-")
                );
                println!(
                    "Doc Type:    {}",
                    point
                        .payload
                        .get("doc_type")
                        .map(|s| s.as_str())
                        .unwrap_or("-")
                );
                println!(
                    "Chunk Index: {}",
                    point
                        .payload
                        .get("chunk_index")
                        .map(|s| s.as_str())
                        .unwrap_or("-")
                );
                println!(
                    "Text:        {}",
                    point.payload.get("text").map(|s| s.as_str()).unwrap_or("-")
                );
                if let Some(ref vec) = point.vector {
                    let preview: Vec<String> = vec.iter().take(10).map(|f| format!("{:.4}", f)).collect();
                    println!(
                        "Vector:      [{}{}] (dim={})",
                        preview.join(", "),
                        if vec.len() > 10 { ", ..." } else { "" },
                        vec.len(),
                    );
                }
            }
        }
        None => {
            eprintln!("Point '{}' 不存在", id);
        }
    }
    Ok(())
}

/// -------- count --------

async fn handle_count(ops: &VectorOps<'_>, collection: &str, by_doc: bool) -> Result<()> {
    if by_doc {
        // Scroll through all points and group by doc_id
        let mut doc_counts: HashMap<String, usize> = HashMap::new();
        let mut cursor: Option<String> = None;

        loop {
            let result = ops.list_points(collection, cursor, 100, false).await?;
            for p in &result.points {
                if let Some(doc_id) = p.payload.get("doc_id") {
                    *doc_counts.entry(doc_id.clone()).or_insert(0) += 1;
                }
            }
            match result.next_cursor {
                Some(c) => cursor = Some(c),
                None => break,
            }
        }

        if doc_counts.is_empty() {
            println!("没有数据");
        } else {
            println!("{:<38}  {:>5}", "DOC_ID", "COUNT");
            for (doc_id, count) in &doc_counts {
                println!("{:<38}  {:>5}", doc_id, count);
            }
            println!("(共 {} 个文档)", doc_counts.len());
        }
    } else {
        let count = ops.count_points(collection).await?;
        println!("{}", count);
    }
    Ok(())
}

/// -------- delete --------

async fn handle_delete(ops: &VectorOps<'_>, collection: &str, id: &str) -> Result<()> {
    let deleted = ops.delete_point(collection, id).await?;
    if deleted {
        println!("已删除 point: {}", id);
    } else {
        eprintln!("Point '{}' 不存在或删除失败", id);
    }
    Ok(())
}

/// -------- delete-by-doc --------

async fn handle_delete_by_doc(
    ops: &VectorOps<'_>,
    collection: &str,
    doc_id: &str,
    force: bool,
) -> Result<()> {
    let count = ops.count_by_doc_id(collection, doc_id).await?;
    if count == 0 {
        println!("未找到匹配 doc_id={} 的 points", doc_id);
        return Ok(());
    }

    if !force {
        println!("将删除 {} 个匹配 doc_id={} 的 points", count, doc_id);
        print!("确认删除？[y/N] ");
        let _ = std::io::stdout().flush();
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        let input = input.trim().to_lowercase();
        if input != "y" && input != "yes" {
            println!("已取消");
            return Ok(());
        }
    }

    let deleted = ops.delete_by_doc_id(collection, doc_id).await?;
    println!("已删除 {} 个 points (doc_id={})", deleted, doc_id);
    Ok(())
}

fn truncate(s: &str, max_len: usize) -> String {
    let cleaned = s.replace('\n', " ");
    if cleaned.chars().count() > max_len {
        let truncated: String = cleaned.chars().take(max_len).collect();
        format!("{}...", truncated)
    } else {
        cleaned
    }
}
