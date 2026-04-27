use crate::infra::error::{AppError, Result};
use crate::store::client::StoreClient;
use qdrant_client::qdrant::{
    PointStruct, ScoredPoint, SearchPoints, UpsertPointsBuilder, Value,
};
use serde::Serialize;
use uuid::Uuid;

/// Vector operations: upsert and search.
pub struct VectorOps<'a> {
    client: &'a StoreClient,
}

impl<'a> VectorOps<'a> {
    pub fn new(client: &'a StoreClient) -> Self {
        Self { client }
    }

    /// Upsert document chunks into a collection.
    /// Each chunk becomes a point with the given vector and payload.
    pub async fn upsert_chunks(
        &self,
        collection: &str,
        doc_id: Uuid,
        chunks: Vec<ChunkData>,
    ) -> Result<()> {
        let points: Vec<PointStruct> = chunks
            .into_iter()
            .map(|chunk| {
                let mut payload = std::collections::HashMap::new();
                payload.insert("text".to_string(), Value::from(chunk.text));
                payload.insert("doc_id".to_string(), Value::from(doc_id.to_string()));
                payload.insert(
                    "chunk_index".to_string(),
                    Value::from(chunk.index as i64),
                );
                payload.insert(
                    "source_path".to_string(),
                    Value::from(chunk.source_path),
                );
                payload.insert("file_name".to_string(), Value::from(chunk.file_name));
                payload.insert("doc_type".to_string(), Value::from(chunk.doc_type));

                PointStruct::new(Uuid::new_v4().to_string(), chunk.vector, payload)
            })
            .collect();

        self.client
            .inner()
            .upsert_points(UpsertPointsBuilder::new(collection, points))
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        Ok(())
    }

    /// Search for similar vectors in a collection.
    pub async fn search(
        &self,
        collection: &str,
        vector: Vec<f32>,
        top_k: usize,
    ) -> Result<Vec<SearchResult>> {
        let search_result = self
            .client
            .inner()
            .search_points(SearchPoints {
                collection_name: collection.to_string(),
                vector,
                limit: top_k as u64,
                with_payload: Some(true.into()),
                ..Default::default()
            })
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        let results = search_result
            .result
            .into_iter()
            .map(|point| SearchResult {
                score: point.score,
                text: get_payload_string(&point, "text"),
                doc_id: get_payload_string(&point, "doc_id"),
                chunk_index: get_payload_int(&point, "chunk_index") as usize,
                source_path: get_payload_string(&point, "source_path"),
                file_name: get_payload_string(&point, "file_name"),
                doc_type: get_payload_string(&point, "doc_type"),
            })
            .collect();

        Ok(results)
    }
}

fn get_payload_string(point: &ScoredPoint, key: &str) -> String {
    point
        .payload
        .get(key)
        .and_then(|v| match &v.kind {
            Some(qdrant_client::qdrant::value::Kind::StringValue(s)) => Some(s.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn get_payload_int(point: &ScoredPoint, key: &str) -> i64 {
    point
        .payload
        .get(key)
        .and_then(|v| match &v.kind {
            Some(qdrant_client::qdrant::value::Kind::IntegerValue(i)) => Some(*i),
            _ => None,
        })
        .unwrap_or(0)
}

/// Data for a single chunk to be upserted.
pub struct ChunkData {
    pub vector: Vec<f32>,
    pub text: String,
    pub index: usize,
    pub source_path: String,
    pub file_name: String,
    pub doc_type: String,
}

/// Result of a vector search.
#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub score: f32,
    pub text: String,
    pub doc_id: String,
    pub chunk_index: usize,
    pub source_path: String,
    pub file_name: String,
    pub doc_type: String,
}
