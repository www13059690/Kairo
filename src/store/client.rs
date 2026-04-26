use crate::infra::error::{AppError, Result};
use crate::model::config::QdrantConfig;
use qdrant_client::Qdrant;

/// Wrapper around the Qdrant client.
#[derive(Clone)]
pub struct StoreClient {
    inner: Qdrant,
}

impl StoreClient {
    pub fn new(config: &QdrantConfig) -> Result<Self> {
        let mut builder = Qdrant::from_url(&config.url);
        if let Some(api_key) = &config.api_key {
            builder = builder.api_key(api_key.clone());
        }
        let inner = builder
            .build()
            .map_err(|e| AppError::Store(e.to_string()))?;
        Ok(Self { inner })
    }

    pub fn inner(&self) -> &Qdrant {
        &self.inner
    }
}
