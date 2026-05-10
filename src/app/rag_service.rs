use crate::infra::error::{AppError, Result};
use crate::infra::config::data_dir;
use crate::model::chat::{ChatMessage, Conversation};
use crate::model::config::{EmbeddingConfig, LlmConfig, QdrantConfig, RagConfig};
use crate::provider::embedding::EmbeddingProvider;
use crate::provider::llm::recorder::LlmRecorder;
use crate::provider::llm::LlmProvider;
use crate::store::client::StoreClient;
use crate::store::vector::{SearchResult, VectorOps};
use std::path::PathBuf;
use tokio::fs;
use tracing::info;

/// Step: Embed a query string into a vector.
pub async fn embed_query(
    question: &str,
    provider: &dyn EmbeddingProvider,
) -> Result<Vec<f32>> {
    let embeddings = provider.embed(&[question]).await?;
    embeddings
        .into_iter()
        .next()
        .ok_or_else(|| AppError::Embed("No embedding returned".into()))
}

/// Step: Search a collection with a query vector.
pub async fn search(
    collection: &str,
    query_vector: Vec<f32>,
    client: &StoreClient,
    top_k: usize,
) -> Result<Vec<SearchResult>> {
    let vector_ops = VectorOps::new(client);
    vector_ops.search(collection, query_vector, top_k).await
}

/// Step: Build the LLM message list from search results, history, and question.
pub async fn build_messages(
    collection: &str,
    question: &str,
    results: &[SearchResult],
    rag_config: &RagConfig,
) -> Result<Vec<ChatMessage>> {
    let context = build_context(results);
    let history = RagService::load_history(collection).await?;

    let mut messages = vec![ChatMessage::system(&rag_config.system_prompt)];
    messages.extend(history.messages);
    messages.push(ChatMessage::user(format!(
        "以下是与问题相关的文档片段：\n\n{context}\n\n用户问题：{question}"
    )));

    Ok(messages)
}

/// Business logic for RAG Q&A.
pub struct RagService {
    client: StoreClient,
    embedding_provider: Box<dyn EmbeddingProvider>,
    llm_provider: Box<dyn LlmProvider>,
    rag_config: RagConfig,
    recorder: LlmRecorder,
}

impl RagService {
    pub fn new(
        qdrant_config: &QdrantConfig,
        embedding_config: &EmbeddingConfig,
        llm_config: &LlmConfig,
        rag_config: RagConfig,
        recorder: LlmRecorder,
    ) -> Result<Self> {
        let client = StoreClient::new(qdrant_config)?;
        let embedding_provider =
            crate::provider::embedding::create_provider(embedding_config)?;
        let llm_provider = crate::provider::llm::create_provider(llm_config)?;

        Ok(Self {
            client,
            embedding_provider,
            llm_provider,
            rag_config,
            recorder,
        })
    }

    /// Ask a question and get an answer based on retrieved context.
    pub async fn ask(
        &mut self,
        collection: &str,
        question: &str,
        conversation: &mut Conversation,
    ) -> Result<(String, Vec<SearchResult>)> {
        let query_vector = embed_query(question, &*self.embedding_provider).await?;
        let results = search(collection, query_vector, &self.client, self.rag_config.top_k).await?;

        info!("检索到 {} 个相关片段", results.len());

        // Build messages with conversation history (not the shared load_history)
        let context = build_context(&results);
        let mut messages = vec![ChatMessage::system(&self.rag_config.system_prompt)];
        messages.extend(conversation.messages.clone());
        messages.push(ChatMessage::user(format!(
            "以下是与问题相关的文档片段：\n\n{context}\n\n用户问题：{question}"
        )));

        let answer = crate::provider::llm::chat(
            &*self.llm_provider,
            &messages,
            "rag",
            &mut self.recorder,
        )
        .await?;

        conversation.push(ChatMessage::user(question.to_string()));
        conversation.push(ChatMessage::assistant(answer.clone()));

        Ok((answer, results))
    }

    /// Load conversation history from disk.
    pub async fn load_history(collection: &str) -> Result<Conversation> {
        let path = history_path(collection);
        if !path.exists() {
            return Ok(Conversation::default());
        }
        let content = fs::read_to_string(&path).await?;
        let mut messages = Vec::new();
        for line in content.lines() {
            if let Ok(msg) = serde_json::from_str::<ChatMessage>(line) {
                messages.push(msg);
            }
        }
        Ok(Conversation { messages })
    }

