use crate::infra::error::Result;
use crate::model::config::ParserConfig;
use crate::model::document::{Chunk, DocumentMeta, ParsedDocument};
use crate::parser::registry::DocumentParser;
use async_trait::async_trait;
use std::path::Path;

/// Parser for source code files.
/// Uses a simple heuristic: split on blank lines to separate logical blocks.
pub struct CodeParser;

#[async_trait]
impl DocumentParser for CodeParser {
    fn supported_extensions(&self) -> &[&str] {
        &[
            "rs", "py", "js", "ts", "jsx", "tsx", "go", "java", "kt", "scala",
            "c", "cpp", "cc", "cxx", "h", "hpp", "cs", "rb", "php", "swift",
            "r", "m", "mm", "sh", "bash", "zsh", "ps1", "sql", "yaml", "yml",
            "json", "xml", "html", "css", "scss", "sass", "less", "vim",
        ]
    }

    async fn parse(&self, path: &Path, _config: &ParserConfig) -> Result<ParsedDocument> {
        let content = tokio::fs::read_to_string(path).await?;
        let chunks = split_by_blank_lines(&content);

        let metadata = DocumentMeta {
            source_path: path.to_path_buf(),
            doc_type: "code".to_string(),
            file_name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string(),
        };

        Ok(ParsedDocument { chunks, metadata })
    }
}

fn split_by_blank_lines(content: &str) -> Vec<Chunk> {
    let lines: Vec<&str> = content.lines().collect();
    let mut chunks = Vec::new();
    let mut current = String::new();

    for line in &lines {
        if line.trim().is_empty() && !current.is_empty() {
            chunks.push(Chunk {
                content: current.trim().to_string(),
                index: chunks.len(),
            });
            current = String::new();
        } else {
            current.push_str(line);
            current.push('\n');
        }
    }

    if !current.trim().is_empty() {
        chunks.push(Chunk {
            content: current.trim().to_string(),
            index: chunks.len(),
        });
    }

    // If no chunks were created (e.g., no blank lines), treat entire file as one chunk
    if chunks.is_empty() && !content.is_empty() {
        chunks.push(Chunk {
            content: content.to_string(),
            index: 0,
        });
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_by_blank_lines() {
        let text = "fn main() {\n    println!(\"hello\");\n}\n\nfn foo() {\n    42\n}";
        let chunks = split_by_blank_lines(text);
        assert_eq!(chunks.len(), 2);
        assert!(chunks[0].content.contains("main"));
        assert!(chunks[1].content.contains("foo"));
    }

    #[test]
    fn test_no_blank_lines() {
        let text = "line1\nline2\nline3";
        let chunks = split_by_blank_lines(text);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, text);
    }
}
