use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

pub const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WebViewError {
    InvalidUrl(String),
    Unsupported(&'static str),
    NotAttached,
    ScriptFailed(String),
    Native(String),
    MessageTooLarge { size: usize, limit: usize },
    LoadFailed { url: String, message: String },
    InvalidMessage(String),
}

impl std::fmt::Display for WebViewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidUrl(value) => write!(f, "invalid webview URL: {value}"),
            Self::Unsupported(reason) => f.write_str(reason),
            Self::LoadFailed { url, message } => {
                write!(f, "webview failed to load {url}: {message}")
            }
            Self::ScriptFailed(error) => write!(f, "script evaluation failed: {error}"),
            Self::Native(error) => write!(f, "native webview error: {error}"),
            Self::NotAttached => f.write_str("webview is not attached to a window"),
            Self::MessageTooLarge { size, limit } => {
                write!(f, "webview message is {size} bytes; limit is {limit}")
            }
            Self::InvalidMessage(error) => write!(f, "invalid webview message: {error}"),
        }
    }
}

impl std::error::Error for WebViewError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WebViewTheme {
    #[default]
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadEvent {
    pub url: String,
    pub status: LoadStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadStatus {
    Started,
    Finished,
    Failed,
    ContentProcessTerminated,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebViewMessage {
    pub body: String,
    pub origin: String,
}

impl WebViewMessage {
    pub fn new(body: impl Into<String>, origin: impl Into<String>) -> Self {
        Self {
            body: body.into(),
            origin: origin.into(),
        }
    }

    pub fn json(&self) -> Result<serde_json::Value, WebViewError> {
        serde_json::from_str(&self.body)
            .map_err(|error| WebViewError::InvalidMessage(error.to_string()))
    }

    pub fn into_json<T: for<'de> Deserialize<'de>>(self) -> Result<T, WebViewError> {
        serde_json::from_str(&self.body)
            .map_err(|error| WebViewError::InvalidMessage(error.to_string()))
    }
}

pub fn validate_url(input: &str) -> Result<String, WebViewError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(WebViewError::InvalidUrl("URL is empty".into()));
    }
    let url =
        url::Url::parse(input).map_err(|error| WebViewError::InvalidUrl(error.to_string()))?;
    match url.scheme() {
        "http" | "https" => {
            if url.host_str().is_none() {
                return Err(WebViewError::InvalidUrl(
                    "HTTP(S) URLs require a host".into(),
                ));
            }
        }
        "file" if url.host_str().is_none() || url.host_str() == Some("localhost") => {}
        "data" if url.path().starts_with("text/html") => {}
        "about" if url.as_str() == "about:blank" => {}
        scheme => {
            return Err(WebViewError::InvalidUrl(format!(
                "URL scheme `{scheme}` is not allowed"
            )));
        }
    }
    Ok(url.into())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavigationHistory {
    entries: VecDeque<String>,
    cursor: Option<usize>,
}

impl NavigationHistory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_initial(url: String) -> Self {
        Self {
            entries: VecDeque::from([url]),
            cursor: Some(0),
        }
    }

    pub fn navigate(&mut self, url: String) {
        if self.current().is_some_and(|current| current == url) {
            if let Some(cursor) = self.cursor {
                self.entries.truncate(cursor + 1);
            }
            return;
        }
        if let Some(cursor) = self.cursor {
            self.entries.truncate(cursor + 1);
        } else {
            self.entries.clear();
        }
        self.entries.push_back(url);
        self.cursor = Some(self.entries.len() - 1);
        const MAX_ENTRIES: usize = 100;
        while self.entries.len() > MAX_ENTRIES {
            self.entries.pop_front();
            self.cursor = Some(self.cursor.unwrap_or(1).saturating_sub(1));
        }
    }

    pub fn current(&self) -> Option<&str> {
        self.cursor
            .and_then(|index| self.entries.get(index))
            .map(String::as_str)
    }

    pub fn can_back(&self) -> bool {
        self.cursor.is_some_and(|index| index > 0)
    }

    pub fn can_forward(&self) -> bool {
        self.cursor
            .is_some_and(|index| index + 1 < self.entries.len())
    }

    pub fn back(&mut self) -> Option<&str> {
        if self.can_back() {
            *self.cursor.as_mut().expect("can_back implies cursor") -= 1;
        }
        self.current()
    }

    pub fn forward(&mut self) -> Option<&str> {
        if self.can_forward() {
            *self.cursor.as_mut().expect("can_forward implies cursor") += 1;
        }
        self.current()
    }

    pub fn reset(&mut self, url: String) {
        *self = Self::with_initial(url);
    }
}

#[cfg(any(test, all(feature = "native", target_os = "linux")))]
pub fn checked_message(body: String, origin: String) -> Result<WebViewMessage, WebViewError> {
    if body.len() > MAX_MESSAGE_BYTES {
        return Err(WebViewError::MessageTooLarge {
            size: body.len(),
            limit: MAX_MESSAGE_BYTES,
        });
    }
    Ok(WebViewMessage::new(body, origin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_supported_document_urls() {
        assert_eq!(
            validate_url(" https://example.com/a b ").unwrap(),
            "https://example.com/a%20b"
        );
        assert!(validate_url("http://127.0.0.1:8080/page").is_ok());
        assert!(validate_url("file:///tmp/page.html").is_ok());
        assert!(validate_url("data:text/html,<h1>Hello</h1>").is_ok());
        assert_eq!(validate_url("about:blank").unwrap(), "about:blank");
        assert!(matches!(
            validate_url("javascript:alert(1)"),
            Err(WebViewError::InvalidUrl(_))
        ));
        assert!(validate_url("data:text/javascript,alert(1)").is_err());
        assert!(validate_url("not a url").is_err());
        assert!(validate_url("https://").is_err());
        assert!(validate_url("").is_err());
    }

    #[test]
    fn navigation_history_truncates_forward_branch() {
        let mut history = NavigationHistory::with_initial("a".into());
        history.navigate("b".into());
        history.navigate("c".into());
        assert!(history.can_back());
        assert!(!history.can_forward());
        assert_eq!(history.back(), Some("b"));
        assert_eq!(history.back(), Some("a"));
        assert!(!history.can_back());
        assert_eq!(history.back(), Some("a"));
        assert_eq!(history.forward(), Some("b"));
        history.navigate("d".into());
        assert!(!history.can_forward());
        assert_eq!(history.current(), Some("d"));
        assert_eq!(history.back(), Some("b"));
        assert_eq!(history.forward(), Some("d"));
    }

    #[test]
    fn duplicate_navigation_does_not_create_entry() {
        let mut history = NavigationHistory::with_initial("a".into());
        history.navigate("a".into());
        assert!(!history.can_back());
        history.navigate("b".into());
        history.back();
        history.navigate("a".into());
        assert!(!history.can_forward());
        assert_eq!(history.current(), Some("a"));
    }

    #[test]
    fn message_limit_is_utf8_byte_based() {
        let body = "é".repeat(MAX_MESSAGE_BYTES / 2 + 1);
        assert!(body.len() > MAX_MESSAGE_BYTES);
        assert!(matches!(
            checked_message(body, "https://example.com".into()),
            Err(WebViewError::MessageTooLarge { .. })
        ));
        let message = checked_message("{}".into(), "https://example.com".into()).unwrap();
        assert_eq!(message.json().unwrap(), serde_json::json!({}));
        assert!(WebViewMessage::new("{", "origin").json().is_err());
    }

    #[test]
    fn message_round_trip_preserves_body_and_origin() {
        let message = WebViewMessage::new(
            serde_json::json!({"type": "click", "n": 2}).to_string(),
            "http://localhost".to_string(),
        );
        let decoded: serde_json::Value = message.clone().into_json().unwrap();
        assert_eq!(decoded["n"], 2);
        assert_eq!(message.origin, "http://localhost");
    }
}
