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
        let embedding_provider =
            crate::provider::embedding::create_provider(embedding_config)?;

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
