//! m3u8 播放清單解析(AU-008.F1):master variant 收集、media 區段/標記、
//! 相對 URI 解析。移植自已驗證的 spike(`spike-formats/src/hls.rs`)。

/// master playlist 的一個 variant。
#[derive(Debug, Clone)]
pub struct Variant {
    pub bandwidth: u64,
    pub url: String,
    /// CODECS 屬性原文(如 "mp4a.40.2"),供判讀。
    pub codecs: Option<String>,
}

/// media playlist 的一個區段。
#[derive(Debug, Clone)]
pub struct Segment {
    pub url: String,
    pub duration: Option<f64>,
    /// EXT-X-BYTERANGE — 本版本不支援(明確錯誤);僅記錄。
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
    /// 遇 EXT-X-KEY(METHOD != NONE)— 本版不支援加密(F7:明確錯誤)。
    pub has_key: bool,
    /// 遇 EXT-X-MAP(fMP4 路徑,AU-008.F4)。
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


// spec: AU-008.F1(m3u8 解析:master 選台、media 解析、relative URI、錯誤格式)
#[cfg(test)]
mod tests {
    use super::*;

    // spec: AU-008.F1(master playlist:BANDWIDTH 選最高、URI 解析)
    #[test]
    fn parse_master_picks_highest_bandwidth() {
        let text = "#EXTM3U\n#EXT-X-VERSION:3\n\
            #EXT-X-STREAM-INF:BANDWIDTH=56000,CODECS=\"mp4a.40.5\"\nlow.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=150000,CODECS=\"mp4a.40.2\"\nhigh.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=112000\nmid.m3u8\n";
        let variants = parse_master(text, "https://example.com/live/index.m3u8").expect("parse");
        assert_eq!(variants.len(), 3);
        let best = variants.iter().max_by_key(|v| v.bandwidth).unwrap();
        assert_eq!(best.bandwidth, 150_000);
        assert_eq!(best.url, "https://example.com/live/high.m3u8");
        assert_eq!(best.codecs.as_deref(), Some("mp4a.40.2"));
    }

    // spec: AU-008.F1(master 無 variant → 錯誤)
    #[test]
    fn parse_master_rejects_empty() {
        assert!(parse_master("#EXTM3U\n#EXT-X-VERSION:3\n", "https://e.com/i.m3u8").is_err());
    }

    // spec: AU-008.F1(media playlist:EXTINF/target duration/media sequence/VOD)
    #[test]
    fn parse_media_extracts_segments_and_flags() {
        let text = "#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:100\n#EXT-X-TARGETDURATION:6\n\
            #EXTINF:6.4, no desc\nseg1.ts\n#EXTINF:6.4, no desc\nseg2.ts\n#EXT-X-ENDLIST\n";
        let pl = parse_media(text, "https://example.com/a/index.m3u8").expect("parse");
        assert_eq!(pl.segments.len(), 2);
        assert_eq!(pl.segments[0].url, "https://example.com/a/seg1.ts");
        assert_eq!(pl.segments[1].duration, Some(6.4));
        assert_eq!(pl.target_duration, Some(6));
        assert_eq!(pl.media_sequence, 100);
        assert!(pl.is_vod);
        assert!(!pl.has_key && !pl.has_map);
    }

    // spec: AU-008.F1(相對 URI:同目錄與 root-relative 皆須正確解析 — FIP 實測格式)
    #[test]
    fn resolve_uri_handles_relative_forms() {
        let base = "https://stream.radiofrance.fr/fip/fip.m3u8";
        assert_eq!(resolve_uri(base, "fip_lofi.m3u8"), "https://stream.radiofrance.fr/fip/fip_lofi.m3u8");
        assert_eq!(resolve_uri(base, "/accs3/fip/x.ts"), "https://stream.radiofrance.fr/accs3/fip/x.ts");
        assert_eq!(resolve_uri(base, "https://other.com/y.m3u8"), "https://other.com/y.m3u8");
    }

    // spec: AU-008.F1(無路徑 base 的 root-relative)
    #[test]
    fn resolve_uri_base_without_path() {
        assert_eq!(resolve_uri("https://e.com/i.m3u8", "/a.ts"), "https://e.com/a.ts");
        assert_eq!(resolve_uri("https://e.com/i.m3u8", "a.ts"), "https://e.com/a.ts");
    }

    // spec: AU-008.F7(EXT-X-KEY 加密偵測 — 本版不支援、明確錯誤)
    #[test]
    fn detect_encrypted_playlist() {
        let text = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"https://k/example.key\"\n\
            #EXTINF:4.0,\nseg1.ts\n";
        let pl = parse_media(text, "https://example.com/i.m3u8").expect("parse");
        assert!(pl.has_key);

        let none = "#EXTM3U\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:4.0,\nseg1.ts\n";
        let pl2 = parse_media(none, "https://example.com/i.m3u8").expect("parse");
        assert!(!pl2.has_key);
    }

    // spec: AU-008.F1(EXT-X-MAP fMP4 標記與 URI 解析 — F4)
    #[test]
    fn detect_fmp4_map() {
        let text = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:4.0,\nseg1.m4s\n";
        let pl = parse_media(text, "https://example.com/live/i.m3u8").expect("parse");
        assert!(pl.has_map);
        assert_eq!(pl.map_uri.as_deref(), Some("https://example.com/live/init.mp4"));
    }

    // spec: AU-008.F1(BYTERANGE 記錄但不支援)
    #[test]
    fn detect_byte_range() {
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\n#EXT-X-BYTERANGE:1000@0\nseg.ts\n";
        let pl = parse_media(text, "https://example.com/i.m3u8").expect("parse");
        assert!(pl.segments[0].byte_range);
    }

    // spec: AU-008.F1(清單形態偵測)
    #[test]
    fn playlist_kind_detection() {
        assert_eq!(playlist_kind("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\na.m3u8\n"), Some("master"));
        assert_eq!(playlist_kind("#EXTM3U\n#EXTINF:4,\na.ts\n"), Some("media"));
        assert_eq!(playlist_kind("garbage"), None);
    }

    // spec: AU-008.F1(格式錯誤:空清單/無區段)
    #[test]
    fn parse_media_rejects_empty() {
        assert!(parse_media("#EXTM3U\n", "https://e.com/i.m3u8").is_err());
    }

    // spec: AU-008.F1(discontinuity 計數 — T13 接縫處理用)
    #[test]
    fn count_discontinuities() {
        let text = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\na.ts\n#EXT-X-DISCONTINUITY\n\
            #EXTINF:4.0,\nb.ts\n";
        let pl = parse_media(text, "https://e.com/i.m3u8").expect("parse");
        assert_eq!(pl.discontinuities, 1);
    }
}