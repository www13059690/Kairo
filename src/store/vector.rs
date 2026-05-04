use crate::infra::error::{AppError, Result};
use crate::store::client::StoreClient;
use qdrant_client::qdrant::{
    point_id, Condition, CountPointsBuilder, DeletePointsBuilder, Filter,
    GetPointsBuilder, PointId, PointStruct, PointsIdsList, ScoredPoint, ScrollPointsBuilder,
    SearchPoints, UpsertPointsBuilder, Value,
};
use serde::Serialize;
use std::collections::HashMap;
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

/// A single point's full data.
#[derive(Debug, Clone, Serialize)]
pub struct PointDetail {
    pub id: String,
    pub payload: HashMap<String, String>,
    pub vector: Option<Vec<f32>>,
}

/// Result of a scroll (list) operation.
#[derive(Debug, Clone)]
pub struct ScrollResult {
    pub points: Vec<PointDetail>,
    pub next_cursor: Option<String>,
}

impl<'a> VectorOps<'a> {
    /// Paginate through points (cursor-based scroll).
    pub async fn list_points(
        &self,
        collection: &str,
        cursor: Option<String>,
        limit: u64,
        with_vector: bool,
    ) -> Result<ScrollResult> {
        let mut builder = ScrollPointsBuilder::new(collection)
            .limit(limit as u32)
            .with_payload(true)
            .with_vectors(with_vector);

        if let Some(ref cursor_str) = cursor {
            builder = builder.offset(PointId::from(cursor_str.clone()));
        }

        let response = self
            .client
            .inner()
            .scroll(builder)
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        let points: Vec<PointDetail> =
            response.result.into_iter().map(convert_retrieved_point).collect();
        let next_cursor = response.next_page_offset.map(|id| point_id_to_string(&id));

        Ok(ScrollResult { points, next_cursor })
    }

    /// Get a single point by ID.
    pub async fn get_point(
        &self,
        collection: &str,
        id: &str,
        with_vector: bool,
    ) -> Result<Option<PointDetail>> {
        let response = self
            .client
            .inner()
            .get_points(
                GetPointsBuilder::new(collection, vec![PointId::from(id.to_string())])
                    .with_payload(true)
                    .with_vectors(with_vector),
            )
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        Ok(response.result.into_iter().next().map(convert_retrieved_point))
    }

    /// Count points in a collection.
    pub async fn count_points(&self, collection: &str) -> Result<usize> {
        let response = self
            .client
            .inner()
            .count(CountPointsBuilder::new(collection).exact(true))
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        Ok(response
            .result
            .map(|r| r.count as usize)
            .unwrap_or(0))
    }

    /// Delete a single point by ID.
    pub async fn delete_point(&self, collection: &str, id: &str) -> Result<bool> {
        let response = self
            .client
            .inner()
            .delete_points(
                DeletePointsBuilder::new(collection)
                    .points(PointsIdsList {
                        ids: vec![PointId::from(id.to_string())],
                    })
                    .wait(true),
            )
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        Ok(response.result.map(|r| r.status == 2).unwrap_or(false))
    }

    /// Count points matching a doc_id filter.
    pub async fn count_by_doc_id(&self, collection: &str, doc_id: &str) -> Result<usize> {
        let response = self
            .client
            .inner()
            .count(
                CountPointsBuilder::new(collection)
                    .filter(Filter::must([Condition::matches(
                        "doc_id",
                        doc_id.to_string(),
                    )]))
                    .exact(true),
            )
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        Ok(response
            .result
            .map(|r| r.count as usize)
            .unwrap_or(0))
    }

    /// Delete all points matching a doc_id. Returns the count of deleted points.
    pub async fn delete_by_doc_id(&self, collection: &str, doc_id: &str) -> Result<usize> {
        // Count first
        let count = self.count_by_doc_id(collection, doc_id).await?;
        if count == 0 {
            return Ok(0);
        }

        self.client
            .inner()
            .delete_points(
                DeletePointsBuilder::new(collection)
                    .points(Filter::must([Condition::matches(
                        "doc_id",
                        doc_id.to_string(),
                    )]))
                    .wait(true),
            )
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        Ok(count)
    }
}

fn point_id_to_string(id: &PointId) -> String {
    match &id.point_id_options {
        Some(point_id::PointIdOptions::Uuid(s)) => s.clone(),
        Some(point_id::PointIdOptions::Num(n)) => n.to_string(),
        None => String::new(),
    }
}

fn convert_retrieved_point(point: qdrant_client::qdrant::RetrievedPoint) -> PointDetail {
    use qdrant_client::qdrant::vector_output::Vector;

    let id = match &point.id {
        Some(pid) => point_id_to_string(pid),
        None => String::new(),
    };

    let payload: HashMap<String, String> = point
        .payload
        .iter()
        .map(|(k, v)| (k.clone(), value_to_string(v)))
        .collect();

    let vector = point
        .vectors
        .and_then(|v| v.get_vector())
        .and_then(|v| match v {
            Vector::Dense(dv) => Some(dv.data),
            _ => None,
        });

    PointDetail {
        id,
        payload,
        vector,
    }
}

fn value_to_string(v: &Value) -> String {
    use qdrant_client::qdrant::value::Kind;
    match &v.kind {
        Some(Kind::StringValue(s)) => s.clone(),
        Some(Kind::IntegerValue(i)) => i.to_string(),
        Some(Kind::DoubleValue(d)) => d.to_string(),
        Some(Kind::BoolValue(b)) => b.to_string(),
        _ => String::new(),
    }
}
