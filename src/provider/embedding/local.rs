use crate::infra::error::{AppError, Result};
use crate::infra::http::HttpClient;
use crate::model::config::EmbeddingConfig;
use crate::provider::embedding::EmbeddingProvider;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// Local embedding via Ollama-compatible HTTP API.
pub struct LocalEmbed {
    client: HttpClient,
    base_url: String,
    model: String,
}

impl LocalEmbed {
    pub fn new(config: &EmbeddingConfig) -> Result<Self> {
        let base_url = config
            .base_url
            .clone()
            .unwrap_or_else(|| "http://localhost:11434".to_string());
        Ok(Self {
            client: HttpClient::new(),
            base_url,
            model: config.model.clone(),
        })
    }
}

#[async_trait]
impl EmbeddingProvider for LocalEmbed {
    async fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }

        let mut all_embeddings = Vec::new();

        // Ollama embedding API processes one text at a time
        for text in texts {
            let request = OllamaEmbedRequest {
                model: self.model.clone(),
                prompt: text.to_string(),
            };

            let response: OllamaEmbedResponse = self
                .client
                .inner()
                .post(format!("{}/api/embeddings", self.base_url))
                .json(&request)
                .send()
                .await?
                .error_for_status()
                .map_err(|e| AppError::Embed(format!("Local embedding API error: {e}")))?
                .json()
                .await?;

            all_embeddings.push(response.embedding);
        }

        Ok(all_embeddings)
    }

    fn dimension(&self) -> usize {
        768
    }

    fn name(&self) -> &str {
        "local-embed"
    }
}

#[derive(Serialize)]
struct OllamaEmbedRequest {
    model: String,
    prompt: String,
}

#[derive(Deserialize)]
struct OllamaEmbedResponse {
    embedding: Vec<f32>,
}
