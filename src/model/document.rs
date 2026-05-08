use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A chunk of text extracted from a document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chunk {
    pub content: String,
    pub index: usize,
}

/// Metadata about a parsed document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentMeta {
    pub source_path: PathBuf,
    pub doc_type: String,
    pub file_name: String,
}

/// Result of parsing a document — a list of chunks plus metadata.
#[derive(Debug, Clone, Serialize)]
pub struct ParsedDocument {
    pub chunks: Vec<Chunk>,
    pub metadata: DocumentMeta,
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- Chunk tests ---

    #[test]
    fn test_chunk_creation() {
        let chunk = Chunk {
            content: "Hello, world!".to_string(),
            index: 0,
        };
        assert_eq!(chunk.content, "Hello, world!");
        assert_eq!(chunk.index, 0);
    }

    #[test]
    fn test_chunk_with_empty_content() {
        let chunk = Chunk {
            content: String::new(),
            index: 5,
        };
        assert!(chunk.content.is_empty());
        assert_eq!(chunk.index, 5);
    }

    #[test]
    fn test_chunk_clone() {
        let chunk = Chunk {
            content: "test".to_string(),
            index: 2,
        };
        let cloned = chunk.clone();
        assert_eq!(cloned.content, "test");
        assert_eq!(cloned.index, 2);
    }

    #[test]
    fn test_chunk_debug() {
        let chunk = Chunk {
            content: "debug test".to_string(),
            index: 1,
        };
        let debug_str = format!("{:?}", chunk);
        assert!(debug_str.contains("debug test"));
        assert!(debug_str.contains("1"));
    }

    #[test]
    fn test_chunk_json_roundtrip() {
        let chunk = Chunk {
            content: "round trip".to_string(),
            index: 3,
        };
        let json = serde_json::to_string(&chunk).unwrap();
        let deserialized: Chunk = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.content, "round trip");
        assert_eq!(deserialized.index, 3);
    }

    // --- DocumentMeta tests ---

    #[test]
    fn test_document_meta_creation() {
        let meta = DocumentMeta {
            source_path: PathBuf::from("/tmp/test.txt"),
            doc_type: "text".to_string(),
            file_name: "test.txt".to_string(),
        };
        assert_eq!(meta.source_path, PathBuf::from("/tmp/test.txt"));
        assert_eq!(meta.doc_type, "text");
        assert_eq!(meta.file_name, "test.txt");
    }

    #[test]
    fn test_document_meta_clone() {
        let meta = DocumentMeta {
            source_path: PathBuf::from("/a/b.rs"),
            doc_type: "code".to_string(),
            file_name: "b.rs".to_string(),
        };
        let cloned = meta.clone();
        assert_eq!(cloned.source_path, meta.source_path);
        assert_eq!(cloned.doc_type, meta.doc_type);
        assert_eq!(cloned.file_name, meta.file_name);
    }

    #[test]
    fn test_document_meta_json_roundtrip() {
        let meta = DocumentMeta {
            source_path: PathBuf::from("/docs/readme.md"),
            doc_type: "text".to_string(),
            file_name: "readme.md".to_string(),
        };
        let json = serde_json::to_string(&meta).unwrap();
        let deserialized: DocumentMeta = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.source_path, PathBuf::from("/docs/readme.md"));
        assert_eq!(deserialized.doc_type, "text");
        assert_eq!(deserialized.file_name, "readme.md");
    }

    // --- ParsedDocument tests ---

    #[test]
    fn test_parsed_document_creation() {
        let doc = ParsedDocument {
            chunks: vec![
                Chunk {
                    content: "chunk 1".to_string(),
                    index: 0,
                },
                Chunk {
                    content: "chunk 2".to_string(),
                    index: 1,
                },
            ],
            metadata: DocumentMeta {
                source_path: PathBuf::from("/tmp/doc.txt"),
                doc_type: "text".to_string(),
                file_name: "doc.txt".to_string(),
            },
        };
        assert_eq!(doc.chunks.len(), 2);
        assert_eq!(doc.chunks[0].content, "chunk 1");
        assert_eq!(doc.chunks[1].content, "chunk 2");
        assert_eq!(doc.metadata.file_name, "doc.txt");
    }

    #[test]
    fn test_parsed_document_empty_chunks() {
        let doc = ParsedDocument {
            chunks: vec![],
            metadata: DocumentMeta {
                source_path: PathBuf::from("/tmp/empty.txt"),
                doc_type: "text".to_string(),
                file_name: "empty.txt".to_string(),
            },
        };
        assert!(doc.chunks.is_empty());
        assert_eq!(doc.metadata.doc_type, "text");
    }

    #[test]
    fn test_parsed_document_clone() {
        let doc = ParsedDocument {
            chunks: vec![Chunk {
                content: "original".to_string(),
                index: 0,
            }],
            metadata: DocumentMeta {
                source_path: PathBuf::from("/x"),
                doc_type: "code".to_string(),
                file_name: "x".to_string(),
            },
        };
        let cloned = doc.clone();
        assert_eq!(cloned.chunks.len(), 1);
        assert_eq!(cloned.chunks[0].content, "original");
    }

    #[test]
    fn test_parsed_document_debug() {
        let doc = ParsedDocument {
            chunks: vec![Chunk {
                content: "debug".to_string(),
                index: 0,
            }],
            metadata: DocumentMeta {
                source_path: PathBuf::from("/test"),
                doc_type: "text".to_string(),
                file_name: "test".to_string(),
            },
        };
        let debug_str = format!("{:?}", doc);
        assert!(debug_str.contains("debug"));
        assert!(debug_str.contains("ParsedDocument"));
    }

    #[test]
    fn test_parsed_document_serialization() {
        let doc = ParsedDocument {
            chunks: vec![
                Chunk {
                    content: "first".to_string(),
                    index: 0,
                },
                Chunk {
                    content: "second".to_string(),
                    index: 1,
                },
            ],
            metadata: DocumentMeta {
                source_path: PathBuf::from("/data/file.pdf"),
                doc_type: "pdf".to_string(),
                file_name: "file.pdf".to_string(),
            },
        };
        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains("first"));
        assert!(json.contains("second"));
        assert!(json.contains("file.pdf"));
        assert!(json.contains("pdf"));
    }
}
