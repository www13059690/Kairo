use serde::{Deserialize, Serialize};

/// Top-level application configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub qdrant: QdrantConfig,
    #[serde(default)]
    pub embedding: EmbeddingConfig,
    #[serde(default)]
    pub llm: LlmConfig,
    #[serde(default)]
    pub vision: VisionConfig,
    #[serde(default)]
    pub parser: ParserConfig,
    #[serde(default)]
    pub rag: RagConfig,
    #[serde(default)]
    pub history: HistoryConfig,
    #[serde(default)]
    pub crawl: CrawlConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            qdrant: QdrantConfig::default(),
            embedding: EmbeddingConfig::default(),
            llm: LlmConfig::default(),
            vision: VisionConfig::default(),
            parser: ParserConfig::default(),
            rag: RagConfig::default(),
            history: HistoryConfig::default(),
            crawl: CrawlConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct QdrantConfig {
    pub url: String,
    pub api_key: Option<String>,
}

impl Default for QdrantConfig {
    fn default() -> Self {
        Self {
            url: "http://localhost:6334".to_string(),
            api_key: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EmbeddingConfig {
    pub provider: String,
    pub api_key: Option<String>,
    pub model: String,
    pub base_url: Option<String>,
}

impl Default for EmbeddingConfig {
    fn default() -> Self {
        Self {
            provider: "openai".to_string(),
            api_key: None,
            model: "text-embedding-3-small".to_string(),
            base_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LlmConfig {
    pub provider: String,
    pub api_key: Option<String>,
    pub model: String,
    pub base_url: Option<String>,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            provider: "openai".to_string(),
            api_key: None,
            model: "gpt-4o".to_string(),
            base_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VisionConfig {
    pub provider: String,
    pub api_key: Option<String>,
    pub model: String,
    pub base_url: Option<String>,
}

impl Default for VisionConfig {
    fn default() -> Self {
        Self {
            provider: "openai".to_string(),
            api_key: None,
            model: "gpt-4o".to_string(),
            base_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ParserConfig {
    pub chunk_size: usize,
    pub chunk_overlap: usize,
}

impl Default for ParserConfig {
    fn default() -> Self {
        Self {
            chunk_size: 1000,
            chunk_overlap: 200,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RagConfig {
    pub top_k: usize,
    pub system_prompt: String,
}

impl Default for RagConfig {
    fn default() -> Self {
        Self {
            top_k: 5,
            system_prompt: "你是一个基于文档的问答助手。请根据以下相关文档片段回答用户问题。如果文档中没有相关信息，请明确说明。不要编造信息。".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryConfig {
    pub max_messages: usize,
}

impl Default for HistoryConfig {
    fn default() -> Self {
        Self { max_messages: 20 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CrawlConfig {
    pub output_dir: String,
    pub timeout: u64,
    pub delay_ms: u64,
    pub user_agent: String,
}

impl Default for CrawlConfig {
    fn default() -> Self {
        Self {
            output_dir: "data/crawled".to_string(),
            timeout: 30,
            delay_ms: 1000,
            user_agent: "kairo/0.1.0".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FetcherKind {
    Http,
    CrwRenderer,
    CrwServer,
    BrowserProfile,
}

impl Default for FetcherKind {
    fn default() -> Self {
        Self::Http
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ExtractorKind {
    Crw,
}

impl Default for ExtractorKind {
    fn default() -> Self {
        Self::Crw
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum AuthConfig {
    None,
    Cookie {
        env: String,
    },
    Headers {
        headers: std::collections::BTreeMap<String, String>,
    },
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self::None
    }
}

fn default_only_main_content() -> Option<bool> {
    Some(true)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub fetcher: FetcherKind,
    #[serde(default)]
    pub extractor: ExtractorKind,
    #[serde(default)]
    pub auth: AuthConfig,
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub xpath: Option<String>,
    #[serde(default = "default_only_main_content")]
    pub only_main_content: Option<bool>,
    #[serde(default)]
    pub include_tags: Vec<String>,
    #[serde(default)]
    pub exclude_tags: Vec<String>,
}

impl Source {
    pub fn new(name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            fetcher: FetcherKind::default(),
            extractor: ExtractorKind::default(),
            auth: AuthConfig::default(),
            selector: None,
            xpath: None,
            only_main_content: default_only_main_content(),
            include_tags: Vec::new(),
            exclude_tags: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourcesConfig {
    pub sources: Vec<Source>,
}

impl Default for SourcesConfig {
    fn default() -> Self {
        Self {
            sources: vec![Source::new("Rust语言中文社区", "https://rustcc.cn/")],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_source_minimal_defaults() {
        let toml_str = r#"
name = "Rust Blog"
url = "https://blog.rust-lang.org"
"#;
        let source: Source = toml::from_str(toml_str).unwrap();
        assert_eq!(source.name, "Rust Blog");
        assert_eq!(source.url, "https://blog.rust-lang.org");
        assert_eq!(source.fetcher, FetcherKind::Http);
        assert_eq!(source.extractor, ExtractorKind::Crw);
        assert_eq!(source.auth, AuthConfig::None);
        assert!(source.selector.is_none());
        assert!(source.xpath.is_none());
        assert_eq!(source.only_main_content, Some(true));
        assert!(source.include_tags.is_empty());
        assert!(source.exclude_tags.is_empty());
    }

    #[test]
    fn test_source_cookie_auth_deserializes() {
        let toml_str = r#"
name = "Private Wiki"
url = "https://wiki.example.com/page"
fetcher = "http"
extractor = "crw"
selector = "main"

[auth]
type = "cookie"
env = "PRIVATE_WIKI_COOKIE"
"#;
        let source: Source = toml::from_str(toml_str).unwrap();
        assert_eq!(source.fetcher, FetcherKind::Http);
        assert_eq!(source.extractor, ExtractorKind::Crw);
        assert_eq!(source.selector.as_deref(), Some("main"));
        assert_eq!(
            source.auth,
            AuthConfig::Cookie {
                env: "PRIVATE_WIKI_COOKIE".to_string()
            }
        );
    }

    #[test]
    fn test_source_headers_auth_deserializes() {
        let toml_str = r#"
name = "Private Docs"
url = "https://docs.example.com/private"

[auth]
type = "headers"

[auth.headers]
Authorization = "Bearer ${DOCS_TOKEN}"
X-API-Key = "${DOCS_API_KEY}"
"#;
        let source: Source = toml::from_str(toml_str).unwrap();
        match source.auth {
            AuthConfig::Headers { headers } => {
                assert_eq!(
                    headers.get("Authorization").map(String::as_str),
                    Some("Bearer ${DOCS_TOKEN}")
                );
                assert_eq!(
                    headers.get("X-API-Key").map(String::as_str),
                    Some("${DOCS_API_KEY}")
                );
            }
            other => panic!("expected headers auth, got {other:?}"),
        }
    }

    #[test]
    fn test_sources_config_keeps_old_format() {
        let toml_str = r#"
[[sources]]
name = "Rust Blog"
url = "https://blog.rust-lang.org"
"#;
        let config: SourcesConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.sources.len(), 1);
        assert_eq!(config.sources[0].fetcher, FetcherKind::Http);
        assert_eq!(config.sources[0].auth, AuthConfig::None);
    }
}
