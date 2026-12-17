//! HLS(AU-008):m3u8 播放清單解析與區段來源。
//!
//! 邊界:本模組只產出「區段位元組」(TS/fMP4 原始或經Transformacion),
//! 解碼仍走既有 symphonia 管線(`crate::audio::decode`)。線路決策與授權
//! 見 ADR-002;不引入 ffmpeg/外部程式/GPL 函式庫。

pub mod demux;
pub mod playlist;
pub mod source;

use std::time::Duration;

/// URL 是否指向 HLS 清單(AU-008.F1 判定之一;另一判定為回應
/// Content-Type,見 [`is_m3u8_content_type`])。
pub fn is_hls_url(url: &str) -> bool {
    // query/fragment 去除後比對後綴(case-insensitive)。
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.to_ascii_lowercase().ends_with(".m3u8")
}

/// 回應 Content-Type 是否為 HLS 清單(AU-008.F1)。
pub fn is_m3u8_content_type(value: &str) -> bool {
    let mime = value.split(';').next().unwrap_or(value).trim();
    mime.eq_ignore_ascii_case("application/x-mpegurl") || mime.eq_ignore_ascii_case("application/vnd.apple.mpegurl")
}

/// 網路紀律(SY-010):清單/區段請求的逾時。
pub const FETCH_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub const FETCH_TIMEOUT: Duration = Duration::from_secs(30);

// spec: AU-008.F1(HLS 判定:URL 後綴與 Content-Type)
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hls_url_detection() {
        assert!(is_hls_url("https://example.com/live/index.m3u8"));
        assert!(is_hls_url("https://example.com/LIVE/INDEX.M3U8"));
        assert!(is_hls_url("https://example.com/i.m3u8?token=abc"));
        assert!(is_hls_url("https://example.com/i.m3u8#frag"));
        assert!(!is_hls_url("https://example.com/live.mp3"));
        assert!(!is_hls_url("https://example.com/m3u8dir/stream"));
    }

    #[test]
    fn m3u8_content_type_detection() {
        assert!(is_m3u8_content_type("application/x-mpegURL"));
        assert!(is_m3u8_content_type("application/vnd.apple.mpegurl; charset=utf-8"));
        assert!(is_m3u8_content_type("APPLICATION/X-MPEGURL"));
        assert!(!is_m3u8_content_type("audio/mpeg"));
        assert!(!is_m3u8_content_type("video/mp2t"));
    }
}