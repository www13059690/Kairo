use crate::infra::error::{AppError, Result};
use crate::model::config::ParserConfig;
use crate::model::document::{Chunk, DocumentMeta, ParsedDocument};
use crate::parser::registry::DocumentParser;
use crate::parser::text::chunk_text;
use async_trait::async_trait;
use std::path::Path;

pub struct DocxParser;

#[async_trait]
impl DocumentParser for DocxParser {
    fn supported_extensions(&self) -> &[&str] {
        &["docx"]
    }

    async fn parse(&self, path: &Path, config: &ParserConfig) -> Result<ParsedDocument> {
        let text = tokio::task::spawn_blocking({
            let path = path.to_path_buf();
            move || extract_docx_text(&path)
        })
        .await
        .map_err(|e| AppError::Parse {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())),
        })??;

        let chunks = chunk_text(&text, config.chunk_size, config.chunk_overlap);

        let metadata = DocumentMeta {
            source_path: path.to_path_buf(),
            doc_type: "docx".to_string(),
            file_name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
        };

        Ok(ParsedDocument { chunks, metadata })
    }
}

fn extract_docx_text(path: &Path) -> Result<String> {
    let file = std::fs::File::open(path)?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| AppError::Parse {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        })?;

    let mut xml_file = archive
        .by_name("word/document.xml")
        .map_err(|e| AppError::Parse {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        })?;

    let mut xml_content = String::new();
    std::io::Read::read_to_string(&mut xml_file, &mut xml_content)?;

    let mut text = String::new();
    let mut remaining = xml_content.as_str();
    while let Some(start) = remaining.find("<w:t") {
        let after_tag = &remaining[start..];
        if let Some(close) = after_tag.find('>') {
            let content_start = start + close + 1;
            if let Some(end) = remaining[content_start..].find("</w:t>") {
                text.push_str(&remaining[content_start..content_start + end]);
                text.push(' ');
                remaining = &remaining[content_start + end + 6..];
            } else {
                break;
            }
        } else {
            break;
        }
    }

    Ok(text.trim().to_string())
}
