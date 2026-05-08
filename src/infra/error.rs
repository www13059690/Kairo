use std::path::PathBuf;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("配置错误: {0}")]
    Config(String),

    #[error("文档解析失败 [{path}]: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Embedding 生成失败: {0}")]
    Embed(String),

    #[error("LLM 调用失败: {0}")]
    Llm(String),

    #[error("Vision 调用失败: {0}")]
    Vision(String),

    #[error("向量存储操作失败: {0}")]
    Store(String),

    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),

    #[error("HTTP 请求失败: {0}")]
    Http(#[from] reqwest::Error),

    #[error("序列化错误: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("未知错误: {0}")]
    Unknown(String),
}

pub type Result<T> = std::result::Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    // --- Display trait tests ---

    #[test]
    fn test_display_config() {
        let err = AppError::Config("bad setting".to_string());
        assert_eq!(err.to_string(), "配置错误: bad setting");
    }

    #[test]
    fn test_display_parse() {
        let err = AppError::Parse {
            path: PathBuf::from("/tmp/test.txt"),
            source: Box::new(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "file not found",
            )),
        };
        let msg = err.to_string();
        assert!(msg.contains("/tmp/test.txt"));
        assert!(msg.contains("file not found"));
        assert!(msg.contains("文档解析失败"));
    }

    #[test]
    fn test_display_embed() {
        let err = AppError::Embed("model overloaded".to_string());
        assert_eq!(err.to_string(), "Embedding 生成失败: model overloaded");
    }

    #[test]
    fn test_display_llm() {
        let err = AppError::Llm("timeout".to_string());
        assert_eq!(err.to_string(), "LLM 调用失败: timeout");
    }

    #[test]
    fn test_display_vision() {
        let err = AppError::Vision("unsupported format".to_string());
        assert_eq!(err.to_string(), "Vision 调用失败: unsupported format");
    }

    #[test]
    fn test_display_store() {
        let err = AppError::Store("connection refused".to_string());
        assert_eq!(err.to_string(), "向量存储操作失败: connection refused");
    }

    #[test]
    fn test_display_io() {
        let io_err = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
        let err = AppError::Io(io_err);
        assert_eq!(err.to_string(), "IO 错误: access denied");
    }

    #[test]
    fn test_display_serde() {
        let json_err = serde_json::from_str::<serde_json::Value>("not json").unwrap_err();
        let err = AppError::Serde(json_err);
        assert!(err.to_string().contains("序列化错误"));
    }

    #[test]
    fn test_display_unknown() {
        let err = AppError::Unknown("something broke".to_string());
        assert_eq!(err.to_string(), "未知错误: something broke");
    }

    // --- From impl tests ---

    #[test]
    fn test_from_io_error() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "gone");
        let err: AppError = io_err.into();
        match err {
            AppError::Io(_) => {}
            _ => panic!("Expected AppError::Io, got {:?}", err),
        }
    }

    #[test]
    fn test_from_serde_json_error() {
        let json_err = serde_json::from_str::<String>("{{bad").unwrap_err();
        let err: AppError = json_err.into();
        match err {
            AppError::Serde(_) => {}
            _ => panic!("Expected AppError::Serde, got {:?}", err),
        }
    }

    // --- Debug trait test ---

    #[test]
    fn test_debug_impl() {
        let err = AppError::Config("test".to_string());
        let debug_str = format!("{:?}", err);
        assert!(debug_str.contains("Config"));
        assert!(debug_str.contains("test"));
    }

    // --- Result alias test ---

    #[test]
    fn test_result_alias_ok() {
        let r: Result<i32> = Ok(42);
        assert_eq!(r.unwrap(), 42);
    }

    #[test]
    fn test_result_alias_err() {
        let r: Result<i32> = Err(AppError::Unknown("fail".to_string()));
        assert!(r.is_err());
    }

    // --- Empty message tests ---

    #[test]
    fn test_display_config_empty_message() {
        let err = AppError::Config(String::new());
        assert_eq!(err.to_string(), "配置错误: ");
    }

    #[test]
    fn test_display_store_empty_message() {
        let err = AppError::Store(String::new());
        assert_eq!(err.to_string(), "向量存储操作失败: ");
    }
}
