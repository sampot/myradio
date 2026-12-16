//! Radio Browser HTTP client: mirror list with automatic degradation
//! (SPEC §5.7). One retry per mirror, then move to the next mirror.
//!
//! Usage discipline (API ToS): a descriptive User-Agent on every request,
//! no polling, caller-side debounce.

use super::model::SearchStation;

/// Mirror hostnames in preference order (de1 primary; at1/nl1/ch1 backups).
const MIRRORS: &[&str] = &[
    "de1.api.radio-browser.info",
    "at1.api.radio-browser.info",
    "nl1.api.radio-browser.info",
    "ch1.api.radio-browser.info",
];

/// Descriptive UA required by the Radio Browser API terms.
const USER_AGENT: &str = concat!("MyRadio/", env!("CARGO_PKG_VERSION"), " (pure-rust desktop radio player)");

/// Attempts per mirror before degrading to the next one.
const ATTEMPTS_PER_MIRROR: usize = 2;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SearchParams {
    pub name: String,
    pub country: Option<String>,
    pub language: Option<String>,
    pub tag: Option<String>,
    pub codec: Option<String>,
    pub limit: u32,
    pub offset: u32,
}

impl SearchParams {
    fn query(&self) -> Vec<(String, String)> {
        let mut q: Vec<(String, String)> = Vec::new();
        if !self.name.trim().is_empty() {
            q.push(("name".into(), self.name.trim().into()));
        }
        for (k, v) in [
            ("country", &self.country),
            ("language", &self.language),
            ("tag", &self.tag),
            ("codec", &self.codec),
        ] {
            if let Some(v) = v {
                if !v.trim().is_empty() {
                    q.push((k.into(), v.trim().into()));
                }
            }
        }
        q.push(("limit".into(), self.limit.clamp(1, 100).to_string()));
        q.push(("offset".into(), self.offset.to_string()));
        q.push(("hidebroken".into(), "true".into()));
        q.push(("order".into(), "clickcount".into()));
        q.push(("reverse".into(), "true".into()));
        q
    }
}

#[derive(Debug)]
pub enum SearchError {
    /// Every mirror failed; the string is the last error detail.
    AllMirrorsFailed(String),
}

impl std::fmt::Display for SearchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SearchError::AllMirrorsFailed(d) => write!(f, "Radio Browser 所有鏡像失敗:{d}"),
        }
    }
}

/// Search stations. Blocking; call from a worker thread only.
///
/// Walks the mirror list; each mirror gets [`ATTEMPTS_PER_MIRROR`] tries
/// before degrading (SPEC §5.7: 失敗重試 1 次後換鏡像).
pub fn search(params: &SearchParams) -> Result<Vec<SearchStation>, SearchError> {
    let client = build_client().map_err(|e| SearchError::AllMirrorsFailed(e.to_string()))?;
    let query = params.query(); // Vec<(String, String)> — Serialize via serde_urlencoded
    let mut last_err = String::new();

    for mirror in MIRRORS {
        for attempt in 0..ATTEMPTS_PER_MIRROR {
            let url = format!("https://{mirror}/json/stations/search");
            match client.get(url).query(&query).send() {
                Ok(resp) if resp.status().is_success() => match resp.json::<Vec<SearchStation>>() {
                    Ok(list) => {
                        tracing::debug!(mirror, results = list.len(), "radio-browser search ok");
                        return Ok(list);
                    }
                    Err(e) => last_err = format!("{mirror}: parse error: {e}"),
                },
                Ok(resp) => last_err = format!("{mirror}: HTTP {}", resp.status()),
                Err(e) => last_err = format!("{mirror}: {e}"),
            }
            tracing::warn!(mirror, attempt, error = %last_err, "radio-browser request failed");
        }
        tracing::warn!(mirror, "degrading to next radio-browser mirror");
    }
    Err(SearchError::AllMirrorsFailed(last_err))
}

/// Report a play of a library station (FR-07 clickcount, T2.2).
///
/// Fire-and-forget: spawns a thread; failures are logged only and must never
/// block or fail playback.
pub fn report_clickcount(stationuuid: &str) {
    let uuid = stationuuid.to_string();
    std::thread::spawn(move || {
        let client = match build_client() {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(error = %e, "clickcount: no client");
                return;
            }
        };
        // Same mirror-walk as search, but a single attempt each: reporting is
        // best-effort and must not stall the worker for long.
        for mirror in MIRRORS {
            let url = format!("https://{mirror}/json/url/{uuid}");
            match client.post(url).send() {
                Ok(resp) if resp.status().is_success() => {
                    tracing::debug!(mirror, "clickcount reported");
                    return;
                }
                Ok(resp) => tracing::debug!(mirror, status = %resp.status(), "clickcount rejected"),
                Err(e) => tracing::debug!(mirror, error = %e, "clickcount failed"),
            }
        }
    });
}

fn build_client() -> Result<reqwest::blocking::Client, reqwest::Error> {
    reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(std::time::Duration::from_secs(10))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_build_query() {
        let p = SearchParams {
            name: "  jazz  ".into(),
            country: Some("Japan".into()),
            codec: None,
            limit: 50,
            offset: 0,
            ..Default::default()
        };
        let q = p.query();
        assert!(q.contains(&("name".to_string(), "jazz".to_string())));
        assert!(q.contains(&("country".to_string(), "Japan".to_string())));
        assert!(q.contains(&("limit".to_string(), "50".to_string())));
        assert!(q.contains(&("hidebroken".to_string(), "true".to_string())));
        assert!(q.contains(&("order".to_string(), "clickcount".to_string())));
    }

    #[test]
    fn empty_filters_omitted() {
        let p = SearchParams {
            name: String::new(),
            country: Some("  ".into()),
            ..Default::default()
        };
        let q = p.query();
        assert!(!q.iter().any(|(k, _)| k == "name" || k == "country"));
    }

    /// Live smoke test (network). Run with: cargo test -p myradio -- --ignored
    #[test]
    #[ignore = "needs network"]
    fn live_search_finds_stations() {
        let p = SearchParams {
            name: "jazz".into(),
            limit: 10,
            ..Default::default()
        };
        let list = search(&p).expect("search failed");
        assert!(!list.is_empty(), "expected jazz stations");
        assert!(list.iter().all(|s| !s.stationuuid.is_empty()));
        tracing::info!(first = %list[0].name, results = list.len(), "live search ok");
    }
}