use crate::infra::error::{AppError, Result};
use crate::model::config::AuthConfig;
use reqwest::header::{COOKIE, HeaderName, HeaderValue};

pub fn resolve_auth_headers(auth: &AuthConfig) -> Result<Vec<(HeaderName, HeaderValue)>> {
    match auth {
        AuthConfig::None => Ok(Vec::new()),
        AuthConfig::Cookie { env } => {
            let value = std::env::var(env).map_err(|_| {
                AppError::Config(format!("认证 Cookie 环境变量不存在或不可读取: {env}"))
            })?;
            if value.trim().is_empty() {
                return Err(AppError::Config(format!(
                    "认证 Cookie 环境变量为空: {env}"
                )));
            }
            let header_value = HeaderValue::from_str(&value).map_err(|e| {
                AppError::Config(format!("认证 Cookie 环境变量 {env} 不是合法 Header: {e}"))
            })?;
            Ok(vec![(COOKIE, header_value)])
        }
        AuthConfig::Headers { headers } => {
            let mut resolved = Vec::with_capacity(headers.len());
            for (name, value) in headers {
                let header_name = HeaderName::from_bytes(name.as_bytes()).map_err(|e| {
                    AppError::Config(format!("认证 Header 名称不合法: {name}: {e}"))
                })?;
                let expanded = expand_env_placeholders(value)?;
                if expanded.trim().is_empty() {
                    return Err(AppError::Config(format!("认证 Header 值为空: {name}")));
                }
                let header_value = HeaderValue::from_str(&expanded).map_err(|e| {
                    AppError::Config(format!("认证 Header 值不合法: {name}: {e}"))
                })?;
                resolved.push((header_name, header_value));
            }
            Ok(resolved)
        }
    }
}

pub fn expand_env_placeholders(value: &str) -> Result<String> {
    let mut result = String::new();
    let mut rest = value;

    while let Some(start) = rest.find("${") {
        let (before, after_start) = rest.split_at(start);
        result.push_str(before);
        let after_start = &after_start[2..];
        let end = after_start.find('}').ok_or_else(|| {
            AppError::Config("认证 Header 环境变量占位符缺少右花括号".to_string())
        })?;
        let env_name = &after_start[..end];
        if env_name.trim().is_empty() {
            return Err(AppError::Config("认证 Header 环境变量占位符为空".to_string()));
        }
        let env_value = std::env::var(env_name).map_err(|_| {
            AppError::Config(format!("认证 Header 环境变量不存在或不可读取: {env_name}"))
        })?;
        result.push_str(&env_value);
        rest = &after_start[end + 1..];
    }

    result.push_str(rest);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::AuthConfig;
    use std::collections::BTreeMap;

    #[test]
    fn test_expand_env_placeholders_replaces_values() {
        unsafe {
            std::env::set_var("P_RAG_TEST_TOKEN_REPLACE", "abc123");
        }

        let value = expand_env_placeholders("Bearer ${P_RAG_TEST_TOKEN_REPLACE}").unwrap();
        assert_eq!(value, "Bearer abc123");

        unsafe {
            std::env::remove_var("P_RAG_TEST_TOKEN_REPLACE");
        }
    }

    #[test]
    fn test_expand_env_placeholders_errors_on_missing_env() {
        unsafe {
            std::env::remove_var("P_RAG_MISSING_TOKEN");
        }

        let err = expand_env_placeholders("Bearer ${P_RAG_MISSING_TOKEN}").unwrap_err();
        assert!(err.to_string().contains("P_RAG_MISSING_TOKEN"));
        assert!(!err.to_string().contains("Bearer"));
    }

    #[test]
    fn test_resolve_auth_headers_from_cookie_env() {
        unsafe {
            std::env::set_var("P_RAG_TEST_COOKIE", "sid=abc; theme=dark");
        }

        let auth = AuthConfig::Cookie {
            env: "P_RAG_TEST_COOKIE".to_string(),
        };
        let headers = resolve_auth_headers(&auth).unwrap();
        assert_eq!(headers.len(), 1);
        assert_eq!(headers[0].0, reqwest::header::COOKIE);
        assert_eq!(headers[0].1.to_str().unwrap(), "sid=abc; theme=dark");

        unsafe {
            std::env::remove_var("P_RAG_TEST_COOKIE");
        }
    }

    #[test]
    fn test_resolve_auth_headers_from_headers_map() {
        unsafe {
            std::env::set_var("P_RAG_TEST_TOKEN_HEADER", "secret-token");
        }

        let mut map = BTreeMap::new();
        map.insert(
            "Authorization".to_string(),
            "Bearer ${P_RAG_TEST_TOKEN_HEADER}".to_string(),
        );
        let auth = AuthConfig::Headers { headers: map };
        let headers = resolve_auth_headers(&auth).unwrap();
        assert_eq!(headers.len(), 1);
        assert_eq!(headers[0].0, reqwest::header::AUTHORIZATION);
        assert_eq!(headers[0].1.to_str().unwrap(), "Bearer secret-token");

        unsafe {
            std::env::remove_var("P_RAG_TEST_TOKEN_HEADER");
        }
    }
}
