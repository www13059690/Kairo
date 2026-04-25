use reqwest::Client;
use std::sync::Arc;
use std::time::Duration;

/// Shared HTTP client wrapper with sensible defaults.
#[derive(Clone)]
pub struct HttpClient {
    inner: Arc<Client>,
}

impl HttpClient {
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .expect("Failed to build HTTP client");
        Self {
            inner: Arc::new(client),
        }
    }

    pub fn inner(&self) -> &Client {
        &self.inner
    }
}

impl Default for HttpClient {
    fn default() -> Self {
        Self::new()
    }
}
