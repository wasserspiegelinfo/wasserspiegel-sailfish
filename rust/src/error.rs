use std::fmt;

#[derive(Debug, Clone)]
pub enum CoreError {
    Config(String),
    Auth(String),
    StationNotFound(String),
    NotFound(String),
    RateLimited(String),
    InvalidRequest(String),
    Server(u16, String),
    Network(String),
    Parse(String),
    Cache(String),
    Redirect(String),
    IncompleteCatalog(String),
}

impl CoreError {
    /// Stable machine-readable kind exposed across the FFI boundary.
    pub fn kind(&self) -> &'static str {
        match self {
            CoreError::Config(_) => "config",
            CoreError::Auth(_) => "auth",
            CoreError::StationNotFound(_) => "station_not_found",
            CoreError::NotFound(_) => "not_found",
            CoreError::RateLimited(_) => "rate_limited",
            CoreError::InvalidRequest(_) => "invalid_request",
            CoreError::Server(_, _) => "server",
            CoreError::Network(_) => "network",
            CoreError::Parse(_) => "parse",
            CoreError::Cache(_) => "cache",
            CoreError::Redirect(_) => "redirect",
            CoreError::IncompleteCatalog(_) => "incomplete_catalog",
        }
    }

    /// Human-readable message without the machine-readable kind prefix.
    pub fn message(&self) -> String {
        match self {
            CoreError::Config(m) => format!("configuration error: {m}"),
            CoreError::Auth(m) => format!("authentication failed: {m}"),
            CoreError::StationNotFound(m) => m.clone(),
            CoreError::NotFound(m) => format!("not found: {m}"),
            CoreError::RateLimited(m) => format!("rate limited: {m}"),
            CoreError::InvalidRequest(m) => format!("invalid request: {m}"),
            CoreError::Server(code, m) => format!("server error {code}: {m}"),
            CoreError::Network(m) => format!("network error: {m}"),
            CoreError::Parse(m) => format!("failed to parse response: {m}"),
            CoreError::Cache(m) => format!("cache error: {m}"),
            CoreError::Redirect(m) => format!("unexpected redirect: {m}"),
            CoreError::IncompleteCatalog(m) => format!("incomplete station catalog: {m}"),
        }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.kind(), self.message())
    }
}

impl std::error::Error for CoreError {}

impl From<serde_json::Error> for CoreError {
    fn from(e: serde_json::Error) -> Self {
        CoreError::Parse(e.to_string())
    }
}

impl From<ureq::Error> for CoreError {
    fn from(e: ureq::Error) -> Self {
        CoreError::Network(e.to_string())
    }
}

/// Extracts the stable error kind from an FFI error string produced by
/// `CoreError::Display` (`"[kind] message"`).
pub fn error_kind(message: &str) -> String {
    if let Some(rest) = message.strip_prefix('[') {
        if let Some((kind, _)) = rest.split_once("] ") {
            if is_known_kind(kind) {
                return kind.to_string();
            }
        }
    }
    "unknown".to_string()
}

/// Removes the `"[kind] "` prefix from an FFI error string for display.
pub fn error_message(message: &str) -> String {
    if let Some(rest) = message.strip_prefix('[') {
        if let Some((kind, body)) = rest.split_once("] ") {
            if is_known_kind(kind) {
                return body.to_string();
            }
        }
    }
    message.to_string()
}

fn is_known_kind(kind: &str) -> bool {
    matches!(
        kind,
        "config"
            | "auth"
            | "station_not_found"
            | "not_found"
            | "rate_limited"
            | "invalid_request"
            | "server"
            | "network"
            | "parse"
            | "cache"
            | "redirect"
            | "incomplete_catalog"
    )
}

pub type CoreResult<T> = Result<T, CoreError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_and_extract_kind() {
        let err = CoreError::StationNotFound("station not found: foo".into());
        let text = err.to_string();
        assert_eq!(error_kind(&text), "station_not_found");
        assert_eq!(error_message(&text), "station not found: foo");
        assert_eq!(error_kind("plain message"), "unknown");
        assert_eq!(error_message("plain message"), "plain message");
    }
}
