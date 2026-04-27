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
