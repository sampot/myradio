//! spike-formats 解碼驗證 — AU-009 前期數據(供 ADR-002)。
//!
//! fixtures:ffmpeg 合成音正弦波(無版權);HE-AAC/AAC+ 本機 ffmpeg 無
//! libfdk_aac 編碼器,改以真實串流 e2e(ignored)+ 手動驗收覆蓋。

use std::path::{Path, PathBuf};

use spike_formats::decode;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

// spec: AU-009.F2(FDK 接管 AAC — ADTS 容器)
#[test]
fn fdk_decodes_aac_adts_fixture() {
    let s = decode::decode(Some(&fixture("tone_aac_lc.aac")), None, None, None).expect("adts decode");
    assert_eq!(s.codec, "aac");
    assert_eq!(s.sample_rate, Some(44_100));
    assert!(s.peak > 0.05, "peak too low: {}", s.peak);
    assert!(s.duration_secs > 2.5 && s.duration_secs < 3.5, "duration: {}", s.duration_secs);
}

// spec: AU-009.F2(FDK 接管 AAC — MP4 容器、extra_data/ASC 路徑)
#[test]
fn fdk_decodes_aac_mp4_fixture() {
    let s = decode::decode(Some(&fixture("tone_aac_lc.m4a")), None, None, None).expect("mp4 decode");
    assert_eq!(s.codec, "aac");
    assert!(s.peak > 0.05, "peak too low: {}", s.peak);
    assert!(s.duration_secs > 2.5, "duration: {}", s.duration_secs);
}

// spec: AU-009.F1(Opus adapter — OGG 容器)
#[test]
fn opus_adapter_decodes_ogg_fixture() {
    let s = decode::decode(Some(&fixture("tone_opus.ogg")), None, None, None).expect("opus decode");
    assert_eq!(s.codec, "opus");
    assert_eq!(s.sample_rate, Some(48_000));
    assert!(s.peak > 0.05, "peak too low: {}", s.peak);
    assert!(s.duration_secs > 2.5, "duration: {}", s.duration_secs);
}

// spec: AU-009.N3(回歸:自訂 registry 下原生 MP3 路徑不受影響)
#[test]
fn native_mp3_unaffected_by_custom_registry() {
    let s = decode::decode(Some(&fixture("tone_mp3.mp3")), None, None, None).expect("mp3 decode");
    assert_eq!(s.codec, "mp3");
    assert_eq!(s.sample_rate, Some(44_100));
    assert!(s.peak > 0.05, "peak too low: {}", s.peak);
}

// spec: AU-009(輔助:WAV 輸出可用於聽驗)
#[test]
fn wav_dump_is_written() {
    let out = std::env::temp_dir().join("spike-formats-test-tone.wav");
    let _ = std::fs::remove_file(&out);
    let s = decode::decode(Some(&fixture("tone_aac_lc.aac")), None, Some(&out), None).expect("decode+wav");
    let meta = std::fs::metadata(&out).expect("wav exists");
    assert!(meta.len() > 44 + 1000, "wav too small: {}", meta.len());
    assert!(s.samples > 0);
    let _ = std::fs::remove_file(&out);
}

// spec: AU-009.F2(HE-AAC 真實串流;URL 可能失效 — 重取法:RB API
// codec=AAC+、hidebroken=true、order=clickcount;2026-12-17 實測:
// 核心 22050Hz → SBR 上取樣輸出 44100Hz,見 ADR-002 spike 記錄)
#[test]
#[ignore = "需要網路:真實 HE-AAC(AAC+)radio 串流"]
fn he_aac_real_stream_decode() {
    let url = std::env::var("SPIKE_HE_AAC_URL")
        .unwrap_or_else(|_| "http://25453.live.streamtheworld.com/SUPER_FMAAC_SC".into());
    let s = decode::decode(None, Some(&url), None, Some(10.0)).expect("HE-AAC stream decode");
    assert_eq!(s.codec, "aac");
    assert!(s.peak > 0.01, "silent stream? peak={}", s.peak);
    // SBR 生效證據:解碼輸出率 = 2× 核心率。電台改版則同步調整此 Assertion。
    assert_eq!(s.decoded_rate, Some(44_100), "SBR 未生效?decoded_rate={:?}", s.decoded_rate);
    eprintln!("{s}");
}

// spec: AU-009.F1(Opus 真實串流;walmradio 為 M0 測試電台家族)
#[test]
#[ignore = "需要網路:真實 Opus radio 串流"]
fn opus_real_stream_decode() {
    let url = std::env::var("SPIKE_OPUS_URL")
        .unwrap_or_else(|_| "https://icecast.walmradio.com:8443/classic_opus".into());
    let s = decode::decode(None, Some(&url), None, Some(10.0)).expect("opus stream decode");
    assert_eq!(s.codec, "opus");
    assert!(s.peak > 0.01, "silent stream? peak={}", s.peak);
    eprintln!("{s}");
}
