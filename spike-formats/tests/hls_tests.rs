//! spike-formats HLS 驗證 — AU-008 前期數據(供 ADR-002/T4)。
//!
//! fixtures:ffmpeg 合成音正弦波之 MPEG-TS 區段(無版權問題);
//! 播放清單解析用合成文字。真實電台 e2e 見文末(ignored)。

use std::path::{Path, PathBuf};

use spike_formats::{decode, hls, ts};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

// spec: AU-008.F1(master playlist:BANDWIDTH 選最高、URI 解析)
#[test]
fn parse_master_picks_highest_bandwidth() {
    let text = "#EXTM3U\n#EXT-X-VERSION:3\n\
        #EXT-X-STREAM-INF:BANDWIDTH=56000,CODECS=\"mp4a.40.5\"\nlow.m3u8\n\
        #EXT-X-STREAM-INF:BANDWIDTH=150000,CODECS=\"mp4a.40.2\"\nhigh.m3u8\n\
        #EXT-X-STREAM-INF:BANDWIDTH=112000\nmid.m3u8\n";
    let variants = hls::parse_master(text, "https://example.com/live/index.m3u8").expect("parse");
    assert_eq!(variants.len(), 3);
    let best = variants.iter().max_by_key(|v| v.bandwidth).unwrap();
    assert_eq!(best.bandwidth, 150_000);
    assert_eq!(best.url, "https://example.com/live/high.m3u8");
    assert_eq!(best.codecs.as_deref(), Some("mp4a.40.2"));
}

// spec: AU-008.F1(media playlist:EXTINF/target duration/media sequence/VOD)
#[test]
fn parse_media_extracts_segments_and_flags() {
    let text = "#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:100\n#EXT-X-TARGETDURATION:6\n\
        #EXTINF:6.4, no desc\nseg1.ts\n#EXTINF:6.4, no desc\nseg2.ts\n#EXT-X-ENDLIST\n";
    let pl = hls::parse_media(text, "https://example.com/a/index.m3u8").expect("parse");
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
    assert_eq!(
        hls::resolve_uri(base, "fip_lofi.m3u8"),
        "https://stream.radiofrance.fr/fip/fip_lofi.m3u8"
    );
    assert_eq!(
        hls::resolve_uri(base, "/accs3/fip/x.ts"),
        "https://stream.radiofrance.fr/accs3/fip/x.ts"
    );
    assert_eq!(
        hls::resolve_uri(base, "https://other.com/y.m3u8"),
        "https://other.com/y.m3u8"
    );
}

// spec: AU-008.F7(EXT-X-KEY 加密偵測 — 本版不支援、明確錯誤)
#[test]
fn detect_encrypted_playlist() {
    let text = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"https://k/example.key\"\n\
        #EXTINF:4.0,\nseg1.ts\n";
    let pl = hls::parse_media(text, "https://example.com/i.m3u8").expect("parse");
    assert!(pl.has_key);

    let vod = "#EXTM3U\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:4.0,\nseg1.ts\n";
    let pl2 = hls::parse_media(vod, "https://example.com/i.m3u8").expect("parse");
    assert!(!pl2.has_key);
}

// spec: AU-008.F1(EXT-X-MAP fMP4 標記與 URI 解析 — F4 範圍判定)
#[test]
fn detect_fmp4_map() {
    let text = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:4.0,\nseg1.m4s\n";
    let pl = hls::parse_media(text, "https://example.com/live/i.m3u8").expect("parse");
    assert!(pl.has_map);
    assert_eq!(pl.map_uri.as_deref(), Some("https://example.com/live/init.mp4"));
}

// spec: AU-008.F3(TS 解多工:AAC ADTS 音軌 → ES 可解碼)
#[test]
fn ts_demux_aac_segment() {
    let bytes = std::fs::read(fixture("tone_aac.ts")).expect("fixture");
    let audio = ts::demux_audio(&bytes).expect("demux");
    assert_eq!(audio.stream_type, 0x0F, "AAC ADTS stream_type");
    assert!(!audio.es.is_empty());
    // ES 應為 ADTS 訊框流:12-bit sync(0xFF + 次 byte 高 4 bit)。
    assert_eq!(audio.es[0], 0xFF, "ADTS sync byte");
    assert_eq!(audio.es[1] & 0xF0, 0xF0, "ADTS sync continuation");

    let stats = decode::decode_bytes(&audio.es, None, None).expect("decode ES");
    assert_eq!(stats.codec, "aac");
    assert!(stats.peak > 0.05, "peak too low: {}", stats.peak);
    assert!(stats.duration_secs > 2.5, "duration: {}", stats.duration_secs);
}

// spec: AU-008.F3(TS 解多工:MP3 音軌 → ES 可解碼)
#[test]
fn ts_demux_mp3_segment() {
    let bytes = std::fs::read(fixture("tone_mp3.ts")).expect("fixture");
    let audio = ts::demux_audio(&bytes).expect("demux");
    assert!(matches!(audio.stream_type, 0x03 | 0x04), "MP3 stream_type: {:#04X}", audio.stream_type);

    let stats = decode::decode_bytes(&audio.es, None, None).expect("decode ES");
    assert_eq!(stats.codec, "mp3");
    assert!(stats.peak > 0.05, "peak too low: {}", stats.peak);
}

