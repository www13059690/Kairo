use crate::infra::error::{AppError, Result};
use crate::model::config::EmbeddingConfig;
use crate::provider::embedding::EmbeddingProvider;
use async_trait::async_trait;

pub struct OpenAiEmbed {
    _config: EmbeddingConfig,
}

impl OpenAiEmbed {
    pub fn new(config: &EmbeddingConfig) -> Result<Self> {
        Ok(Self {
            _config: config.clone(),
        })
    }
}

#[async_trait]
impl EmbeddingProvider for OpenAiEmbed {
    async fn embed(&self, _texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        Err(AppError::Embed("OpenAiEmbed not yet implemented".to_string()))
    }

    fn dimension(&self) -> usize {
        1536
    }

    fn name(&self) -> &str {
        "openai-embed"
    }
}
