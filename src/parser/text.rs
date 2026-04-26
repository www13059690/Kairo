use crate::infra::error::Result;
use crate::model::config::ParserConfig;
use crate::model::document::{Chunk, DocumentMeta, ParsedDocument};
use crate::parser::registry::DocumentParser;
use async_trait::async_trait;
use std::path::Path;

/// Parser for plain text files (.txt, .md).
pub struct TextParser;

#[async_trait]
impl DocumentParser for TextParser {
    fn supported_extensions(&self) -> &[&str] {
        &["txt", "md"]
    }

    async fn parse(&self, path: &Path, config: &ParserConfig) -> Result<ParsedDocument> {
        let content = tokio::fs::read_to_string(path).await?;
        let chunks = chunk_text(&content, config.chunk_size, config.chunk_overlap);

        let metadata = DocumentMeta {
            source_path: path.to_path_buf(),
            doc_type: "text".to_string(),
            file_name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
        };

        Ok(ParsedDocument { chunks, metadata })
    }
}

/// Split text into overlapping chunks.
pub fn chunk_text(text: &str, chunk_size: usize, chunk_overlap: usize) -> Vec<Chunk> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut chunks = Vec::new();
    let mut start = 0;
    let text_len = text.len();

    while start < text_len {
        let end = (start + chunk_size).min(text_len);
        let chunk_content = text[start..end].to_string();
        chunks.push(Chunk {
            content: chunk_content,
            index: chunks.len(),
        });
        if end >= text_len {
            break;
        }
        start += chunk_size.saturating_sub(chunk_overlap);
        if start >= end {
            start = end;
        }
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunk_text_basic() {
        let text = "abcdefghijklmnopqrstuvwxyz";
        let chunks = chunk_text(text, 10, 2);
        assert_eq!(chunks.len(), 4);
        assert_eq!(chunks[0].content, "abcdefghij");
        assert_eq!(chunks[1].content, "ijklmnopqrst");
        assert_eq!(chunks[0].index, 0);
        assert_eq!(chunks[1].index, 1);
    }

    #[test]
    fn test_chunk_text_empty() {
        let chunks = chunk_text("", 10, 2);
        assert!(chunks.is_empty());
    }

    #[test]
    fn test_chunk_text_fits_in_one() {
        let text = "short";
        let chunks = chunk_text(text, 10, 2);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, "short");
    }
}
