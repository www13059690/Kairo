pub mod openai;

use crate::infra::error::Result;
use crate::model::config::VisionConfig;
use async_trait::async_trait;
use std::path::Path;

/// Generates text descriptions for images.
#[async_trait]
pub trait VisionProvider: Send + Sync {
    /// Describe the content of an image file.
    async fn describe(&self, image_path: &Path) -> Result<String>;

    /// Provider name for logging.
    fn name(&self) -> &str;
}

/// Factory: create a vision provider from config.
pub fn create_provider(config: &VisionConfig) -> Result<Box<dyn VisionProvider>> {
    match config.provider.as_str() {
        "openai" => Ok(Box::new(openai::OpenAiVision::new(config)?)),
        other => Err(crate::infra::error::AppError::Config(format!(
            "未知的 Vision 提供者: {other}"
        ))),
    }
}
