use crate::infra::error::{AppError, Result};
use crate::store::client::StoreClient;
use qdrant_client::qdrant::{
    CollectionStatus, CreateCollection, Distance, VectorParams, VectorsConfig,
};

/// Manage Qdrant collections.
pub struct CollectionManager<'a> {
    client: &'a StoreClient,
}

impl<'a> CollectionManager<'a> {
    pub fn new(client: &'a StoreClient) -> Self {
        Self { client }
    }

    /// Create a new collection with the given name and vector dimension.
    pub async fn create(&self, name: &str, dimension: usize, distance: Distance) -> Result<()> {
        let create_collection = CreateCollection {
            collection_name: name.to_string(),
            vectors_config: Some(VectorsConfig {
                config: Some(qdrant_client::qdrant::vectors_config::Config::Params(
                    VectorParams {
                        size: dimension as u64,
                        distance: distance.into(),
                        ..Default::default()
                    },
                )),
            }),
            ..Default::default()
        };

        self.client
            .inner()
            .create_collection(create_collection)
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        Ok(())
    }

    /// Delete a collection.
    pub async fn delete(&self, name: &str) -> Result<()> {
        self.client
            .inner()
            .delete_collection(name.to_string())
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;
        Ok(())
    }

    /// List all collections.
    pub async fn list(&self) -> Result<Vec<String>> {
        let collections = self
            .client
            .inner()
            .list_collections()
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;
        Ok(collections.collections.into_iter().map(|c| c.name).collect())
    }

    /// Check if a collection exists.
    pub async fn exists(&self, name: &str) -> Result<bool> {
        let list = self.list().await?;
        Ok(list.contains(&name.to_string()))
    }

    /// Get collection info.
    pub async fn info(&self, name: &str) -> Result<CollectionInfo> {
        let info = self
            .client
            .inner()
            .collection_info(name.to_string())
            .await
            .map_err(|e| AppError::Store(e.to_string()))?;

        let result = info
            .result
            .ok_or_else(|| AppError::Store("Collection info not found".to_string()))?;

        Ok(CollectionInfo {
            name: name.to_string(),
            vectors_count: result.vectors_count as usize,
            status: format!("{:?}", result.status()),
            dimension: result
                .config
                .and_then(|c| c.params)
                .map(|p| p.vectors_config)
                .and_then(|v| match v.config {
                    Some(qdrant_client::qdrant::vectors_config::Config::Params(p)) => {
                        Some(p.size as usize)
                    }
                    _ => None,
                })
                .unwrap_or(0),
        })
    }
}

#[derive(Debug, Clone)]
pub struct CollectionInfo {
    pub name: String,
    pub vectors_count: usize,
    pub status: String,
    pub dimension: usize,
}
