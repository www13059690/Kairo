use crate::infra::error::{AppError, Result};
use crate::infra::http::HttpClient;
use crate::model::chat::{ChatMessage, Role};
use crate::model::config::LlmConfig;
use crate::provider::llm::LlmProvider;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

pub struct OpenAiLlm {
    client: HttpClient,
    api_key: String,
    model: String,
    base_url: String,
}

impl OpenAiLlm {
    pub fn new(config: &LlmConfig) -> Result<Self> {
        let api_key = config
            .api_key
            .clone()
            .ok_or_else(|| AppError::Config("OpenAI API key is required".to_string()))?;
        let base_url = config
            .base_url
            .clone()
            .unwrap_or_else(|| "https://api.openai.com/v1".to_string());

        Ok(Self {
            client: HttpClient::new(),
            api_key,
            model: config.model.clone(),
            base_url,
        })
    }
}

#[async_trait]
impl LlmProvider for OpenAiLlm {
    async fn chat(&self, messages: &[ChatMessage]) -> Result<String> {
        let request_messages: Vec<OpenAiMessage> = messages
            .iter()
            .map(|m| OpenAiMessage {
                role: match m.role {
                    Role::System => "system",
                    Role::User => "user",
                    Role::Assistant => "assistant",
                },
                content: m.content.clone(),
            })
            .collect();

        let request = ChatRequest {
            model: self.model.clone(),
            messages: request_messages,
        };

        let response: ChatResponse = self
            .client
            .inner()
            .post(format!("{}/chat/completions", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&request)
            .send()
            .await?
            .error_for_status()
            .map_err(|e| AppError::Llm(format!("OpenAI API error: {e}")))?
            .json()
            .await?;

        let content = response
            .choices
            .into_iter()
            .next()
            .map(|c| c.message.content)
            .unwrap_or_default();

        Ok(content)
    }

    fn name(&self) -> &str {
        "openai-llm"
    }
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<OpenAiMessage>,
}

#[derive(Serialize)]
struct OpenAiMessage {
    role: &'static str,
    content: String,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Deserialize)]
struct ResponseMessage {
    content: String,
}
