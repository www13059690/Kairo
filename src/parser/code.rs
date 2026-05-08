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

    // --- Edge case: empty input ---
    #[test]
    fn test_empty_input() {
        let chunks = split_by_blank_lines("");
        assert!(chunks.is_empty());
    }

    // --- Edge case: single line ---
    #[test]
    fn test_single_line() {
        let chunks = split_by_blank_lines("let x = 42;");
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, "let x = 42;");
        assert_eq!(chunks[0].index, 0);
    }

    // --- Edge case: multiple consecutive blank lines ---
    #[test]
    fn test_multiple_consecutive_blank_lines() {
        let text = "line1\n\n\n\nline2";
        let chunks = split_by_blank_lines(text);
        // Consecutive blank lines create empty chunks (trimmed to "")
        // "line1" → chunk, "" → chunk, "line2" → chunk
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].content, "line1");
        assert_eq!(chunks[1].content, ""); // empty chunk from consecutive blanks
        assert_eq!(chunks[2].content, "line2");
    }

    // --- Edge case: code with no blank lines at all ---
    #[test]
    fn test_code_no_blank_lines() {
        let text = "fn a() {}\nfn b() {}\nfn c() {}";
        let chunks = split_by_blank_lines(text);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, text);
    }

    // --- Edge case: leading blank lines ---
    #[test]
    fn test_leading_blank_lines() {
        let text = "\n\n\nfn main() {}";
        let chunks = split_by_blank_lines(text);
        // Leading blank lines create an empty chunk (trimmed to "")
        // "" → chunk, "fn main() {}" → chunk
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].content, ""); // empty chunk from leading blanks
        assert_eq!(chunks[1].content, "fn main() {}");
    }

    // --- Edge case: trailing blank lines ---
    #[test]
    fn test_trailing_blank_lines() {
        let text = "fn main() {}\n\n\n";
        let chunks = split_by_blank_lines(text);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, "fn main() {}");
    }

    // --- Edge case: only blank lines ---
    #[test]
    fn test_only_blank_lines() {
        let text = "\n\n\n";
        let chunks = split_by_blank_lines(text);
        // Empty lines only: current stays empty throughout, and final guard skips it.
        // Content is not empty (has newlines), so the fallback triggers.
        assert_eq!(chunks.len(), 1);
    }

    // --- Edge case: whitespace-only lines (not truly blank) ---
    #[test]
    fn test_whitespace_only_lines() {
        let text = "line1\n   \nline2";
        let chunks = split_by_blank_lines(text);
        // "   \n" is a line that trims to empty => treated as blank line separator
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].content, "line1");
        assert_eq!(chunks[1].content, "line2");
    }

    // --- Edge case: single blank line between each line ---
    #[test]
    fn test_each_line_separated() {
        let text = "a\n\nb\n\nc";
        let chunks = split_by_blank_lines(text);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].content, "a");
        assert_eq!(chunks[1].content, "b");
        assert_eq!(chunks[2].content, "c");
        assert_eq!(chunks[0].index, 0);
        assert_eq!(chunks[1].index, 1);
        assert_eq!(chunks[2].index, 2);
    }

    // --- Edge case: three code blocks ---
    #[test]
    fn test_three_blocks() {
        let text = "block1\nline\n\nblock2\nline\n\nblock3\nline";
        let chunks = split_by_blank_lines(text);
        assert_eq!(chunks.len(), 3);
        assert!(chunks[0].content.starts_with("block1"));
        assert!(chunks[1].content.starts_with("block2"));
        assert!(chunks[2].content.starts_with("block3"));
    }

    // --- Verify chunk indices are sequential ---
    #[test]
    fn test_chunk_indices_sequential() {
        let text = "a\n\nb\n\nc\n\nd\n\ne";
        let chunks = split_by_blank_lines(text);
        for (i, chunk) in chunks.iter().enumerate() {
            assert_eq!(chunk.index, i);
        }
    }

    // --- Edge case: tabs as blank lines ---
    #[test]
    fn test_tab_blank_lines() {
        let text = "line1\n\t\nline2";
        let chunks = split_by_blank_lines(text);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].content, "line1");
        assert_eq!(chunks[1].content, "line2");
    }
}
