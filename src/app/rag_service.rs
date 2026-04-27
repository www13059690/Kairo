use crate::infra::error::Result;
use crate::infra::config::data_dir;
use crate::model::chat::{ChatMessage, Conversation};
use crate::model::config::{EmbeddingConfig, LlmConfig, QdrantConfig, RagConfig};
use crate::provider::embedding::EmbeddingProvider;
use crate::provider::llm::LlmProvider;
use crate::store::client::StoreClient;
use crate::store::vector::{SearchResult, VectorOps};
use std::path::PathBuf;
use tokio::fs;
use tracing::info;

/// Business logic for RAG Q&A.
pub struct RagService {
    client: StoreClient,
    embedding_provider: Box<dyn EmbeddingProvider>,
    llm_provider: Box<dyn LlmProvider>,
    rag_config: RagConfig,
}

impl RagService {
    pub fn new(
        qdrant_config: &QdrantConfig,
        embedding_config: &EmbeddingConfig,
        llm_config: &LlmConfig,
        rag_config: RagConfig,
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
        })
    }

    /// Ask a question and get an answer based on retrieved context.
    pub async fn ask(
        &self,
        collection: &str,
        question: &str,
        conversation: &mut Conversation,
    ) -> Result<(String, Vec<SearchResult>)> {
        // 1. Embed the question
        let query_embedding = self.embedding_provider.embed(&[question]).await?;
        let query_vector = query_embedding.into_iter().next().unwrap_or_default();

        // 2. Search for relevant chunks
        let vector_ops = VectorOps::new(&self.client);
        let results = vector_ops
            .search(collection, query_vector, self.rag_config.top_k)
            .await?;

        info!("检索到 {} 个相关片段", results.len());

        // 3. Build context from search results
        let context = build_context(&results);

        // 4. Build messages for LLM
        let mut messages = vec![ChatMessage::system(&self.rag_config.system_prompt)];
        messages.extend(conversation.messages.clone());
        messages.push(ChatMessage::user(format!(
            "以下是与问题相关的文档片段：\n\n{context}\n\n用户问题：{question}"
        )));

        // 5. Call LLM
        let answer = self.llm_provider.chat(&messages).await?;

        // 6. Update conversation history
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

pub(crate) fn build_context(results: &[SearchResult]) -> String {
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
