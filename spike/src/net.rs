//! Network thread: fetch the radio stream, strip interleaved ICY metadata,
//! and forward audio bytes to the decode thread.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossbeam_channel::Sender;
use reqwest::header::HeaderMap;

use crate::icy::{self, IcySplitter};
use crate::{Chunk, EndReason, Stats, UA};

/// Build the shared HTTP client.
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

/// Run the network loop until the stream ends, errors, or `token` is set.
/// Always sends exactly one `Chunk::End` (or dies silently if the receiver is gone).
pub fn run(
    url: &str,
    http1_only: bool,
    token: &AtomicBool,
    tx: Sender<Chunk>,
    stats: &Stats,
    last_meta: &Arc<Mutex<Option<String>>>,
) {
    let client = match build_client(http1_only) {
        Ok(c) => c,
        Err(e) => {
            let _ = tx.send(Chunk::End(EndReason::Network(format!("client build: {e}"))));
            return;
        }
    };

    let mut resp = match client.get(url).header("Icy-MetaData", "1").send() {
        Ok(r) => r,
        Err(e) => {
            let _ = tx.send(Chunk::End(EndReason::Network(classify(&e))));
            return;
        }
    };

    if !resp.status().is_success() {
        let _ = tx.send(Chunk::End(EndReason::Network(format!("HTTP {}", resp.status()))));
        return;
    }
    eprintln!("[net] HTTP {} from {}", resp.status(), resp.url());

    let headers = resp.headers();
    log_headers(headers);

    let metaint = headers
        .get("icy-metaint")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|&n| n > 0);
    match metaint {
        Some(n) => eprintln!("[net] ICY metadata enabled (metaint = {n} bytes)"),
        None => eprintln!("[net] no ICY metadata on this stream"),
    }

    let mut splitter = IcySplitter::new(metaint);
    let mut buf = [0u8; 16 * 1024];
    let mut audio_acc: Vec<u8> = Vec::with_capacity(32 * 1024);

    loop {
        if token.load(Relaxed) {
            let _ = tx.send(Chunk::End(EndReason::UserStop));
            return;
        }
        match resp.read(&mut buf) {
            Ok(0) => {
                let _ = tx.send(Chunk::End(EndReason::StreamEnded));
                return;
            }
            Ok(n) => {
                stats.bytes_in.fetch_add(n as u64, Relaxed);
                audio_acc.clear();
                splitter.feed(
                    &buf[..n],
                    &mut |a| audio_acc.extend_from_slice(a),
                    &mut |m| {
                        if let Some(title) = icy::parse_stream_title(m) {
                            if let Ok(mut slot) = last_meta.lock() {
                                *slot = Some(title.clone());
                            }
                            eprintln!("[meta] {title}");
                        }
                        // Blocks without a StreamTitle: keep the previous title.
                    },
                );
                if !audio_acc.is_empty() {
                    if tx.send(Chunk::Audio(std::mem::take(&mut audio_acc))).is_err() {
                        return; // decode thread gone
                    }
                    audio_acc = Vec::with_capacity(32 * 1024);
                }
            }
            Err(e) => {
                let _ = tx.send(Chunk::End(EndReason::Network(classify(&e))));
                return;
            }
        }
    }
}

/// Flatten an error (and its source chain) into one string.
fn classify(e: &dyn std::error::Error) -> String {
    let mut s = e.to_string();
    let mut src = e.source();
    while let Some(c) = src {
        s.push_str(": ");
        s.push_str(&c.to_string());
        src = c.source();
    }
    s
}

fn log_headers(headers: &HeaderMap) {
    for name in [
        "content-type",
        "icy-name",
        "icy-br",
        "icy-metaint",
        "icy-genre",
        "ice-audio-info",
        "server",
    ] {
        if let Some(v) = headers.get(name).and_then(|v| v.to_str().ok()) {
            let v: String = v.chars().take(90).collect();
            eprintln!("[net] {name}: {v}");
        }
    }
}
