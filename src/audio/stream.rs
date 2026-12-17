//! Network thread: fetch the radio stream, strip interleaved ICY metadata,
//! forward audio bytes to the decode thread, and classify failures (FR-13).
//!
//! Productization notes over the M0 spike:
//! - HTTP/2 → HTTP/1.1 automatic fallback on request failure (M0 §7.1.2:
//!   some servers answer an empty reply under h2).
//! - Track titles go to the UI as [`Event::Metadata`].
//! - `last_rx` records the time of the last received byte for the engine's
//!   30 s stall watchdog (NFR-02).

use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crossbeam_channel::Sender;

use crate::audio::icy::{self, IcySplitter};
use crate::audio::{Event, StationRef};

use super::stream_err::StreamError;

/// Network thread → decode thread.
pub enum Chunk {
    Audio(Vec<u8>),
    End(SessionEnd),
}

/// Why a session's byte stream stopped.
#[derive(Debug, Clone)]
pub enum SessionEnd {
    /// The server closed the stream.
    StreamEnded,
    Network(StreamError),
    /// A decode-side error (corrupt stream, unsupported codec…).
    Decode(String),
    /// Stopped by the engine (user action).
    Stopped,
}

impl SessionEnd {
    pub fn retryable(&self) -> bool {
        match self {
            SessionEnd::StreamEnded | SessionEnd::Decode(_) => true,
            SessionEnd::Network(e) => e.retryable(),
            SessionEnd::Stopped => false,
        }
    }

    /// Human-readable, for the status bar (FR-13).
    pub fn message(&self) -> String {
        match self {
            SessionEnd::StreamEnded => "串流結束(伺服器關閉連線)".into(),
            SessionEnd::Network(e) => e.message(),
            SessionEnd::Decode(m) => format!("解碼錯誤:{m}"),
            SessionEnd::Stopped => "已停止".into(),
        }
    }
}

/// How often the watchdog considers the stream dead without data (NFR-02).
pub const STALL_TIMEOUT: Duration = Duration::from_secs(30);

pub const UA: &str = concat!("MyRadio/", env!("CARGO_PKG_VERSION"), " (personal desktop radio player)");

/// Build the shared HTTP client. `http1_only` forces HTTP/1.1.
pub fn build_client(http1_only: bool) -> reqwest::Result<reqwest::blocking::Client> {
    let mut builder = reqwest::blocking::Client::builder()
        .user_agent(UA)
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(5));
    if http1_only {
        builder = builder.http1_only();
    }
    builder.build()
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Run the network loop until the stream ends, errors, or `stop` is set.
/// Always sends exactly one `Chunk::End` (or dies silently if the receiver is gone).
#[allow(clippy::too_many_arguments)]
pub fn run(
    station: &StationRef,
    stop: &AtomicBool,
    chunk_tx: Sender<Chunk>,
    event_tx: Sender<Event>,
    last_rx: Arc<AtomicU64>,
) {
    let url = &station.url;
    let client = match build_client(false) {
        Ok(c) => c,
        Err(e) => {
            let _ = chunk_tx.send(Chunk::End(SessionEnd::Network(StreamError::other(e))));
            return;
        }
    };

    let mut resp = match client.get(url).header("Icy-MetaData", "1").send() {
        Ok(r) => r,
        Err(e) => {
            // h2 → HTTP/1.1 fallback: some servers (observed in M0) answer an
            // empty reply under HTTP/2 but work fine over 1.1.
            tracing::warn!(url, error = %e, "stream request failed under HTTP/2; retrying with HTTP/1.1");
            match build_client(true).and_then(|c| c.get(url).header("Icy-MetaData", "1").send()) {
                Ok(r) => r,
                Err(e2) => {
                    let _ = chunk_tx.send(Chunk::End(SessionEnd::Network(StreamError::from_reqwest(&e2))));
                    return;
                }
            }
        }
    };

    if !resp.status().is_success() {
        let _ = chunk_tx.send(Chunk::End(SessionEnd::Network(StreamError::http(resp.status().as_u16()))));
        return;
    }
    tracing::info!(url, status = %resp.status(), "connected");

    let headers = resp.headers();
    log_headers(headers);

    // AU-008.F1:URL 未含 .m3u8 但回應是 HLS 清單 → 轉 HLS 路徑
    // (source 端重新抓取同一 URL;此回應捨棄不影響)。
    let is_m3u8 = headers
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(crate::audio::hls::is_m3u8_content_type);
    if is_m3u8 {
        tracing::info!("content-type 指出 HLS;切換 HLS 來源");
        drop(resp);
        crate::audio::hls::source::run_station(url, stop, chunk_tx, &last_rx);
        return;
    }

    let metaint = headers
        .get("icy-metaint")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|&n| n > 0);
    match metaint {
        Some(n) => tracing::debug!(metaint = n, "ICY metadata interleaved"),
        None => tracing::debug!("no ICY metadata on this stream"),
    }

    let mut splitter = IcySplitter::new(metaint);
    let mut buf = [0u8; 16 * 1024];
    let mut audio_acc: Vec<u8> = Vec::with_capacity(32 * 1024);

    loop {
        if stop.load(Relaxed) {
            let _ = chunk_tx.send(Chunk::End(SessionEnd::Stopped));
            return;
        }
        match resp.read(&mut buf) {
            Ok(0) => {
                tracing::info!("server closed the stream");
                let _ = chunk_tx.send(Chunk::End(SessionEnd::StreamEnded));
                return;
            }
            Ok(n) => {
                last_rx.store(now_ms(), Relaxed);
                audio_acc.clear();
                splitter.feed(
                    &buf[..n],
                    &mut |a| audio_acc.extend_from_slice(a),
                    &mut |m| {
                        if let Some(title) = icy::parse_stream_title(m) {
                            let _ = event_tx.send(Event::Metadata { station_id: station.id, title: Some(title) });
                        }
                        // Blocks without a StreamTitle: keep the previous title.
                    },
                );
                if !audio_acc.is_empty() {
                    if chunk_tx.send(Chunk::Audio(std::mem::take(&mut audio_acc))).is_err() {
                        return; // decode thread gone
                    }
                    audio_acc = Vec::with_capacity(32 * 1024);
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "stream read error");
                let detail = super::stream_err::flatten(&e);
                let _ = chunk_tx.send(Chunk::End(SessionEnd::Network(StreamError::from_chain(detail))));
                return;
            }
        }
    }
}

fn log_headers(headers: &reqwest::header::HeaderMap) {
    for name in ["content-type", "icy-name", "icy-br", "icy-genre", "ice-audio-info", "server"] {
        if let Some(v) = headers.get(name).and_then(|v| v.to_str().ok()) {
            let v: String = v.chars().take(90).collect();
            tracing::debug!(header = name, value = %v);
        }
    }
}