use crate::infra::error::{AppError, Result};
use crate::model::config::ParserConfig;
use crate::model::document::{Chunk, DocumentMeta, ParsedDocument};
use crate::parser::registry::DocumentParser;
use crate::parser::text::chunk_text;
use async_trait::async_trait;
use std::path::Path;

pub struct PdfParser;

#[async_trait]
impl DocumentParser for PdfParser {
    fn supported_extensions(&self) -> &[&str] {
        &["pdf"]
    }

    async fn parse(&self, path: &Path, config: &ParserConfig) -> Result<ParsedDocument> {
        let text = tokio::task::spawn_blocking({
            let path = path.to_path_buf();
            move || extract_pdf_text(&path)
        })
        .await
        .map_err(|e| AppError::Parse {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())),
        })??;

        let chunks = chunk_text(&text, config.chunk_size, config.chunk_overlap);

        let metadata = DocumentMeta {
            source_path: path.to_path_buf(),
            doc_type: "pdf".to_string(),
            file_name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
        };

        Ok(ParsedDocument { chunks, metadata })
    }
}

fn extract_pdf_text(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    let out = pdf_extract::extract_text_from_mem(&bytes).map_err(|e| AppError::Parse {
        path: path.to_path_buf(),
        source: Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            e.to_string(),
        )),
    })?;
    Ok(out)
}
