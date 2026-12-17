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

    // spec: AU-008.F4(init section + media section 串接於主線 registry 可解 —
    // 主線前提驗證;fixture 為 ffmpeg 分段 MP4,切於第一個 moof 邊界)
    #[test]
    fn fmp4_init_plus_media_decodes() {
        use crate::audio::codec_registry::codec_registry;
        use symphonia::core::codecs::audio::AudioDecoderOptions;
        use symphonia::core::codecs::CodecParameters;
        use symphonia::core::formats::{FormatOptions, TrackType};
        use symphonia::core::formats::probe::Hint;
        use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource};
        use symphonia::core::meta::MetadataOptions;

        let fx = |name: &str| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(name)
        };
        let mut payload = std::fs::read(fx("tone_fmp4_init.mp4")).expect("init fixture");
        payload.extend_from_slice(&std::fs::read(fx("tone_fmp4_media.mp4")).expect("media fixture"));

        let mss = MediaSourceStream::new(
            Box::new(ReadOnlySource::new(std::io::Cursor::new(payload))),
            MediaSourceStreamOptions::default(),
        );
        let mut fmt = symphonia::default::get_probe()
            .probe(&Hint::new(), mss, FormatOptions::default(), MetadataOptions::default())
            .expect("fMP4 串接探測");
        let track = fmt.default_track(TrackType::Audio).expect("音軌");
        let acp = match track.codec_params.clone() {
            Some(CodecParameters::Audio(a)) => a,
            other => panic!("非音訊參數:{other:?}"),
        };
        let mut dec = codec_registry()
            .make_audio_decoder(&acp, &AudioDecoderOptions::default())
            .expect("解碼器");
        let mut samples: u64 = 0;
        while let Ok(Some(p)) = fmt.next_packet() {
            if let Ok(buf) = dec.decode(&p) {
                samples += buf.samples_interleaved() as u64;
            }
        }
        assert!(samples > 0, "fMP4 init+media 串接應產出取樣");
    }
}