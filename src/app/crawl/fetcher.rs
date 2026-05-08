use crate::app::crawl::auth::resolve_auth_headers;
use crate::infra::error::{AppError, Result};
use crate::model::config::Source;
use async_trait::async_trait;
use reqwest::Client;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderedWith {
    Http,
    CrwRenderer,
    CrwServer,
    BrowserProfile,
}

impl RenderedWith {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::CrwRenderer => "crw-renderer",
            Self::CrwServer => "crw-server",
            Self::BrowserProfile => "browser-profile",
        }
    }
}

#[derive(Debug, Clone)]
pub struct FetchedPage {
    pub source_url: String,
    pub final_url: String,
    pub html: String,
    pub status: Option<u16>,
    pub elapsed_ms: u64,
    pub rendered_with: RenderedWith,
}

#[async_trait]
pub trait PageFetcher: Send + Sync {
    async fn fetch(&self, source: &Source) -> Result<FetchedPage>;
}

pub struct HttpFetcher {
    client: Client,
    timeout: Duration,
}

impl HttpFetcher {
    pub fn new(timeout_secs: u64, user_agent: String) -> Result<Self> {
        let timeout = Duration::from_secs(timeout_secs);
        let client = Client::builder()
            .timeout(timeout)
            .user_agent(user_agent)
            .build()?;
        Ok(Self { client, timeout })
    }
}

#[async_trait]
impl PageFetcher for HttpFetcher {
    async fn fetch(&self, source: &Source) -> Result<FetchedPage> {
        let started = Instant::now();
        let mut request = self.client.get(&source.url).timeout(self.timeout);

        for (name, value) in resolve_auth_headers(&source.auth)? {
            request = request.header(name, value);
        }

        let response = request.send().await?;
        let status = response.status();
        let final_url = response.url().to_string();

        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN
        {
            return Err(AppError::Config(format!(
                "HTTP {}，认证可能失效或权限不足: {}",
                status.as_u16(),
                source.name
            )));
        }

        let response = response.error_for_status()?;
        let html = response.text().await?;
        if html.trim().is_empty() {
            return Err(AppError::Config(format!(
                "页面 HTML 为空，可能需要认证或 JS 渲染: {}",
                source.name
            )));
        }

        Ok(FetchedPage {
            source_url: source.url.clone(),
            final_url,
            html,
            status: Some(status.as_u16()),
            elapsed_ms: started.elapsed().as_millis() as u64,
            rendered_with: RenderedWith::Http,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::{AuthConfig, Source};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    fn run_one_request_server(response: &'static str) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0_u8; 8192];
            let size = stream.read(&mut buffer).unwrap();
            let request = String::from_utf8_lossy(&buffer[..size]).to_string();
            stream.write_all(response.as_bytes()).unwrap();
            request
        });
        (format!("http://{addr}"), handle)
    }

    #[tokio::test]
    async fn test_http_fetcher_sends_cookie_header() {
        unsafe {
            std::env::set_var("P_RAG_FETCH_COOKIE", "sid=abc");
        }

        let response = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 31\r\n\r\n<html><body>private</body></html>";
        let (url, handle) = run_one_request_server(response);
        let mut source = Source::new("private", url);
        source.auth = AuthConfig::Cookie {
            env: "P_RAG_FETCH_COOKIE".to_string(),
        };

        let fetcher = HttpFetcher::new(5, "P_RAG test".to_string()).unwrap();
        let page = fetcher.fetch(&source).await.unwrap();
        let request = handle.join().unwrap();

        assert!(request.contains("cookie: sid=abc") || request.contains("Cookie: sid=abc"));
        assert_eq!(page.rendered_with, RenderedWith::Http);
        assert!(page.html.contains("private"));

        unsafe {
            std::env::remove_var("P_RAG_FETCH_COOKIE");
        }
    }

    #[tokio::test]
    async fn test_http_fetcher_reports_unauthorized_status() {
        let response = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n";
        let (url, _handle) = run_one_request_server(response);
        let source = Source::new("private", url);

        let fetcher = HttpFetcher::new(5, "P_RAG test".to_string()).unwrap();
        let err = fetcher.fetch(&source).await.unwrap_err();
        assert!(err.to_string().contains("401"));
        assert!(err.to_string().contains("认证"));
    }
}
