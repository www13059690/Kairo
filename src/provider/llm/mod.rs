pub mod openai;

use crate::infra::error::Result;
use crate::model::chat::ChatMessage;
use crate::model::config::LlmConfig;
use async_trait::async_trait;

/// Generates text responses from a language model.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Send a conversation and return the assistant's reply.
    async fn chat(&self, messages: &[ChatMessage]) -> Result<String>;

    /// Provider name for logging.
    fn name(&self) -> &str;
}

/// Factory: create an LLM provider from config.
pub fn create_provider(config: &LlmConfig) -> Result<Box<dyn LlmProvider>> {
    match config.provider.as_str() {
        "openai" => Ok(Box::new(openai::OpenAiLlm::new(config)?)),
        other => Err(crate::infra::error::AppError::Config(format!(
            "未知的 LLM 提供者: {other}"
        ))),
    }
}
