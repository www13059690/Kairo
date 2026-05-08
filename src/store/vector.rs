use crate::infra::error::{AppError, Result};
use crate::store::client::StoreClient;
use qdrant_client::qdrant::{
    Condition, CountPointsBuilder, DeletePointsBuilder, Filter, GetPointsBuilder, PointId,
    PointStruct, PointsIdsList, PointsOperationResponse, ScoredPoint, ScrollPointsBuilder,
    SearchPoints, UpsertPointsBuilder, Value, point_id,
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
                payload.insert("chunk_index".to_string(), Value::from(chunk.index as i64));
                payload.insert("source_path".to_string(), Value::from(chunk.source_path));
                payload.insert("file_name".to_string(), Value::from(chunk.file_name));
                payload.insert("doc_type".to_string(), Value::from(chunk.doc_type));

                PointStruct::new(Uuid::new_v4().to_string(), chunk.vector, payload)
            })
            .collect();

        let response = self
            .client
            .inner()
            .upsert_points(UpsertPointsBuilder::new(collection, points))
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        check_update_status(&response, "Upsert")?;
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

        let points: Vec<PointDetail> = response
            .result
            .into_iter()
            .map(convert_retrieved_point)
            .collect();
        let next_cursor = response.next_page_offset.map(|id| point_id_to_string(&id));

        Ok(ScrollResult {
            points,
            next_cursor,
        })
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

        Ok(response
            .result
            .into_iter()
            .next()
            .map(convert_retrieved_point))
    }

    /// Count points in a collection.
    pub async fn count_points(&self, collection: &str) -> Result<usize> {
        let response = self
            .client
            .inner()
            .count(CountPointsBuilder::new(collection).exact(true))
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        Ok(response.result.map(|r| r.count as usize).unwrap_or(0))
    }

    /// Delete a single point by ID.
    pub async fn delete_point(&self, collection: &str, id: &str) -> Result<()> {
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

        check_update_status(&response, "Delete")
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

        Ok(response.result.map(|r| r.count as usize).unwrap_or(0))
    }

    /// Delete all points matching a doc_id. Returns the count of deleted points.
    pub async fn delete_by_doc_id(&self, collection: &str, doc_id: &str) -> Result<usize> {
        // Count first
        let count = self.count_by_doc_id(collection, doc_id).await?;
        if count == 0 {
            return Ok(0);
        }

        let response = self
            .client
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

        check_update_status(&response, "DeleteByDoc")?;
        Ok(count)
    }
}