    /// Save conversation history to disk.
    pub async fn save_history(collection: &str, conversation: &Conversation) -> Result<()> {
        let path = history_path(collection);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).await?;
        }
        let mut lines = Vec::new();
        for msg in &conversation.messages {
            lines.push(serde_json::to_string(msg)?);
        }
        fs::write(&path, lines.join("\n")).await?;
        Ok(())
    }

    /// Clear conversation history.
    pub async fn clear_history(collection: &str) -> Result<()> {
        let path = history_path(collection);
        if path.exists() {
            fs::remove_file(&path).await?;
        }
        Ok(())
    }
}

fn build_context(results: &[SearchResult]) -> String {
    results
        .iter()
        .enumerate()
        .map(|(i, r)| format!("[{}] 来源: {}\n内容: {}", i + 1, r.file_name, r.text))
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn history_path(collection: &str) -> PathBuf {
    data_dir()
        .join("history")
        .join(format!("{}.jsonl", collection))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_search_result(file_name: &str, text: &str) -> SearchResult {
        SearchResult {
            score: 0.95,
            text: text.to_string(),
            doc_id: "test-doc-id".to_string(),
            chunk_index: 0,
            source_path: format!("/tmp/{}", file_name),
            file_name: file_name.to_string(),
            doc_type: "text".to_string(),
        }
    }

    // --- build_context tests ---

    #[test]
    fn test_build_context_empty_results() {
        let results: Vec<SearchResult> = vec![];
        let ctx = build_context(&results);
        assert_eq!(ctx, "");
    }

    #[test]
    fn test_build_context_single_result() {
        let results = vec![make_search_result("readme.md", "Hello world")];
        let ctx = build_context(&results);
        assert!(ctx.contains("[1]"));
        assert!(ctx.contains("来源: readme.md"));
        assert!(ctx.contains("内容: Hello world"));
    }

    #[test]
    fn test_build_context_multiple_results() {
        let results = vec![
            make_search_result("a.txt", "first chunk"),
            make_search_result("b.txt", "second chunk"),
            make_search_result("c.txt", "third chunk"),
        ];
        let ctx = build_context(&results);
        assert!(ctx.contains("[1] 来源: a.txt"));
        assert!(ctx.contains("内容: first chunk"));
        assert!(ctx.contains("[2] 来源: b.txt"));
        assert!(ctx.contains("内容: second chunk"));
        assert!(ctx.contains("[3] 来源: c.txt"));
        assert!(ctx.contains("内容: third chunk"));
    }

    #[test]
    fn test_build_context_results_separated_by_double_newline() {
        let results = vec![
            make_search_result("a.txt", "chunk1"),
            make_search_result("b.txt", "chunk2"),
        ];
        let ctx = build_context(&results);
        // Should be separated by "\n\n"
        let parts: Vec<&str> = ctx.split("\n\n").collect();
        assert_eq!(parts.len(), 2);
    }

    #[test]
    fn test_build_context_with_chinese_text() {
        let results = vec![make_search_result("文档.md", "你好世界")];
        let ctx = build_context(&results);
        assert!(ctx.contains("你好世界"));
        assert!(ctx.contains("来源: 文档.md"));
    }

    #[test]
    fn test_build_context_with_empty_text() {
        let results = vec![make_search_result("empty.txt", "")];
        let ctx = build_context(&results);
        assert!(ctx.contains("[1] 来源: empty.txt"));
        assert!(ctx.contains("内容: "));
    }

    #[test]
    fn test_build_context_indexing_starts_at_one() {
        let results = vec![
            make_search_result("x.txt", "a"),
            make_search_result("y.txt", "b"),
        ];
        let ctx = build_context(&results);
        // Indices should be 1-based, not 0-based
        assert!(ctx.contains("[1]"));
        assert!(ctx.contains("[2]"));
        assert!(!ctx.contains("[0]"));
    }

    // --- load_history / save_history roundtrip tests ---

    #[tokio::test]
    async fn test_load_history_nonexistent_collection() {
        // A collection name that almost certainly doesn't exist
        let conv = RagService::load_history("__test_nonexistent_collection_12345__")
            .await
            .unwrap();
        assert!(conv.messages.is_empty());
    }

    #[tokio::test]
    async fn test_save_and_load_history_roundtrip() {
        let collection = "__test_save_load_roundtrip__";
        let _ = RagService::clear_history(collection).await;

        let mut conv = Conversation::default();
        conv.push(ChatMessage::user("What is Rust?"));
        conv.push(ChatMessage::assistant("Rust is a systems language."));

        RagService::save_history(collection, &conv).await.unwrap();

        let loaded = RagService::load_history(collection).await.unwrap();
        assert_eq!(loaded.messages.len(), 2);
        assert_eq!(loaded.messages[0].role, crate::model::chat::Role::User);
        assert_eq!(loaded.messages[0].content, "What is Rust?");
        assert_eq!(loaded.messages[1].role, crate::model::chat::Role::Assistant);
        assert_eq!(loaded.messages[1].content, "Rust is a systems language.");

        // Cleanup
        let _ = RagService::clear_history(collection).await;
    }

    #[tokio::test]
    async fn test_save_and_load_empty_history() {
        let collection = "__test_empty_history__";
        let _ = RagService::clear_history(collection).await;

        let conv = Conversation::default();
        RagService::save_history(collection, &conv).await.unwrap();

        let loaded = RagService::load_history(collection).await.unwrap();
        assert!(loaded.messages.is_empty());

        let _ = RagService::clear_history(collection).await;
    }

    #[tokio::test]
    async fn test_clear_history() {
        let collection = "__test_clear_history__";
        let _ = RagService::clear_history(collection).await;

        let mut conv = Conversation::default();
        conv.push(ChatMessage::user("msg"));
        RagService::save_history(collection, &conv).await.unwrap();

        // Verify it exists
        let loaded = RagService::load_history(collection).await.unwrap();
        assert_eq!(loaded.messages.len(), 1);

        // Clear
        RagService::clear_history(collection).await.unwrap();

        // Should be empty after clear
        let loaded = RagService::load_history(collection).await.unwrap();
        assert!(loaded.messages.is_empty());
    }

    #[tokio::test]
    async fn test_clear_history_nonexistent() {
        // Clearing a nonexistent history should succeed without error
        let result = RagService::clear_history("__test_clear_nonexistent__").await;
        assert!(result.is_ok());
    }

    // --- build_messages tests (with mocked file system via temp history) ---

    #[tokio::test]
    async fn test_build_messages_no_history() {
        let collection = "__test_build_messages_no_history__";
        let _ = RagService::clear_history(collection).await;

        let results = vec![make_search_result("doc.md", "context text")];
        let rag_config = RagConfig {
            top_k: 5,
            system_prompt: "You are helpful.".to_string(),
        };

        let messages = build_messages(collection, "What is X?", &results, &rag_config)
            .await
            .unwrap();

        // Should have: system + user (no history)
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, crate::model::chat::Role::System);
        assert_eq!(messages[0].content, "You are helpful.");
        assert_eq!(messages[1].role, crate::model::chat::Role::User);
        assert!(messages[1].content.contains("context text"));
        assert!(messages[1].content.contains("What is X?"));

        let _ = RagService::clear_history(collection).await;
    }

    #[tokio::test]
    async fn test_build_messages_with_history() {
        let collection = "__test_build_messages_with_history__";
        let _ = RagService::clear_history(collection).await;

        // Save some history
        let mut conv = Conversation::default();
        conv.push(ChatMessage::user("previous question"));
        conv.push(ChatMessage::assistant("previous answer"));
        RagService::save_history(collection, &conv).await.unwrap();

        let results = vec![make_search_result("doc.md", "ctx")];
        let rag_config = RagConfig {
            top_k: 5,
            system_prompt: "sys".to_string(),
        };

        let messages = build_messages(collection, "new question", &results, &rag_config)
            .await
            .unwrap();

        // Should have: system + 2 history messages + user
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[0].role, crate::model::chat::Role::System);
        assert_eq!(messages[1].role, crate::model::chat::Role::User);
        assert_eq!(messages[1].content, "previous question");
        assert_eq!(messages[2].role, crate::model::chat::Role::Assistant);
        assert_eq!(messages[2].content, "previous answer");
        assert_eq!(messages[3].role, crate::model::chat::Role::User);
        assert!(messages[3].content.contains("new question"));

        let _ = RagService::clear_history(collection).await;
    }

    #[tokio::test]
    async fn test_build_messages_empty_results() {
        let collection = "__test_build_messages_empty_results__";
        let _ = RagService::clear_history(collection).await;

        let results: Vec<SearchResult> = vec![];
        let rag_config = RagConfig {
            top_k: 5,
            system_prompt: "sys".to_string(),
        };

        let messages = build_messages(collection, "question?", &results, &rag_config)
            .await
            .unwrap();

        assert_eq!(messages.len(), 2);
        // The context section should be empty
        let user_msg = &messages[1].content;
        assert!(user_msg.contains("question?"));

        let _ = RagService::clear_history(collection).await;
    }
}
