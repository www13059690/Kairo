use crate::infra::error::{AppError, Result};
use crate::infra::http::HttpClient;
use crate::model::config::VisionConfig;
use crate::provider::vision::VisionProvider;
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub struct OpenAiVision {
    client: HttpClient,
    api_key: String,
    model: String,
    base_url: String,
}

impl OpenAiVision {
    pub fn new(config: &VisionConfig) -> Result<Self> {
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

    fn detect_mime_type(&self, path: &Path) -> &'static str {
        match path.extension().and_then(|e| e.to_str()) {
            Some("png") => "image/png",
            Some("jpg") | Some("jpeg") => "image/jpeg",
            Some("gif") => "image/gif",
            Some("webp") => "image/webp",
            _ => "image/jpeg",
        }
    }
}

#[async_trait]
impl VisionProvider for OpenAiVision {
    async fn describe(&self, image_path: &Path) -> Result<String> {
        let image_bytes = tokio::fs::read(image_path).await?;
        let base64_image = STANDARD.encode(&image_bytes);
        let mime_type = self.detect_mime_type(image_path);
        let data_url = format!("data:{mime_type};base64,{base64_image}");

        let request = VisionRequest {
            model: self.model.clone(),
            messages: vec![VisionMessage {
                role: "user",
                content: vec![
                    ContentPart::Text {
                        text: "请描述这张图片的内容，并给出分类标签。".to_string(),
                    },
                    ContentPart::ImageUrl {
                        image_url: ImageUrl { url: data_url },
                    },
                ],
            }],
        };

        let response: VisionResponse = self
            .client
            .inner()
            .post(format!("{}/chat/completions", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&request)
            .send()
            .await?
            .error_for_status()
            .map_err(|e| AppError::Vision(format!("OpenAI Vision API error: {e}")))?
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
        "openai-vision"
    }
}

#[derive(Serialize)]
struct VisionRequest {
    model: String,
    messages: Vec<VisionMessage>,
}

#[derive(Serialize)]
struct VisionMessage {
    role: &'static str,
    content: Vec<ContentPart>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ContentPart {
    Text { text: String },
    ImageUrl { image_url: ImageUrl },
}

#[derive(Serialize)]
struct ImageUrl {
    url: String,
}

#[derive(Deserialize)]
struct VisionResponse {
    choices: Vec<VisionChoice>,
}

#[derive(Deserialize)]
struct VisionChoice {
    message: VisionResponseMessage,
}

#[derive(Deserialize)]
struct VisionResponseMessage {
    content: String,
}
