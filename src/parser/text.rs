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

/// Split text into overlapping chunks (character-based, safe for CJK/UTF-8).
pub fn chunk_text(text: &str, chunk_size: usize, chunk_overlap: usize) -> Vec<Chunk> {
    if text.is_empty() {
        return Vec::new();
    }
    // Overlap >= chunk_size doesn't make sense; return entire text as one chunk.
    if chunk_overlap >= chunk_size {
        return vec![Chunk {
            content: text.to_string(),
            index: 0,
        }];
    }
    let chars: Vec<char> = text.chars().collect();
    let text_len = chars.len();
    let mut chunks = Vec::new();
    let mut start = 0;
    let step = chunk_size - chunk_overlap;

    while start < text_len {
        let end = (start + chunk_size).min(text_len);
        let chunk_content: String = chars[start..end].iter().collect();
        chunks.push(Chunk {
            content: chunk_content,
            index: chunks.len(),
        });
        if end >= text_len {
            break;
        }
        start += step;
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
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].content, "abcdefghij");
        assert_eq!(chunks[1].content, "ijklmnopqr");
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

    #[test]
    fn test_chunk_text_chinese() {
        // Each Chinese char is 3 bytes in UTF-8, but 1 char
        let text = "你好世界测试文本"; // 8 chars
        let chunks = chunk_text(text, 3, 1);
        assert_eq!(chunks.len(), 4);
        assert_eq!(chunks[0].content, "你好世");
        assert_eq!(chunks[1].content, "世界测");
        assert_eq!(chunks[2].content, "测试文");
        assert_eq!(chunks[3].content, "文本");
    }

    // --- Edge case: single character ---
    #[test]
    fn test_chunk_text_single_char() {
        let chunks = chunk_text("x", 10, 2);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, "x");
        assert_eq!(chunks[0].index, 0);
    }

    #[test]
    fn test_chunk_text_single_char_with_chunk_size_one() {
        let chunks = chunk_text("abc", 1, 0);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].content, "a");
        assert_eq!(chunks[1].content, "b");
        assert_eq!(chunks[2].content, "c");
        assert_eq!(chunks[0].index, 0);
        assert_eq!(chunks[1].index, 1);
        assert_eq!(chunks[2].index, 2);
    }

    // --- Edge case: very long text ---
    #[test]
    fn test_chunk_text_very_long() {
        let text: String = "a".repeat(100_000);
        let chunks = chunk_text(&text, 1000, 100);
        assert!(chunks.len() > 1);
        // First chunk should be 1000 chars
        assert_eq!(chunks[0].content.len(), 1000);
        // All indices should be sequential
        for (i, chunk) in chunks.iter().enumerate() {
            assert_eq!(chunk.index, i);
        }
        // Last chunk may be shorter
        let total_chars: usize = chunks.iter().map(|c| c.content.chars().count()).sum();
        assert!(total_chars >= 100_000);
    }

    // --- Edge case: text with only whitespace ---
    #[test]
    fn test_chunk_text_only_whitespace() {
        let text = "   \n\t  \n   ";
        // 11 chars total, chunk_size=10, overlap=2 → step=8
        // [0..10) = "   \n\t  \n  ", [8..11) = "   "
        let chunks = chunk_text(text, 10, 2);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].content, "   \n\t  \n  "); // 10 chars
        assert_eq!(chunks[1].content, "   "); // 3 chars (chars 8..11)
    }

    // --- Edge case: mixed CJK and ASCII ---
    #[test]
    fn test_chunk_text_mixed_cjk_ascii() {
        let text = "Hello你好World世界";
        // 14 chars: H,e,l,l,o,你,好,W,o,r,l,d,世,界
        let chunks = chunk_text(text, 5, 1);
        // step = 5 - 1 = 4
        // [0..5) = "Hello", [4..9) = "o你好Wo", [8..13) = "orld世", [12..14) = "世界"
        assert_eq!(chunks.len(), 4);
        assert_eq!(chunks[0].content, "Hello");
        assert_eq!(chunks[1].content, "o你好Wo");
        assert_eq!(chunks[2].content, "orld世");
        assert_eq!(chunks[3].content, "世界");
    }

    // --- Edge case: chunk_size = 1 with overlap = 0 ---
    #[test]
    fn test_chunk_text_chunk_size_one_no_overlap() {
        let text = "xyz";
        let chunks = chunk_text(text, 1, 0);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].content, "x");
        assert_eq!(chunks[1].content, "y");
        assert_eq!(chunks[2].content, "z");
    }

    // --- Edge case: chunk_size equal to text length ---
    #[test]
    fn test_chunk_text_exactly_fits_one_chunk() {
        let text = "abcdefghij"; // 10 chars
        let chunks = chunk_text(text, 10, 2);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, "abcdefghij");
    }

    #[test]
    fn test_chunk_text_exactly_fits_one_chunk_with_overlap() {
        let text = "abcde"; // 5 chars
        let chunks = chunk_text(text, 5, 3);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, "abcde");
    }

    // --- Edge case: overlap >= chunk_size (degenerate) ---
    #[test]
    fn test_chunk_text_overlap_equals_chunk_size() {
        // When overlap == chunk_size, step = 0, but code has `if start >= end { start = end; }`
        let text = "abcdef";
        let chunks = chunk_text(text, 3, 3);
        // step = 3 - 3 = 0, but start >= end guard prevents infinite loop
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, "abcdef");
    }

    #[test]
    fn test_chunk_text_overlap_greater_than_chunk_size() {
        // overlap > chunk_size: step would underflow, but saturating_sub handles it
        let text = "abcdef";
        let chunks = chunk_text(text, 2, 5);
        // step = 2.saturating_sub(5) = 0, then start >= end guard
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, "abcdef");
    }

    // --- Edge case: text with newlines ---
    #[test]
    fn test_chunk_text_with_newlines() {
        let text = "line1\nline2\nline3\n";
        let chunks = chunk_text(text, 100, 0);
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].content, text);
    }

    // --- Edge case: two chunks with no overlap ---
    #[test]
    fn test_chunk_text_two_chunks_no_overlap() {
        let text = "abcdefghij";
        let chunks = chunk_text(text, 5, 0);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0].content, "abcde");
        assert_eq!(chunks[1].content, "fghij");
    }

    // --- Edge case: emoji and multi-byte chars ---
    #[test]
    fn test_chunk_text_emoji() {
        // Emoji are single chars but multi-byte in UTF-8
        let text = "a你好b世界c";
        let chunks = chunk_text(text, 3, 0);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].content, "a你好");
        assert_eq!(chunks[1].content, "b世界");
        assert_eq!(chunks[2].content, "c");
    }

    // --- Verify chunk indices are always sequential ---
    #[test]
    fn test_chunk_text_indices_sequential() {
        let text = "The quick brown fox jumps over the lazy dog. ";
        let text = text.repeat(10);
        let chunks = chunk_text(&text, 20, 5);
        for (i, chunk) in chunks.iter().enumerate() {
            assert_eq!(chunk.index, i, "Chunk index mismatch at position {}", i);
        }
    }
}
