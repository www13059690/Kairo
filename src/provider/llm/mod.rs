pub mod openai;
pub mod recorder;

use crate::infra::error::Result;
use crate::model::chat::ChatMessage;
use crate::model::config::{AppConfig, LlmConfig};
use async_trait::async_trait;

/// Generates text responses from a language model.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Send a conversation and return the assistant's reply.
    async fn chat(&self, messages: &[ChatMessage]) -> Result<String>;

    /// Provider name for logging.
    fn name(&self) -> &str;
}

/// Factory: create a weak LLM provider from config.
/// Falls back to the main LLM config if weak_llm is not configured.
pub fn create_weak_provider(config: &AppConfig) -> Result<Box<dyn LlmProvider>> {
    let weak_config = config.weak_llm.as_ref().unwrap_or(&config.llm);
    create_provider(weak_config)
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

pub async fn chat(
    provider: &dyn LlmProvider,
    messages: &[ChatMessage],
    source: &str,
    recorder: &mut recorder::LlmRecorder,
) -> Result<String> {
    let start = std::time::Instant::now();
    let response = provider.chat(messages).await;
    let elapsed = start.elapsed();

    let record = recorder::LlmRecord {
        timestamp: chrono::Utc::now().to_rfc3339(),
        source: source.to_string(),
        provider: provider.name().to_string(),
        latency_ms: elapsed.as_millis() as u64,
        messages: messages.to_vec(),
        response: match &response {
            Ok(r) => r.clone(),
            Err(e) => format!("[ERROR] {e}"),
        },
    };

    if let Err(e) = recorder.write(&record) {
        eprintln!("LLM 日志写入失败: {e}");
    }

    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::AppConfig;

    #[test]
    fn test_create_weak_provider_falls_back_to_main() {
        let mut config = AppConfig::default();
        config.llm.api_key = Some("test-key".to_string());
        // No weak_llm configured — should fall back to main llm config
        let provider = create_weak_provider(&config);
        assert!(provider.is_ok());
    }

    #[test]
    fn test_create_weak_provider_uses_weak_config() {
        let mut config = AppConfig::default();
        config.llm.api_key = Some("test-key".to_string());
        config.weak_llm = Some(crate::model::config::LlmConfig {
            provider: "openai".to_string(),
            api_key: Some("test-key".to_string()),
            model: "gpt-4o-mini".to_string(),
            base_url: None,
        });
        let provider = create_weak_provider(&config).unwrap();
        assert_eq!(provider.name(), "openai-llm");
    }
}
