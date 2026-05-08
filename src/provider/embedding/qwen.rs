use crate::infra::error::{AppError, Result};
use crate::infra::http::HttpClient;
use crate::model::config::EmbeddingConfig;
use crate::provider::embedding::EmbeddingProvider;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// DashScope API batch limit (texts per request).
const BATCH_SIZE: usize = 25;

/// Qwen embedding via Alibaba Cloud DashScope API.
pub struct QwenEmbed {
    client: HttpClient,
    api_key: String,
    model: String,
    base_url: String,
    dimension: usize,
}

impl QwenEmbed {
    pub fn new(config: &EmbeddingConfig) -> Result<Self> {
        let api_key = config
            .api_key
            .clone()
            .ok_or_else(|| AppError::Config("DashScope API key is required".to_string()))?;
        let base_url = config
            .base_url
            .clone()
            .unwrap_or_else(|| "https://dashscope.aliyuncs.com".to_string());

        let dimension = match config.model.as_str() {
            "text-embedding-v1" => 1536,
            "text-embedding-v2" => 1536,
            "text-embedding-v3" => 1024,
            _ => 1536,
        };

        Ok(Self {
            client: HttpClient::new(),
            api_key,
            model: config.model.clone(),
            base_url,
            dimension,
        })
    }
}

impl QwenEmbed {
    async fn embed_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let request = DashScopeEmbedRequest {
            model: self.model.clone(),
            input: Input {
                texts: texts.iter().map(|s| s.to_string()).collect(),
            },
        };

        let response: DashScopeEmbedResponse = self
            .client
            .inner()
            .post(format!(
                "{}/api/v1/services/embeddings/text-embedding/text-embedding",
                self.base_url
            ))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&request)
            .send()
            .await?
            .error_for_status()
            .map_err(|e| AppError::Embed(format!("DashScope API error: {e}")))?
            .json()
            .await?;

        let mut embeddings: Vec<(usize, Vec<f32>)> = response
            .output
            .embeddings
            .into_iter()
            .map(|d| (d.text_index, d.embedding))
            .collect();

        embeddings.sort_by_key(|(idx, _)| *idx);

        Ok(embeddings.into_iter().map(|(_, vec)| vec).collect())
    }
}

#[async_trait]
impl EmbeddingProvider for QwenEmbed {
    async fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }

        let mut all_embeddings = Vec::with_capacity(texts.len());
        for batch in texts.chunks(BATCH_SIZE) {
            let batch_embeddings = self.embed_batch(batch).await?;
            all_embeddings.extend(batch_embeddings);
        }
        Ok(all_embeddings)
    }

    fn dimension(&self) -> usize {
        self.dimension
    }

    fn name(&self) -> &str {
        "qwen-embed"
    }
}

#[derive(Serialize)]
struct DashScopeEmbedRequest {
    model: String,
    input: Input,
}

#[derive(Serialize)]
struct Input {
    texts: Vec<String>,
}

#[derive(Deserialize)]
struct DashScopeEmbedResponse {
    output: Output,
}

#[derive(Deserialize)]
struct Output {
    embeddings: Vec<EmbeddingItem>,
}

#[derive(Deserialize)]
struct EmbeddingItem {
    #[serde(alias = "text_index")]
    text_index: usize,
    embedding: Vec<f32>,
}