// spec: AU-008.F3(錯誤處理:非 TS、長度不對齊、空區段)
#[test]
fn ts_demux_rejects_garbage() {
    let err = ts::demux_audio(&[]).unwrap_err();
    assert!(err.contains("empty"), "{err}");
    let err = ts::demux_audio(&[0u8; 100]).unwrap_err();
    assert!(err.contains("multiple"), "{err}");
    let err = ts::demux_audio(&[0x00; 188]).unwrap_err();
    assert!(err.contains("sync"), "{err}");
}

// spec: AU-008.F1(清單形態偵測)
#[test]
fn playlist_kind_detection() {
    assert_eq!(hls::playlist_kind("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\na.m3u8\n"), Some("master"));
    assert_eq!(hls::playlist_kind("#EXTM3U\n#EXTINF:4,\na.ts\n"), Some("media"));
    assert_eq!(hls::playlist_kind("garbage"), None);
}

// spec: AU-008.F4(fMP4/CMAF 路徑驗證:init section + media section 串接
// 餵 symphonia isomp4 — 結果決定 F4 本版是否含;fixture 為 ffmpeg
// empty_moov+frag_keyframe 分段 MP4,切於第一個 moof 邊界)
#[test]
fn fmp4_init_plus_media_decode() {
    let init = std::fs::read(fixture("tone_fmp4_init.mp4")).expect("init fixture");
    let media = std::fs::read(fixture("tone_fmp4_media.mp4")).expect("media fixture");
    let mut payload = init;
    payload.extend_from_slice(&media);
    match decode::decode_bytes(&payload, None, None) {
        Ok(stats) => {
            eprintln!("fMP4 可解:{stats}");
            assert_eq!(stats.codec, "aac");
            assert!(stats.peak > 0.05, "peak too low: {}", stats.peak);
        }
        Err(e) => {
            // 不可行也是有效結論(F4 延後 backlog)— 記錄明確錯誤形態。
            eprintln!("fMP4 不可解(isomp4 不吃 fragmentation):{e}");
            assert!(e.to_string().contains("moov") || e.to_string().contains("probe") || e.to_string().contains("fragment") || e.to_string().contains("Unsupported"), "未預期錯誤形態:{e}");
        }
    }
}

// spec: AU-008.F2/F3(端到端:真實 HLS 電台 — BBC Radio 4 48k,HE-AAC
// (CODECS=mp4a.40.5)經 TS 封裝;master→variant→段→TS→ES→FDK 解碼。
// URL 失效時重取:RB API hls=1 + clickcount 遞減,見 plans/v0.3.0.md)
#[test]
#[ignore = "需要網路:真實 HLS 電台(BBC Radio 4 HE-AAC)"]
fn hls_real_station_bbc_he_aac() {
    let url = std::env::var("SPIKE_HLS_URL")
        .unwrap_or_else(|_| "http://as-hls-ww-live.akamaized.net/pool_55057080/live/ww/bbc_radio_fourfm/bbc_radio_fourfm.isml/bbc_radio_fourfm-audio%3d48000.m3u8".into());
    let text = hls::fetch_text(&url).expect("fetch playlist");
    let pl = hls::parse_media(&text, &url).expect("parse media");
    assert!(!pl.has_key, " unexpectedly encrypted");
    let segs = &pl.segments[..pl.segments.len().min(3)];
    let mut payload = Vec::new();
    for s in segs {
        let bytes = hls::fetch_bytes(&s.url).expect("fetch segment");
        let audio = ts::demux_audio(&bytes).expect("demux");
        payload.extend_from_slice(&audio.es);
    }
    let stats = decode::decode_bytes(&payload, None, Some(10.0)).expect("decode");
    assert_eq!(stats.codec, "aac");
    assert!(stats.peak > 0.01, "silent? peak={}", stats.peak);
    eprintln!("{stats}");
}

// spec: AU-008.F2/F3(端到端:真實 HLS 電台 — FIP,AAC-LC 經 TS、
// root-relative 區段 URI)
#[test]
#[ignore = "需要網路:真實 HLS 電台(FIP AAC-LC)"]
fn hls_real_station_fip_aac() {
    let url = std::env::var("SPIKE_HLS_URL_FIP")
        .unwrap_or_else(|_| "https://stream.radiofrance.fr/fip/fip.m3u8".into());
    let text = hls::fetch_text(&url).expect("fetch master");
    let variants = hls::parse_master(&text, &url).expect("parse master");
    let best = variants.iter().min_by_key(|v| v.bandwidth).unwrap(); // lofi 頻寬最小、最穩
    let mtext = hls::fetch_text(&best.url).expect("fetch media");
    let pl = hls::parse_media(&mtext, &best.url).expect("parse media");
    let segs = &pl.segments[..pl.segments.len().min(3)];
    let mut payload = Vec::new();
    for s in segs {
        let bytes = hls::fetch_bytes(&s.url).expect("fetch segment");
        let audio = ts::demux_audio(&bytes).expect("demux");
        payload.extend_from_slice(&audio.es);
    }
    let stats = decode::decode_bytes(&payload, None, Some(10.0)).expect("decode");
    assert_eq!(stats.codec, "aac");
    assert!(stats.peak > 0.01, "silent? peak={}", stats.peak);
    eprintln!("{stats}");
}
