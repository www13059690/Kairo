use crate::infra::error::{AppError, Result};
use crate::model::config::ParserConfig;
use crate::model::document::ParsedDocument;
use crate::parser::code::CodeParser;
use crate::parser::image::ImageParser;
use crate::parser::text::TextParser;
use async_trait::async_trait;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Parses a file into chunks of text.
#[async_trait]
pub trait DocumentParser: Send + Sync {
    /// File extensions this parser handles (lowercase, without dot).
    fn supported_extensions(&self) -> &[&str];

    /// Parse a file into a structured document.
    async fn parse(&self, path: &Path, config: &ParserConfig) -> Result<ParsedDocument>;
}

/// Registry that maps file extensions to parsers.
pub struct ParserRegistry {
    parsers: HashMap<String, Arc<dyn DocumentParser>>,
}

impl ParserRegistry {
    pub fn new() -> Self {
        let mut parsers: HashMap<String, Arc<dyn DocumentParser>> = HashMap::new();

        let text = Arc::new(TextParser);
        for ext in text.supported_extensions() {
            parsers.insert(ext.to_string(), text.clone());
        }

        let code = Arc::new(CodeParser);
        for ext in code.supported_extensions() {
            parsers.insert(ext.to_string(), code.clone());
        }

        let image = Arc::new(ImageParser);
        for ext in image.supported_extensions() {
            parsers.insert(ext.to_string(), image.clone());
        }

        #[cfg(feature = "pdf-support")]
        {
            let pdf = Arc::new(crate::parser::pdf::PdfParser);
            for ext in pdf.supported_extensions() {
                parsers.insert(ext.to_string(), pdf.clone());
            }
        }

        #[cfg(feature = "docx-support")]
        {
            let docx = Arc::new(crate::parser::docx::DocxParser);
            for ext in docx.supported_extensions() {
                parsers.insert(ext.to_string(), docx.clone());
            }
        }

        #[cfg(feature = "pptx-support")]
        {
            let pptx = Arc::new(crate::parser::pptx::PptxParser);
            for ext in pptx.supported_extensions() {
                parsers.insert(ext.to_string(), pptx.clone());
            }
        }

        Self { parsers }
    }

    /// Get a parser for the given file extension.
    pub fn get(&self, extension: &str) -> Option<Arc<dyn DocumentParser>> {
        self.parsers.get(&extension.to_lowercase()).cloned()
    }

    /// Parse a file using the appropriate parser.
    pub async fn parse_file(&self, path: &Path, config: &ParserConfig) -> Result<ParsedDocument> {
        let ext = crate::infra::fs::extension(path).ok_or_else(|| AppError::Parse {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "文件没有扩展名",
            )),
        })?;

        let parser = self.get(&ext).ok_or_else(|| AppError::Parse {
            path: path.to_path_buf(),
            source: Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("不支持的文件类型: {ext}"),
            )),
        })?;

        parser.parse(path, config).await
    }
}

impl Default for ParserRegistry {
    fn default() -> Self {
        Self::new()
    }
}
