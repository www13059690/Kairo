use super::PromptTemplate;
use crate::infra::error::Result;
use crate::model::chat::{ChatMessage, Role};

/// A link discovered from a listing page.
#[derive(Debug, Clone)]
pub struct LinkMeta {
    pub url: String,
    pub title: String,
    pub summary: Option<String>,
}

pub struct FilterInput<'a> {
    pub links: &'a [LinkMeta],
    pub interests: &'a [String],
}

pub struct FilterOutput {
    pub selected_indices: Vec<usize>,
}

pub struct ListingFilterPrompt;

impl PromptTemplate for ListingFilterPrompt {
    type Input<'a> = FilterInput<'a>;
    type Output = FilterOutput;

    fn build_messages(&self, input: &FilterInput<'_>) -> Result<Vec<ChatMessage>> {
        let interests = input
            .interests
            .iter()
            .map(|i| format!("- {i}"))
            .collect::<Vec<_>>()
            .join("\n");

        let links = input
            .links
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let summary = l.summary.as_deref().unwrap_or("");
                format!("[{i}] \"{}\" ({})", l.title, summary)
            })
            .collect::<Vec<_>>()
            .join("\n");

        Ok(vec![
            ChatMessage {
                role: Role::System,
                content: "你是一个内容筛选助手。根据用户感兴趣的主题，从链接列表中选出值得阅读的内容。只返回 JSON 数组，包含被选中链接的索引号。不要解释。".to_string(),
            },
            ChatMessage {
                role: Role::User,
                content: format!("## 感兴趣的主题\n{interests}\n\n## 待筛选的链接\n{links}\n\n请返回被选中链接的索引 JSON 数组:"),
            },
        ])
    }

    fn parse_response(&self, response: &str) -> Result<FilterOutput> {
        let trimmed = response.trim();
        let json_str = if let Some(start) = trimmed.find('[') {
            if let Some(end) = trimmed.rfind(']') {
                &trimmed[start..=end]
            } else {
                trimmed
            }
        } else {
            trimmed
        };

        let indices: Vec<usize> = serde_json::from_str(json_str).unwrap_or_default();
        Ok(FilterOutput {
            selected_indices: indices,
        })
    }
}

/// Fallback: keyword matching when LLM is unavailable.
pub fn keyword_filter(links: &[LinkMeta], interests: &[String]) -> Vec<LinkMeta> {
    links
        .iter()
        .filter(|link| {
            let text = format!(
                "{} {}",
                link.title,
                link.summary.as_deref().unwrap_or("")
            );
            interests
                .iter()
                .any(|interest| text.to_lowercase().contains(&interest.to_lowercase()))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_links() -> Vec<LinkMeta> {
        vec![
            LinkMeta {
                url: "https://example.com/1".to_string(),
                title: "How to learn Rust ownership".to_string(),
                summary: Some("A guide to Rust's ownership system".to_string()),
            },
            LinkMeta {
                url: "https://example.com/2".to_string(),
                title: "Best pizza in Beijing".to_string(),
                summary: Some("Food review".to_string()),
            },
            LinkMeta {
                url: "https://example.com/3".to_string(),
                title: "LLM fine-tuning with LoRA".to_string(),
                summary: Some("Practical guide to fine-tuning LLMs".to_string()),
            },
        ]
    }

    #[test]
    fn test_build_filter_messages_format() {
        let prompt = ListingFilterPrompt;
        let links = sample_links();
        let interests = vec!["Rust".to_string(), "LLM".to_string()];
        let input = FilterInput {
            links: &links,
            interests: &interests,
        };

        let messages = prompt.build_messages(&input).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, Role::System);
        assert_eq!(messages[1].role, Role::User);
        assert!(messages[1].content.contains("- Rust"));
        assert!(messages[1].content.contains("- LLM"));
        assert!(messages[1].content.contains("[0]"));
        assert!(messages[1].content.contains("ownership"));
    }

    #[test]
    fn test_parse_valid_json_response() {
        let prompt = ListingFilterPrompt;
        let output = prompt.parse_response("[0, 2]").unwrap();
        assert_eq!(output.selected_indices, vec![0, 2]);
    }

    #[test]
    fn test_parse_json_with_surrounding_text() {
        let prompt = ListingFilterPrompt;
        let output = prompt.parse_response("Here are the selected links: [0, 2] Done.").unwrap();
        assert_eq!(output.selected_indices, vec![0, 2]);
    }

    #[test]
    fn test_parse_invalid_json_returns_empty() {
        let prompt = ListingFilterPrompt;
        let output = prompt.parse_response("I don't know").unwrap();
        assert!(output.selected_indices.is_empty());
    }

    #[test]
    fn test_keyword_filter_matches() {
        let links = sample_links();
        let interests = vec!["Rust".to_string()];
        let filtered = keyword_filter(&links, &interests);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].title, "How to learn Rust ownership");
    }

    #[test]
    fn test_keyword_filter_case_insensitive() {
        let links = sample_links();
        let interests = vec!["rust".to_string()];
        let filtered = keyword_filter(&links, &interests);
        assert_eq!(filtered.len(), 1);
    }

    #[test]
    fn test_keyword_filter_no_match() {
        let links = sample_links();
        let interests = vec!["quantum physics".to_string()];
        let filtered = keyword_filter(&links, &interests);
        assert!(filtered.is_empty());
    }
}
