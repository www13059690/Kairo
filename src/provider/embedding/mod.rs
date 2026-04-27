pub mod local;
pub mod openai;
pub mod qwen;

use crate::infra::error::Result;
use crate::model::config::EmbeddingConfig;
use async_trait::async_trait;

/// Generates vector embeddings for text chunks.
#[async_trait]
pub trait EmbeddingProvider: Send + Sync {
    /// Embed a batch of texts. Returns one vector per input text.
    async fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>>;

    /// Vector dimension — must match the Qdrant collection dimension.
    fn dimension(&self) -> usize;

    /// Provider name for logging.
    fn name(&self) -> &str;
}

/// Factory: create an embedding provider from config.
pub fn create_provider(config: &EmbeddingConfig) -> Result<Box<dyn EmbeddingProvider>> {
    match config.provider.as_str() {
        "openai" => Ok(Box::new(openai::OpenAiEmbed::new(config)?)),
        "local" => Ok(Box::new(local::LocalEmbed::new(config)?)),
        "qwen" => Ok(Box::new(qwen::QwenEmbed::new(config)?)),
        other => Err(crate::infra::error::AppError::Config(format!(
            "未知的 Embedding 提供者: {other}"
        ))),
    }
}
