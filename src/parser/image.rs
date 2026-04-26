use crate::infra::error::Result;
use crate::model::config::ParserConfig;
use crate::model::document::{Chunk, DocumentMeta, ParsedDocument};
use crate::parser::registry::DocumentParser;
use async_trait::async_trait;
use std::path::Path;

/// Parser for image files.
/// Delegates to a VisionProvider to generate a description, which becomes the chunk content.
pub struct ImageParser;

#[async_trait]
impl DocumentParser for ImageParser {
    fn supported_extensions(&self) -> &[&str] {
        &["png", "jpg", "jpeg", "gif", "webp", "bmp"]
    }

    async fn parse(&self, path: &Path, _config: &ParserConfig) -> Result<ParsedDocument> {
        let metadata = DocumentMeta {
            source_path: path.to_path_buf(),
            doc_type: "image".to_string(),
            file_name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
        };

        let chunks = vec![Chunk {
            content: format!("[图片文件: {}]", metadata.file_name),
            index: 0,
        }];

        Ok(ParsedDocument { chunks, metadata })
    }
}
