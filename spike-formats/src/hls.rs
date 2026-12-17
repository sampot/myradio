//! HLS(m3u8)播放清單解析與區段下載(spike,AU-008.F1/F2 前期驗證)。
//!
//! 範圍:master/media 解析、相對 URI 解析(含 root-relative)、
//! BANDWIDTH 選台、加密/EXT-X-MAP 偵測。live 滑動窗口追蹤與
//! 重試策略不在 spike 範圍(主線實作見 AU-008.F2)。

use std::time::Duration;

/// master playlist 的一個 variant。
#[derive(Debug, Clone)]
pub struct Variant {
    pub bandwidth: u64,
    pub url: String,
    /// CODECS 属性原文(如 "mp4a.40.2"),供判讀。
    pub codecs: Option<String>,
}

/// media playlist 的一個區段。
#[derive(Debug, Clone)]
pub struct Segment {
    pub url: String,
    pub duration: Option<f64>,
    /// EXT-X-BYTERANGE(n[@o]);spike 不支援,僅記錄。
    pub byte_range: bool,
}

/// media playlist 解析結果。
#[derive(Debug, Clone, Default)]
pub struct MediaPlaylist {
    pub segments: Vec<Segment>,
    pub target_duration: Option<u64>,
    pub media_sequence: u64,
    /// EXT-X-ENDLIST 或 PLAYLIST-TYPE:VOD。
    pub is_vod: bool,
    /// 遇 EXT-X-KEY(METHOD != NONE)— 本 spike 不支援加密。
    pub has_key: bool,
    /// 遇 EXT-X-MAP(fMP4 路徑,AU-008.F4 範圍判定用)。
    pub has_map: bool,
    /// EXT-X-MAP 的 URI(已解析為絕對路徑)。
    pub map_uri: Option<String>,
    pub discontinuities: u32,
}

/// 解析 ATTRS(逗號分隔、引號感知、key=value)— 回傳 (key, value) 對。
fn parse_attrs(attrs: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut key: Option<String> = None;
    for ch in attrs.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '=' if !in_quotes && key.is_none() => {
                key = Some(std::mem::take(&mut cur).trim().to_string());
            }
            ',' if !in_quotes => {
                if let Some(pair) = take_pair(&mut key, &mut cur) {
                    out.push(pair);
                }
            }
            _ => cur.push(ch),
        }
    }
    if let Some(pair) = take_pair(&mut key, &mut cur) {
        out.push(pair);
    }
    out
}

fn take_pair(key: &mut Option<String>, cur: &mut String) -> Option<(String, String)> {
    if cur.trim().is_empty() {
        *cur = String::new();
        return None;
    }
    if let Some(k) = key.take() {
        let v = strip_quotes(cur.trim());
        *cur = String::new();
        return Some((k, v));
    }
    // 無 '=' 的孤島:當 key、空值。
    let pair = (cur.trim().to_string(), String::new());
    *cur = String::new();
    Some(pair)
}

fn strip_quotes(s: &str) -> String {
    s.trim().trim_matches('"').to_string()
}

/// URI 解析:相對路徑以 base 為基準(支援 root-relative "/path" 與
/// 同目錄相對 "seg.ts")。base 取 scheme+host+目錄。
pub fn resolve_uri(base: &str, uri: &str) -> String {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        return uri.to_string();
    }
    // base 拆 scheme://host/ 與目錄。
    let Some(scheme_end) = base.find("://") else {
        return uri.to_string();
    };
    let after = &base[scheme_end + 3..];
    let Some(slash) = after.find('/') else {
        // 無路徑部分:root-relative 直接用;其餘視為同host根。
        if uri.starts_with('/') {
            return format!("{}://{uri}", &base[..scheme_end]);
        }
        return format!("{base}/{uri}");
    };
    let origin = &base[..scheme_end + 3 + slash];
    if uri.starts_with('/') {
        return format!("{origin}{uri}");
    }
    // 同目錄相對:取 base 最後 '/' 之前。
    let dir = &base[..base.rfind('/').unwrap_or(origin.len())];
    format!("{dir}/{uri}")
}

