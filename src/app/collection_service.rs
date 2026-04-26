use crate::infra::error::Result;
use crate::model::config::QdrantConfig;
use crate::store::client::StoreClient;
use crate::store::collection::{CollectionInfo, CollectionManager};
use qdrant_client::qdrant::Distance;

/// Business logic for collection management.
pub struct CollectionService {
    client: StoreClient,
}

impl CollectionService {
    pub fn new(config: &QdrantConfig) -> Result<Self> {
        let client = StoreClient::new(config)?;
        Ok(Self { client })
    }

    pub async fn create(&self, name: &str, dimension: usize, distance: Distance) -> Result<()> {
        let manager = CollectionManager::new(&self.client);
        manager.create(name, dimension, distance).await
    }

    pub async fn delete(&self, name: &str) -> Result<()> {
        let manager = CollectionManager::new(&self.client);
        manager.delete(name).await
    }

    pub async fn list(&self) -> Result<Vec<String>> {
        let manager = CollectionManager::new(&self.client);
        manager.list().await
    }

    pub async fn exists(&self, name: &str) -> Result<bool> {
        let manager = CollectionManager::new(&self.client);
        manager.exists(name).await
    }

    pub async fn info(&self, name: &str) -> Result<CollectionInfo> {
        let manager = CollectionManager::new(&self.client);
        manager.info(name).await
    }
}
