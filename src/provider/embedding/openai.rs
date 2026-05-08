use crate::infra::error::{AppError, Result};
use crate::infra::http::HttpClient;
use crate::model::config::EmbeddingConfig;
use crate::provider::embedding::EmbeddingProvider;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

pub struct OpenAiEmbed {
    client: HttpClient,
    api_key: String,
    model: String,
    base_url: String,
    dimension: usize,
    supports_dimensions_param: bool,
}

impl OpenAiEmbed {
    pub fn new(config: &EmbeddingConfig) -> Result<Self> {
        let api_key = config
            .api_key
            .clone()
            .ok_or_else(|| AppError::Config("OpenAI API key is required".to_string()))?;
        let base_url = config
            .base_url
            .clone()
            .unwrap_or_else(|| "https://api.openai.com/v1".to_string());

        let (dimension, supports_dimensions_param) = match config.model.as_str() {
            "text-embedding-3-small" => (1536, true),
            "text-embedding-3-large" => (3072, true),
            "text-embedding-ada-002" => (1536, false),
            _ => (1536, true),
        };

        Ok(Self {
            client: HttpClient::new(),
            api_key,
            model: config.model.clone(),
            base_url,
            dimension,
            supports_dimensions_param,
        })
    }
}

#[async_trait]
impl EmbeddingProvider for OpenAiEmbed {
    async fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }

        let request = EmbeddingRequest {
            model: self.model.clone(),
            input: texts.iter().map(|s| s.to_string()).collect(),
            dimensions: if self.supports_dimensions_param {
                Some(self.dimension)
            } else {
                None
            },
        };

        let response: EmbeddingResponse = self
            .client
            .inner()
            .post(format!("{}/embeddings", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&request)
            .send()
            .await?
            .error_for_status()
            .map_err(|e| AppError::Embed(format!("OpenAI API error: {e}")))?
            .json()
            .await?;

        let mut embeddings: Vec<(usize, Vec<f32>)> = response
            .data
            .into_iter()
            .map(|d| (d.index, d.embedding))
            .collect();

        // Sort by index to ensure order matches input
        embeddings.sort_by_key(|(idx, _)| *idx);

        Ok(embeddings.into_iter().map(|(_, vec)| vec).collect())
    }

    fn dimension(&self) -> usize {
        self.dimension
    }

    fn name(&self) -> &str {
        "openai-embed"
    }
}

#[derive(Serialize)]
struct EmbeddingRequest {
    model: String,
    input: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dimensions: Option<usize>,
}

#[derive(Deserialize)]
struct EmbeddingResponse {
    data: Vec<EmbeddingData>,
}

#[derive(Deserialize)]
struct EmbeddingData {
    embedding: Vec<f32>,
    index: usize,
}
