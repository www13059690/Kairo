use crate::infra::error::{AppError, Result};
use crate::model::config::EmbeddingConfig;
use crate::provider::embedding::EmbeddingProvider;
use async_trait::async_trait;

pub struct LocalEmbed {
    _config: EmbeddingConfig,
}

impl LocalEmbed {
    pub fn new(config: &EmbeddingConfig) -> Result<Self> {
        Ok(Self {
            _config: config.clone(),
        })
    }
}

#[async_trait]
impl EmbeddingProvider for LocalEmbed {
    async fn embed(&self, _texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        Err(AppError::Embed("LocalEmbed not yet implemented".to_string()))
    }

    fn dimension(&self) -> usize {
        768
    }

    fn name(&self) -> &str {
        "local-embed"
    }
}