/// 解析 master playlist:收集 variants、標記加密/fMP4。
pub fn parse_master(text: &str, base_url: &str) -> Result<Vec<Variant>, String> {
    let mut variants: Vec<Variant> = Vec::new();
    let mut pending: Option<(u64, Option<String>)> = None; // (bandwidth, codecs)
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            let attrs = parse_attrs(rest);
            let bw = attrs
                .iter()
                .find(|(k, _)| k == "BANDWIDTH")
                .and_then(|(_, v)| v.parse().ok())
                .ok_or("STREAM-INF missing BANDWIDTH")?;
            let codecs = attrs.iter().find(|(k, _)| k == "CODECS").map(|(_, v)| v.clone());
            pending = Some((bw, codecs));
        } else if line.starts_with('#') {
            continue;
        } else if let Some((bw, codecs)) = pending.take() {
            variants.push(Variant { bandwidth: bw, url: resolve_uri(base_url, line), codecs });
        }
    }
    if variants.is_empty() {
        return Err("master playlist: no variants found".into());
    }
    Ok(variants)
}

/// 解析 media playlist:區段、target duration、加密/fMP4 標記。
pub fn parse_media(text: &str, base_url: &str) -> Result<MediaPlaylist, String> {
    let mut pl = MediaPlaylist::default();
    let mut pending_dur: Option<f64> = None;
    let mut pending_byterange = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            pending_dur = rest.split(',').next().and_then(|d| d.trim().parse().ok());
        } else if let Some(rest) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            pl.target_duration = rest.trim().parse().ok();
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            pl.media_sequence = rest.trim().parse().unwrap_or(0);
        } else if line == "#EXT-X-ENDLIST" {
            pl.is_vod = true;
        } else if let Some(rest) = line.strip_prefix("#EXT-X-PLAYLIST-TYPE:") {
            if rest.trim() == "VOD" {
                pl.is_vod = true;
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-KEY:") {
            let attrs = parse_attrs(rest);
            let method = attrs.iter().find(|(k, _)| k == "METHOD").map(|(_, v)| v.clone());
            if method.is_some_and(|m| m != "NONE") {
                pl.has_key = true;
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
            pl.has_map = true;
            let attrs = parse_attrs(rest);
            if let Some((_, uri)) = attrs.iter().find(|(k, _)| k == "URI") {
                pl.map_uri = Some(resolve_uri(base_url, uri));
            }
        } else if line == "#EXT-X-DISCONTINUITY" {
            pl.discontinuities += 1;
        } else if line.starts_with("#EXT-X-BYTERANGE:") {
            pending_byterange = true;
        } else if line.starts_with('#') {
            continue;
        } else {
            pl.segments.push(Segment {
                url: resolve_uri(base_url, line),
                duration: pending_dur.take(),
                byte_range: std::mem::take(&mut pending_byterange),
            });
        }
    }
    if pl.segments.is_empty() {
        return Err("media playlist: no segments found".into());
    }
    Ok(pl)
}

/// 判斷清單是 master(含 STREAM-INF)或 media(含 EXTINF)。
pub fn playlist_kind(text: &str) -> Option<&'static str> {
    if text.contains("#EXT-X-STREAM-INF:") {
        Some("master")
    } else if text.contains("#EXTINF:") {
        Some("media")
    } else {
        None
    }
}

fn http_client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!("spike-formats/", env!("CARGO_PKG_VERSION"), " (v0.3.0 format spike)"))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("http client: {e}"))
}

/// GET 一個 URL 回純文字(播放清單用)。
pub fn fetch_text(url: &str) -> Result<String, String> {
    let client = http_client()?;
    let resp = client.get(url).send().map_err(|e| format!("GET {url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} for {url}", resp.status()));
    }
    resp.text().map_err(|e| format!("read body {url}: {e}"))
}

/// GET 一個區段回位元組。
pub fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let client = http_client()?;
    let resp = client.get(url).send().map_err(|e| format!("GET {url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} for {url}", resp.status()));
    }
    resp.bytes().map(|b| b.to_vec()).map_err(|e| format!("read body {url}: {e}"))
}
