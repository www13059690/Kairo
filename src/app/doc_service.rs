use crate::infra::error::{AppError, Result};
use crate::infra::fs::collect_files;
use crate::model::config::{EmbeddingConfig, ParserConfig, QdrantConfig, VisionConfig};
use crate::model::document::ParsedDocument;
use crate::parser::registry::ParserRegistry;
use crate::provider::embedding::EmbeddingProvider;
use crate::provider::vision::VisionProvider;
use crate::store::client::StoreClient;
use crate::store::vector::{ChunkData, VectorOps};
use std::path::Path;
use tracing::{info, warn};
use uuid::Uuid;

/// Step 1: Parse a file into a document with chunks.
pub async fn parse_file(path: &Path, parser_config: &ParserConfig) -> Result<ParsedDocument> {
    let registry = ParserRegistry::new();
    registry.parse_file(path, parser_config).await
}

/// Step 2: Embed text chunks, returning one vector per chunk (same order).
pub async fn embed_chunks(
    texts: &[&str],
    provider: &dyn EmbeddingProvider,
) -> Result<Vec<Vec<f32>>> {
    provider.embed(texts).await
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSummary {
    pub chunks: usize,
    pub skipped: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSummary {
    pub doc_id: String,
    pub file_name: String,
    pub source_path: String,
    pub doc_type: String,
    pub chunks: usize,
}

pub fn document_summaries_from_points(
    points: Vec<crate::store::vector::PointDetail>,
) -> Vec<DocumentSummary> {
    use std::collections::BTreeMap;

    let mut grouped: BTreeMap<String, DocumentSummary> = BTreeMap::new();
    for point in points {
        let doc_id = point.payload.get("doc_id").cloned().unwrap_or_default();
        if doc_id.is_empty() {
            continue;
        }

        let entry = grouped
            .entry(doc_id.clone())
            .or_insert_with(|| DocumentSummary {
                doc_id,
                file_name: point.payload.get("file_name").cloned().unwrap_or_default(),
                source_path: point
                    .payload
                    .get("source_path")
                    .cloned()
                    .unwrap_or_default(),
                doc_type: point.payload.get("doc_type").cloned().unwrap_or_default(),
                chunks: 0,
            });
        entry.chunks += 1;
    }

    grouped.into_values().collect()
}

/// Business logic for document import.
pub struct DocService {
    client: StoreClient,
    embedding_provider: Box<dyn EmbeddingProvider>,
    vision_provider: Option<Box<dyn VisionProvider>>,
    parser_config: ParserConfig,
}

impl DocService {
    pub fn new(
        qdrant_config: &QdrantConfig,
        embedding_config: &EmbeddingConfig,
        vision_config: &VisionConfig,
        parser_config: ParserConfig,
    ) -> Result<Self> {
        let client = StoreClient::new(qdrant_config)?;
        let embedding_provider = crate::provider::embedding::create_provider(embedding_config)?;

        let vision_provider = match crate::provider::vision::create_provider(vision_config) {
            Ok(p) => Some(p),
            Err(e) => {
                warn!("Vision provider 不可用 ({}), 图片将不会被描述", e);
                None
            }
        };

        Ok(Self {
            client,
            embedding_provider,
            vision_provider,
            parser_config,
        })
    }

    /// Add a file or directory to a collection.
    pub async fn add(&self, collection: &str, path: &Path) -> Result<usize> {
        let files = collect_files(path, &[])?;
        let mut total_chunks = 0;

        for file in &files {
            match self.process_file(collection, file).await {
                Ok(chunks) => {
                    info!("导入文件: {} ({} chunks)", file.display(), chunks);
                    total_chunks += chunks;
                }
                Err(e) => {
                    warn!("跳过文件 {}: {}", file.display(), e);
                }
            }
        }

        info!(
            "总共导入 {} 个 chunks 到 collection {}",
            total_chunks, collection
        );
        Ok(total_chunks)
    }

    pub async fn add_with_summary(
        &self,
        collection: &str,
        path: &Path,
        skip_existing: bool,
    ) -> Result<ImportSummary> {
        let _ = skip_existing;
        let chunks = self.add(collection, path).await?;
        Ok(ImportSummary {
            chunks,
            skipped: 0,
            failed: 0,
            errors: Vec::new(),
        })
    }

    pub async fn list_documents(
        &self,
        collection: &str,
        limit: u64,
    ) -> Result<Vec<DocumentSummary>> {
        let ops = VectorOps::new(&self.client);
        let mut all_points = Vec::new();
        let mut cursor = None;
        let page_limit = limit.max(1);

        loop {
            let result = ops
                .list_points(collection, cursor, page_limit, false)
                .await?;
            all_points.extend(result.points);
            match result.next_cursor {
                Some(next) => cursor = Some(next),
                None => break,
            }
        }

        Ok(document_summaries_from_points(all_points))
    }

    pub async fn remove_document(&self, collection: &str, doc_id: &str) -> Result<usize> {
        let ops = VectorOps::new(&self.client);
        ops.delete_by_doc_id(collection, doc_id).await
    }

    async fn process_file(&self, collection: &str, path: &Path) -> Result<usize> {
        let mut doc = parse_file(path, &self.parser_config).await?;

        // If it's an image and we have a vision provider, replace placeholder with actual description
        if doc.metadata.doc_type == "image" {
            if let Some(vision) = &self.vision_provider {
                let description = vision.describe(path).await?;
                doc.chunks = vec![crate::model::document::Chunk {
                    content: description,
                    index: 0,
                }];
            }
        }

        if doc.chunks.is_empty() {
            return Ok(0);
        }

        let texts: Vec<&str> = doc.chunks.iter().map(|c| c.content.as_str()).collect();
        let embeddings = embed_chunks(&texts, &*self.embedding_provider).await?;

        if embeddings.len() != doc.chunks.len() {
            return Err(AppError::Embed(
                "Embedding 数量与 chunk 数量不匹配".to_string(),
            ));
        }

        // Prepare chunk data for upsert
        let doc_id = Uuid::new_v4();
        let chunk_data: Vec<ChunkData> = doc
            .chunks
            .into_iter()
            .zip(embeddings.into_iter())
            .map(|(chunk, vector)| ChunkData {
                vector,
                text: chunk.content,
                index: chunk.index,
                source_path: doc.metadata.source_path.to_string_lossy().to_string(),
                file_name: doc.metadata.file_name.clone(),
                doc_type: doc.metadata.doc_type.clone(),
            })
            .collect();

        let num_chunks = chunk_data.len();
        let vector_ops = VectorOps::new(&self.client);
        vector_ops
            .upsert_chunks(collection, doc_id, chunk_data)
            .await?;

        Ok(num_chunks)
    }
}

#[cfg(test)]
mod document_summary_tests {
    use super::*;
    use crate::store::vector::PointDetail;
    use std::collections::HashMap;

    fn point(doc_id: &str, file_name: &str, source_path: &str, chunk_index: &str) -> PointDetail {
        let mut payload = HashMap::new();
        payload.insert("doc_id".to_string(), doc_id.to_string());
        payload.insert("file_name".to_string(), file_name.to_string());
        payload.insert("source_path".to_string(), source_path.to_string());
        payload.insert("chunk_index".to_string(), chunk_index.to_string());
        PointDetail {
            id: format!("point-{doc_id}-{chunk_index}"),
            payload,
            vector: None,
        }
    }

    #[test]
    fn test_document_summaries_group_points_by_doc_id() {
        let points = vec![
            point("doc-1", "a.md", "/tmp/a.md", "0"),
            point("doc-1", "a.md", "/tmp/a.md", "1"),
            point("doc-2", "b.md", "/tmp/b.md", "0"),
        ];

        let docs = document_summaries_from_points(points);

        assert_eq!(docs.len(), 2);
        assert_eq!(docs[0].doc_id, "doc-1");
        assert_eq!(docs[0].chunks, 2);
        assert_eq!(docs[1].doc_id, "doc-2");
        assert_eq!(docs[1].chunks, 1);
    }
}
