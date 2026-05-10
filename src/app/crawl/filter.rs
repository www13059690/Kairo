use crate::infra::error::Result;
use crate::model::config::LinkMeta;
use crate::prompt::listing_filter::{keyword_filter, FilterInput, ListingFilterPrompt};
use crate::prompt::PromptTemplate;
use crate::provider::llm::LlmProvider;
use crate::provider::llm::recorder::LlmRecorder;
use async_trait::async_trait;

#[async_trait]
pub trait ContentFilter: Send + Sync {
    async fn filter(
        &self,
        links: &[LinkMeta],
        interests: &[String],
        recorder: &mut LlmRecorder,
    ) -> Result<Vec<LinkMeta>>;
}

pub struct LlmContentFilter {
    llm: Box<dyn LlmProvider>,
    prompt: ListingFilterPrompt,
}

impl LlmContentFilter {
    pub fn new(llm: Box<dyn LlmProvider>) -> Self {
        Self {
            llm,
            prompt: ListingFilterPrompt,
        }
    }
}

#[async_trait]
impl ContentFilter for LlmContentFilter {
    async fn filter(
        &self,
        links: &[LinkMeta],
        interests: &[String],
        recorder: &mut LlmRecorder,
    ) -> Result<Vec<LinkMeta>> {
        let input = FilterInput { links, interests };
        let messages = self.prompt.build_messages(&input)?;
        let response = crate::provider::llm::chat(
            &*self.llm,
            &messages,
            "crawl",
            recorder,
        )
        .await?;

        match self.prompt.parse_response(&response) {
            Ok(output) if !output.selected_indices.is_empty() => {
                Ok(output
                    .selected_indices
                    .into_iter()
                    .filter_map(|i| links.get(i).cloned())
                    .collect())
            }
            _ => Ok(keyword_filter(links, interests)),
        }
    }
}

/// Filter with LLM, falling back to keyword matching on error.
///
/// Two-layer fallback design:
/// - `LlmContentFilter::filter` handles parse/empty failures internally (LLM responded with bad data)
/// - This function adds a second safety net for LLM errors (LLM unavailable) and empty final results
pub async fn filter_with_fallback(
    filter: &dyn ContentFilter,
    links: &[LinkMeta],
    interests: &[String],
    recorder: &mut LlmRecorder,
) -> Vec<LinkMeta> {
    match filter.filter(links, interests, recorder).await {
        Ok(filtered) if !filtered.is_empty() => filtered,
        _ => keyword_filter(links, interests),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::error::{AppError, Result};
    use crate::model::chat::ChatMessage;
    use crate::provider::llm::recorder::LlmRecorder;

    /// A mock LLM that returns a fixed response.
    struct MockLlm {
        response: String,
    }

    #[async_trait]
    impl LlmProvider for MockLlm {
        async fn chat(&self, _messages: &[ChatMessage]) -> Result<String> {
            Ok(self.response.clone())
        }
        fn name(&self) -> &str {
            "mock"
        }
    }

    /// A mock LLM that always errors.
    struct FailingLlm;

    #[async_trait]
    impl LlmProvider for FailingLlm {
        async fn chat(&self, _messages: &[ChatMessage]) -> Result<String> {
            Err(AppError::Unknown("LLM unavailable".to_string()))
        }
        fn name(&self) -> &str {
            "failing"
        }
    }

    fn test_recorder() -> LlmRecorder {
        let dir = std::env::temp_dir().join(format!("kairo_filter_test_{}", std::process::id()));
        LlmRecorder::new(dir, 1024, 10).unwrap()
    }

    fn sample_links() -> Vec<LinkMeta> {
        vec![
            LinkMeta {
                url: "https://example.com/1".to_string(),
                title: "Rust ownership guide".to_string(),
                summary: Some("Learn Rust".to_string()),
            },
            LinkMeta {
                url: "https://example.com/2".to_string(),
                title: "Pizza review".to_string(),
                summary: Some("Food".to_string()),
            },
        ]
    }

    #[tokio::test]
    async fn test_llm_filter_selects_by_index() {
        let mock = MockLlm {
            response: "[0]".to_string(),
        };
        let filter = LlmContentFilter::new(Box::new(mock));
        let links = sample_links();
        let interests = vec!["Rust".to_string()];

        let result = filter.filter(&links, &interests, &mut test_recorder()).await.unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].title, "Rust ownership guide");
    }

    #[tokio::test]
    async fn test_llm_filter_fallback_on_empty_response() {
        let mock = MockLlm {
            response: "[]".to_string(),
        };
        let filter = LlmContentFilter::new(Box::new(mock));
        let links = sample_links();
        let interests = vec!["Rust".to_string()];

        let result = filter.filter(&links, &interests, &mut test_recorder()).await.unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].title, "Rust ownership guide");
    }

    #[tokio::test]
    async fn test_llm_filter_fallback_on_malformed_response() {
        let mock = MockLlm {
            response: "I cannot help with that".to_string(),
        };
        let filter = LlmContentFilter::new(Box::new(mock));
        let links = sample_links();
        let interests = vec!["Rust".to_string()];

        let result = filter.filter(&links, &interests, &mut test_recorder()).await.unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].title, "Rust ownership guide");
    }

    #[tokio::test]
    async fn test_filter_with_fallback_on_llm_error() {
        let links = sample_links();
        let interests = vec!["Rust".to_string()];
        let filter = LlmContentFilter::new(Box::new(FailingLlm));
        let result = filter_with_fallback(&filter, &links, &interests, &mut test_recorder()).await;
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].title, "Rust ownership guide");
    }
}
