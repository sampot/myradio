//! Stream error taxonomy (FR-13): DNS / refused / timeout / TLS / HTTP status /
//! unsupported format / other, each with retryability and a human-readable
//! (zh-Hant) message for the status bar.

/// A classified failure of the streaming pipeline.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamError {
    Dns(String),
    Refused(String),
    Timeout(String),
    Tls(String),
    HttpStatus(u16),
    /// Container/codec symphonia cannot handle (e.g. HLS playlist, Opus).
    UnsupportedFormat(String),
    Other(String),
}

impl StreamError {
    pub fn from_reqwest(e: &reqwest::Error) -> Self {
        Self::from_chain(flatten(e))
    }

    /// Classify from an already-flattened error string (symphonia etc.).
    pub fn from_chain(detail: String) -> Self {
        let lower = detail.to_lowercase();
        if lower.contains("dns") || lower.contains("failed to lookup") || lower.contains("nodename nor servname") {
            StreamError::Dns(detail)
        } else if lower.contains("connection refused") {
            StreamError::Refused(detail)
        } else if lower.contains("timed out") || lower.contains("timeout") {
            StreamError::Timeout(detail)
        } else if lower.contains("certificate") || lower.contains("invalid peer") || lower.contains("tls") || lower.contains("ssl") {
            StreamError::Tls(detail)
        } else {
            StreamError::Other(detail)
        }
    }

    pub fn http(code: u16) -> Self {
        StreamError::HttpStatus(code)
    }

    pub fn unsupported(detail: impl Into<String>) -> Self {
        StreamError::UnsupportedFormat(detail.into())
    }

    pub fn other(e: impl std::fmt::Display) -> Self {
        StreamError::Other(e.to_string())
    }

    /// FR-13: unsupported format is never retried automatically; client
    /// errors (4xx) are permanent too — everything else may recover.
    pub fn retryable(&self) -> bool {
        match self {
            StreamError::UnsupportedFormat(_) => false,
            StreamError::HttpStatus(c) => *c >= 500,
            _ => true,
        }
    }

    /// Short human-readable message for the UI status bar (zh-Hant).
    pub fn message(&self) -> String {
        match self {
            StreamError::Dns(_) => "找不到電台主機(DNS 解析失敗)".into(),
            StreamError::Refused(_) => "電台拒絕連線".into(),
            StreamError::Timeout(_) => "連線逾時".into(),
            StreamError::Tls(_) => "TLS/憑證錯誤,無法建立安全連線".into(),
            StreamError::HttpStatus(404) => "電台不存在(HTTP 404)".into(),
            StreamError::HttpStatus(403) => "電台拒絕存取(HTTP 403)".into(),
            StreamError::HttpStatus(c) => format!("伺服器錯誤(HTTP {c})"),
            StreamError::UnsupportedFormat(_) => "此電台格式暫不支援(見文件)".into(),
            StreamError::Other(_) => "串流連線失敗".into(),
        }
    }

    /// Full technical detail, for logs and tooltips.
    pub fn detail(&self) -> &str {
        match self {
            StreamError::Dns(d) | StreamError::Refused(d) | StreamError::Timeout(d) | StreamError::Tls(d) => d,
            StreamError::HttpStatus(_) => "",
            StreamError::UnsupportedFormat(d) => d,
            StreamError::Other(d) => d,
        }
    }

    /// Stable kind name for tracing.
    pub fn kind(&self) -> &'static str {
        match self {
            StreamError::Dns(_) => "dns",
            StreamError::Refused(_) => "refused",
            StreamError::Timeout(_) => "timeout",
            StreamError::Tls(_) => "tls",
            StreamError::HttpStatus(_) => "http",
            StreamError::UnsupportedFormat(_) => "unsupported",
            StreamError::Other(_) => "other",
        }
    }
}

impl std::fmt::Display for StreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message())?;
        let d = self.detail();
        if !d.is_empty() {
            write!(f, " ({d})")?;
        }
        Ok(())
    }
}

/// Flatten an error and its source chain into one string for classification.
pub fn flatten(e: &dyn std::error::Error) -> String {
    let mut s = e.to_string();
    let mut src = e.source();
    while let Some(c) = src {
        s.push_str(": ");
        s.push_str(&c.to_string());
        src = c.source();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_dns() {
        let e = StreamError::from_chain("error sending request: client error (Connect): dns error: failed to lookup address information: nodename nor servname provided".into());
        assert!(matches!(e, StreamError::Dns(_)));
        assert!(e.retryable());
    }

    #[test]
    fn classify_refused_timeout_tls() {
        assert!(matches!(StreamError::from_chain("connection refused".into()), StreamError::Refused(_)));
        assert!(matches!(StreamError::from_chain("operation timed out".into()), StreamError::Timeout(_)));
        assert!(matches!(StreamError::from_chain("invalid peer certificate: Expired".into()), StreamError::Tls(_)));
    }

    #[test]
    fn retryability() {
        assert!(StreamError::http(500).retryable());
        assert!(StreamError::http(503).retryable());
        assert!(!StreamError::http(404).retryable());
        assert!(!StreamError::http(403).retryable());
        assert!(!StreamError::unsupported("hls").retryable());
        assert!(StreamError::from_chain("dns error".into()).retryable());
    }

    #[test]
    fn messages_are_localized() {
        assert_eq!(StreamError::http(404).message(), "電台不存在(HTTP 404)");
        assert_eq!(StreamError::unsupported("x").message(), "此電台格式暫不支援(見文件)");
        assert!(!StreamError::Dns("x".into()).message().is_empty());
    }
}