use crate::infra::error::{AppError, Result};
use crate::model::chat::ChatMessage;
use crate::model::config::LlmConfig;
use crate::provider::llm::LlmProvider;
use async_trait::async_trait;

pub struct OpenAiLlm {
    _config: LlmConfig,
}

impl OpenAiLlm {
    pub fn new(config: &LlmConfig) -> Result<Self> {
        Ok(Self {
            _config: config.clone(),
        })
    }
}

#[async_trait]
impl LlmProvider for OpenAiLlm {
    async fn chat(&self, _messages: &[ChatMessage]) -> Result<String> {
        Err(AppError::Llm("OpenAiLlm not yet implemented".to_string()))
    }

    fn name(&self) -> &str {
        "openai-llm"
    }
}