fn check_update_status(
    response: &PointsOperationResponse,
    op: &str,
) -> Result<()> {
    if let Some(result) = &response.result {
        use qdrant_client::qdrant::UpdateStatus;
        let status =
            UpdateStatus::try_from(result.status).unwrap_or(UpdateStatus::UnknownUpdateStatus);
        if status != UpdateStatus::Completed && status != UpdateStatus::Acknowledged {
            return Err(AppError::Store(format!(
                "{} 失败，status: {:?}",
                op, status
            )));
        }
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    // --- check_update_status tests ---

    fn make_response(status: i32) -> PointsOperationResponse {
        PointsOperationResponse {
            result: Some(qdrant_client::qdrant::UpdateResult {
                operation_id: Some(1),
                status,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn make_response_no_result() -> PointsOperationResponse {
        PointsOperationResponse {
            result: None,
            ..Default::default()
        }
    }

    #[test]
    fn test_check_update_status_completed() {
        // UpdateStatus::Completed = 1
        let response = make_response(1);
        assert!(check_update_status(&response, "Upsert").is_ok());
    }

    #[test]
    fn test_check_update_status_acknowledged() {
        // UpdateStatus::Acknowledged = 2
        let response = make_response(2);
        assert!(check_update_status(&response, "Upsert").is_ok());
    }

    #[test]
    fn test_check_update_status_unknown() {
        // UpdateStatus::UnknownUpdateStatus = 0
        let response = make_response(0);
        let result = check_update_status(&response, "TestOp");
        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::Store(msg) => {
                assert!(msg.contains("TestOp"));
                assert!(msg.contains("失败"));
            }
            other => panic!("Expected Store error, got {:?}", other),
        }
    }

    #[test]
    fn test_check_update_status_out_of_range() {
        // An invalid status value that doesn't map to any known variant
        let response = make_response(999);
        let result = check_update_status(&response, "BadOp");
        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::Store(msg) => {
                assert!(msg.contains("BadOp"));
            }
            other => panic!("Expected Store error, got {:?}", other),
        }
    }

    #[test]
    fn test_check_update_status_no_result() {
        // When result is None, should succeed (no status to check)
        let response = make_response_no_result();
        assert!(check_update_status(&response, "Upsert").is_ok());
    }

    #[test]
    fn test_check_update_status_error_message_format() {
        let response = make_response(0);
        let result = check_update_status(&response, "MyOp");
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("MyOp"));
        assert!(err_msg.contains("失败"));
    }

    // --- point_id_to_string tests ---

    #[test]
    fn test_point_id_to_string_uuid() {
        let id = PointId {
            point_id_options: Some(point_id::PointIdOptions::Uuid(
                "test-uuid-1234".to_string(),
            )),
        };
        assert_eq!(point_id_to_string(&id), "test-uuid-1234");
    }

    #[test]
    fn test_point_id_to_string_num() {
        let id = PointId {
            point_id_options: Some(point_id::PointIdOptions::Num(42)),
        };
        assert_eq!(point_id_to_string(&id), "42");
    }

    #[test]
    fn test_point_id_to_string_none() {
        let id = PointId {
            point_id_options: None,
        };
        assert_eq!(point_id_to_string(&id), "");
    }

    // --- value_to_string tests ---

    #[test]
    fn test_value_to_string_string() {
        let v = Value {
            kind: Some(qdrant_client::qdrant::value::Kind::StringValue(
                "hello".to_string(),
            )),
        };
        assert_eq!(value_to_string(&v), "hello");
    }

    #[test]
    fn test_value_to_string_integer() {
        let v = Value {
            kind: Some(qdrant_client::qdrant::value::Kind::IntegerValue(42)),
        };
        assert_eq!(value_to_string(&v), "42");
    }

    #[test]
    fn test_value_to_string_double() {
        let v = Value {
            kind: Some(qdrant_client::qdrant::value::Kind::DoubleValue(3.14)),
        };
        assert_eq!(value_to_string(&v), "3.14");
    }

    #[test]
    fn test_value_to_string_bool() {
        let v = Value {
            kind: Some(qdrant_client::qdrant::value::Kind::BoolValue(true)),
        };
        assert_eq!(value_to_string(&v), "true");
    }

    #[test]
    fn test_value_to_string_none_kind() {
        let v = Value { kind: None };
        assert_eq!(value_to_string(&v), "");
    }

    // --- get_payload_string tests ---

    #[test]
    fn test_get_payload_string_found() {
        let mut payload = HashMap::new();
        payload.insert(
            "text".to_string(),
            Value {
                kind: Some(qdrant_client::qdrant::value::Kind::StringValue(
                    "content".to_string(),
                )),
            },
        );
        let point = ScoredPoint {
            id: Some(PointId {
                point_id_options: Some(point_id::PointIdOptions::Uuid("id".to_string())),
            }),
            payload,
            score: 0.9,
            ..Default::default()
        };
        assert_eq!(get_payload_string(&point, "text"), "content");
    }

    #[test]
    fn test_get_payload_string_missing() {
        let point = ScoredPoint {
            id: Some(PointId {
                point_id_options: Some(point_id::PointIdOptions::Uuid("id".to_string())),
            }),
            payload: HashMap::new(),
            score: 0.9,
            ..Default::default()
        };
        assert_eq!(get_payload_string(&point, "text"), "");
    }

    #[test]
    fn test_get_payload_string_wrong_type() {
        let mut payload = HashMap::new();
        payload.insert(
            "text".to_string(),
            Value {
                kind: Some(qdrant_client::qdrant::value::Kind::IntegerValue(42)),
            },
        );
        let point = ScoredPoint {
            id: Some(PointId {
                point_id_options: Some(point_id::PointIdOptions::Uuid("id".to_string())),
            }),
            payload,
            score: 0.9,
            ..Default::default()
        };
        // Should return empty string since the value is not a StringValue
        assert_eq!(get_payload_string(&point, "text"), "");
    }

    // --- get_payload_int tests ---

    #[test]
    fn test_get_payload_int_found() {
        let mut payload = HashMap::new();
        payload.insert(
            "chunk_index".to_string(),
            Value {
                kind: Some(qdrant_client::qdrant::value::Kind::IntegerValue(5)),
            },
        );
        let point = ScoredPoint {
            id: Some(PointId {
                point_id_options: Some(point_id::PointIdOptions::Uuid("id".to_string())),
            }),
            payload,
            score: 0.9,
            ..Default::default()
        };
        assert_eq!(get_payload_int(&point, "chunk_index"), 5);
    }

    #[test]
    fn test_get_payload_int_missing() {
        let point = ScoredPoint {
            id: Some(PointId {
                point_id_options: Some(point_id::PointIdOptions::Uuid("id".to_string())),
            }),
            payload: HashMap::new(),
            score: 0.9,
            ..Default::default()
        };
        assert_eq!(get_payload_int(&point, "chunk_index"), 0);
    }

    #[test]
    fn test_get_payload_int_wrong_type() {
        let mut payload = HashMap::new();
        payload.insert(
            "chunk_index".to_string(),
            Value {
                kind: Some(qdrant_client::qdrant::value::Kind::StringValue(
                    "not_an_int".to_string(),
                )),
            },
        );
        let point = ScoredPoint {
            id: Some(PointId {
                point_id_options: Some(point_id::PointIdOptions::Uuid("id".to_string())),
            }),
            payload,
            score: 0.9,
            ..Default::default()
        };
        assert_eq!(get_payload_int(&point, "chunk_index"), 0);
    }

    // --- ChunkData struct tests ---

    #[test]
    fn test_chunk_data_creation() {
        let chunk = ChunkData {
            vector: vec![0.1, 0.2, 0.3],
            text: "hello".to_string(),
            index: 0,
            source_path: "/tmp/test.txt".to_string(),
            file_name: "test.txt".to_string(),
            doc_type: "text".to_string(),
        };
        assert_eq!(chunk.vector.len(), 3);
        assert_eq!(chunk.text, "hello");
        assert_eq!(chunk.index, 0);
    }

    // --- SearchResult struct tests ---

    #[test]
    fn test_search_result_debug() {
        let result = SearchResult {
            score: 0.95,
            text: "test".to_string(),
            doc_id: "doc1".to_string(),
            chunk_index: 0,
            source_path: "/tmp".to_string(),
            file_name: "file.txt".to_string(),
            doc_type: "text".to_string(),
        };
        let debug = format!("{:?}", result);
        assert!(debug.contains("0.95"));
        assert!(debug.contains("doc1"));
    }

    #[test]
    fn test_search_result_clone() {
        let result = SearchResult {
            score: 0.8,
            text: "clone me".to_string(),
            doc_id: "d".to_string(),
            chunk_index: 1,
            source_path: "/p".to_string(),
            file_name: "f".to_string(),
            doc_type: "t".to_string(),
        };
        let cloned = result.clone();
        assert_eq!(cloned.score, 0.8);
        assert_eq!(cloned.text, "clone me");
    }

    #[test]
    fn test_search_result_serialization() {
        let result = SearchResult {
            score: 0.75,
            text: "serializable".to_string(),
            doc_id: "doc-123".to_string(),
            chunk_index: 2,
            source_path: "/data/file.md".to_string(),
            file_name: "file.md".to_string(),
            doc_type: "text".to_string(),
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("0.75"));
        assert!(json.contains("serializable"));
        assert!(json.contains("doc-123"));
    }
}
