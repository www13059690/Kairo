use crate::app::crawl::extractor::ExtractedPage;
use crate::app::crawl_service::{sanitize_dir_name, sanitize_filename};
use crate::infra::error::Result;
use crate::model::config::Source;
use async_trait::async_trait;
use std::path::{Path, PathBuf};

#[async_trait]
pub trait PageStore: Send + Sync {
    async fn save(&self, source: &Source, page: &ExtractedPage) -> Result<PathBuf>;
}

pub struct MarkdownFileStore {
    output_dir: String,
}

impl MarkdownFileStore {
    pub fn new(output_dir: String) -> Self {
        Self { output_dir }
    }
}

#[async_trait]
impl PageStore for MarkdownFileStore {
    async fn save(&self, source: &Source, page: &ExtractedPage) -> Result<PathBuf> {
        let dir_name = sanitize_dir_name(&source.name);
        let file_name = sanitize_filename(&page.title);
        let output_dir = Path::new(&self.output_dir).join(dir_name);
        tokio::fs::create_dir_all(&output_dir).await?;

        let file_path = output_dir.join(format!("{file_name}.md"));
        tokio::fs::write(&file_path, &page.markdown).await?;

        Ok(file_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::Source;

    #[tokio::test]
    async fn test_markdown_file_store_saves_under_source_dir() {
        let dir = std::env::temp_dir().join("p_rag_crawl_store_test");
        let _ = std::fs::remove_dir_all(&dir);

        let store = MarkdownFileStore::new(dir.to_string_lossy().to_string());
        let source = Source::new("Private Wiki", "https://wiki.example.com/page");
        let page = ExtractedPage {
            title: "Hello World!".to_string(),
            markdown: "# Hello\n\nWorld".to_string(),
            links: Vec::new(),
        };

        let path = store.save(&source, &page).await.unwrap();
        assert!(path.ends_with("private-wiki/hello-world.md"));
        assert_eq!(
            tokio::fs::read_to_string(&path).await.unwrap(),
            "# Hello\n\nWorld"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
