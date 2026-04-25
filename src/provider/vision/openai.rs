use crate::infra::error::{AppError, Result};
use crate::model::config::VisionConfig;
use crate::provider::vision::VisionProvider;
use async_trait::async_trait;
use std::path::Path;

pub struct OpenAiVision {
    _config: VisionConfig,
}

impl OpenAiVision {
    pub fn new(config: &VisionConfig) -> Result<Self> {
        Ok(Self {
            _config: config.clone(),
        })
    }
}

#[async_trait]
impl VisionProvider for OpenAiVision {
    async fn describe(&self, _image_path: &Path) -> Result<String> {
        Err(AppError::Vision("OpenAiVision not yet implemented".to_string()))
    }

    fn name(&self) -> &str {
        "openai-vision"
    }
}
