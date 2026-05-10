use crate::app::ui_facade::validate_source_for_save;
use crate::infra::error::Result;
use crate::model::config::{AuthConfig, CrawlMode, ExtractorKind, FetcherKind, Source, default_max_links};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorAuthKind {
    None,
    Cookie,
    Headers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorField {
    Name,
    Url,
    CookieEnv,
    Selector,
    XPath,
    IncludeTags,
    ExcludeTags,
}

#[derive(Debug, Clone)]
pub struct SourceEditorState {
    pub name: String,
    pub url: String,
    pub fetcher: FetcherKind,
    pub extractor: ExtractorKind,
    pub auth_kind: EditorAuthKind,
    pub cookie_env: String,
    pub headers: Vec<(String, String)>,
    pub selector: String,
    pub xpath: String,
    pub only_main_content: bool,
    pub include_tags: String,
    pub exclude_tags: String,
    pub active_field: EditorField,
}

impl SourceEditorState {
    pub fn new() -> Self {
        Self::from_source(&Source::new("", ""))
    }

    pub fn from_source(source: &Source) -> Self {
        let (auth_kind, cookie_env, headers) = match &source.auth {
            AuthConfig::None => (EditorAuthKind::None, String::new(), Vec::new()),
            AuthConfig::Cookie { env } => (EditorAuthKind::Cookie, env.clone(), Vec::new()),
            AuthConfig::Headers { headers } => (
                EditorAuthKind::Headers,
                String::new(),
                headers
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            ),
        };
        Self {
            name: source.name.clone(),
            url: source.url.clone(),
            fetcher: source.fetcher.clone(),
            extractor: source.extractor.clone(),
            auth_kind,
            cookie_env,
            headers,
            selector: source.selector.clone().unwrap_or_default(),
            xpath: source.xpath.clone().unwrap_or_default(),
            only_main_content: source.only_main_content.unwrap_or(true),
            include_tags: source.include_tags.join(","),
            exclude_tags: source.exclude_tags.join(","),
            active_field: EditorField::Name,
        }
    }

    pub fn to_source(&self) -> Result<Source> {
        let auth = match self.auth_kind {
            EditorAuthKind::None => AuthConfig::None,
            EditorAuthKind::Cookie => AuthConfig::Cookie {
                env: self.cookie_env.trim().to_string(),
            },
            EditorAuthKind::Headers => AuthConfig::Headers {
                headers: self
                    .headers
                    .iter()
                    .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                    .collect::<BTreeMap<_, _>>(),
            },
        };
        let source = Source {
            name: self.name.trim().to_string(),
            url: self.url.trim().to_string(),
            fetcher: self.fetcher.clone(),
            extractor: self.extractor.clone(),
            auth,
            selector: non_empty(self.selector.trim()),
            xpath: non_empty(self.xpath.trim()),
            only_main_content: Some(self.only_main_content),
            include_tags: split_tags(&self.include_tags),
            exclude_tags: split_tags(&self.exclude_tags),
            crawl_mode: CrawlMode::default(),
            link_selector: None,
            interests: Vec::new(),
            max_links: default_max_links(),
        };
        validate_source_for_save(&source)?;
        Ok(source)
    }

    pub fn next_field(&mut self) {
        self.active_field = match self.active_field {
            EditorField::Name => EditorField::Url,
            EditorField::Url => EditorField::CookieEnv,
            EditorField::CookieEnv => EditorField::Selector,
            EditorField::Selector => EditorField::XPath,
            EditorField::XPath => EditorField::IncludeTags,
            EditorField::IncludeTags => EditorField::ExcludeTags,
            EditorField::ExcludeTags => EditorField::Name,
        };
    }

    pub fn previous_field(&mut self) {
        self.active_field = match self.active_field {
            EditorField::Name => EditorField::ExcludeTags,
            EditorField::Url => EditorField::Name,
            EditorField::CookieEnv => EditorField::Url,
            EditorField::Selector => EditorField::CookieEnv,
            EditorField::XPath => EditorField::Selector,
            EditorField::IncludeTags => EditorField::XPath,
            EditorField::ExcludeTags => EditorField::IncludeTags,
        };
    }

    pub fn handle_text_input(&mut self, ch: char) {
        self.active_text_field_mut().push(ch);
    }

    pub fn handle_backspace(&mut self) {
        self.active_text_field_mut().pop();
    }

    fn active_text_field_mut(&mut self) -> &mut String {
        match self.active_field {
            EditorField::Name => &mut self.name,
            EditorField::Url => &mut self.url,
            EditorField::CookieEnv => &mut self.cookie_env,
            EditorField::Selector => &mut self.selector,
            EditorField::XPath => &mut self.xpath,
            EditorField::IncludeTags => &mut self.include_tags,
            EditorField::ExcludeTags => &mut self.exclude_tags,
        }
    }
}

fn non_empty(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn split_tags(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(ToString::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::config::{AuthConfig, Source};

    #[test]
    fn test_editor_roundtrip_cookie_source() {
        let mut source = Source::new("Private Wiki", "https://wiki.example.com");
        source.auth = AuthConfig::Cookie {
            env: "PRIVATE_WIKI_COOKIE".to_string(),
        };
        source.selector = Some("main".to_string());

        let editor = SourceEditorState::from_source(&source);
        let converted = editor.to_source().unwrap();

        assert_eq!(converted.name, "Private Wiki");
        assert_eq!(converted.selector.as_deref(), Some("main"));
        assert_eq!(converted.auth, source.auth);
    }

    #[test]
    fn test_editor_rejects_empty_name() {
        let mut editor = SourceEditorState::new();
        editor.url = "https://example.com".to_string();
        let err = editor.to_source().unwrap_err();
        assert!(err.to_string().contains("name"));
    }

    #[test]
    fn test_editor_updates_active_text_field() {
        let mut editor = SourceEditorState::new();
        editor.active_field = EditorField::Name;
        editor.handle_text_input('A');
        editor.handle_text_input('B');
        assert_eq!(editor.name, "AB");
    }

    #[test]
    fn test_editor_backspace_updates_active_text_field() {
        let mut editor = SourceEditorState::new();
        editor.active_field = EditorField::Url;
        editor.url = "https://example.co".to_string();
        editor.handle_backspace();
        editor.handle_text_input('m');
        assert_eq!(editor.url, "https://example.cm");
    }

    #[test]
    fn test_editor_next_field_moves_focus() {
        let mut editor = SourceEditorState::new();
        editor.active_field = EditorField::Name;
        editor.next_field();
        assert_eq!(editor.active_field, EditorField::Url);
    }
}
