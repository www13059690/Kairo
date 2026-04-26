use crate::infra::error::{AppError, Result};
use crate::model::config::ParserConfig;
use crate::model::document::{Chunk, DocumentMeta, ParsedDocument};
use crate::parser::registry::DocumentParser;
use async_trait::async_trait;
use std::path::Path;

pub struct PptxParser;

#[async_trait]
impl DocumentParser for PptxParser {
    fn supported_extensions(&self) -> &[&str] {
        &["pptx"]
    }

    async fn parse(&self, path: &Path, _config: &ParserConfig) -> Result<ParsedDocument> {
        let slides = tokio::task::spawn_blocking({
            let path = path.to_path_buf();
            move || extract_pptx_slides(&path)
        })
        .await
        .map_err(|e| AppError::Parse {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())),
        })??;

        let chunks: Vec<_> = slides
            .into_iter()
            .enumerate()
            .map(|(i, text)| Chunk {
                content: text,
                index: i,
            })
            .collect();

        let metadata = DocumentMeta {
            source_path: path.to_path_buf(),
            doc_type: "pptx".to_string(),
            file_name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
        };

        Ok(ParsedDocument { chunks, metadata })
    }
}

fn extract_pptx_slides(path: &Path) -> Result<Vec<String>> {
    let file = std::fs::File::open(path)?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| AppError::Parse {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.to_string(),
            )),
        })?;

    let mut slides = Vec::new();

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| AppError::Parse {
                path: path.to_path_buf(),
                source: Box::new(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    e.to_string(),
                )),
            })?;
        let name = file.name();
        if name.starts_with("ppt/slides/slide") && name.ends_with(".xml") {
            let mut content = String::new();
            std::io::Read::read_to_string(&mut file, &mut content)?;
            let text = extract_text_from_slide_xml(&content);
            if !text.is_empty() {
                slides.push(text);
            }
        }
    }

    Ok(slides)
}

fn extract_text_from_slide_xml(xml: &str) -> String {
    let mut text = String::new();
    let mut remaining = xml;

    while let Some(start) = remaining.find("<a:t") {
        let after_tag = &remaining[start..];
        if let Some(close) = after_tag.find('>') {
            let content_start = start + close + 1;
            if let Some(end) = remaining[content_start..].find("</a:t>") {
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

    text.trim().to_string()
}
