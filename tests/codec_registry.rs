//! AU-009.F1/F2(解碼路由)+ N3(回歸)— 自建 codec registry 的免網路驗證。
//!
//! 路由 proof:HE-AAC(SBR)ASC 與 Opus 在預設 registry 無法建立解碼器、
//! 在 [`myradio::audio::codec_registry`] 可以;fixture 解碼確認既有路徑
//! (MP3/AAC-LC)與新路徑(Opus)都實際產出取樣。

use std::fs::File;
use std::path::PathBuf;

use symphonia::core::audio::Channels;
use symphonia::core::codecs::audio::well_known::{CODEC_ID_AAC, CODEC_ID_OPUS};
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoderOptions};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;

use myradio::audio::codec_registry::codec_registry;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

/// HE-AAC(AAC+)最小 AudioSpecificConfig:otype=SBR、核心 22050Hz mono、
/// SBR 輸出 44100Hz、核心 LC、長幀。位元組:
/// `00101 0111 0001 0100 00010 0` → 2B 8A 08。
fn he_aac_asc() -> Vec<u8> {
    vec![0x2B, 0x8A, 0x08]
}

fn aac_acp(extra_data: Option<Vec<u8>>, rate: u32, ch: u16) -> AudioCodecParameters {
    AudioCodecParameters {
        codec: CODEC_ID_AAC,
        sample_rate: Some(rate),
        channels: Some(Channels::Discrete(ch)),
        extra_data: extra_data.map(Into::into),
        ..Default::default()
    }
}

fn create_default(acp: &AudioCodecParameters) -> symphonia::core::errors::Result<()> {
    symphonia::default::get_codecs()
        .make_audio_decoder(acp, &AudioDecoderOptions::default())
        .map(|_| ())
}

fn create_custom(acp: &AudioCodecParameters) -> symphonia::core::errors::Result<()> {
    codec_registry()
        .make_audio_decoder(acp, &AudioDecoderOptions::default())
        .map(|_| ())
}

// spec: AU-009.F2(HE-AAC 路由:原生 AAC 僅 LC、SBR 被拒;FDK adapter 承接)
#[test]
fn he_aac_routes_to_fdk_decoder() {
    let acp = aac_acp(Some(he_aac_asc()), 22_050, 1);
    assert!(
        create_default(&acp).is_err(),
        "原生 AAC 應拒絕 SBR(HE-AAC)— 此測試前提失效?"
    );
    create_custom(&acp).expect("FDK adapter 應能建立 HE-AAC 解碼器");
}

// spec: AU-009.F1(Opus 路由:原生無 Opus 實作;libopus adapter 承接)
#[test]
fn opus_routes_to_adapter_decoder() {
    let acp = AudioCodecParameters {
        codec: CODEC_ID_OPUS,
        sample_rate: Some(48_000),
        channels: Some(Channels::Discrete(2)),
        ..Default::default()
    };
    assert!(create_default(&acp).is_err(), "symphonia 原生無 Opus — 前提失效?");
    create_custom(&acp).expect("libopus adapter 應能建立 Opus 解碼器");
}

// spec: AU-009.N3(AAC-LC 回歸:自訂 registry 下仍走可得解碼器)
#[test]
fn aac_lc_still_routes() {
    // 無 extra_data:FDK 以 LC 處理、原生亦可;重點是自訂 registry 不回歸。
    let acp = aac_acp(None, 44_100, 2);
    create_custom(&acp).expect("AAC-LC 應可建立解碼器");
}

/// 探測 fixture → 自訂 registry 解碼全部封包 → (codec 名稱, 取樣數)。
fn decode_fixture(name: &str) -> (String, u64) {
    let file = File::open(fixture(name)).expect("fixture 檔存在");
    let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
    let mut fmt = symphonia::default::get_probe()
        .probe(&Hint::new(), mss, FormatOptions::default(), MetadataOptions::default())
        .unwrap_or_else(|e| panic!("{name} 探測失敗:{e}"));
    let track = fmt.default_track(TrackType::Audio).expect("有音軌");
    let acp = match track.codec_params.as_ref() {
        Some(CodecParameters::Audio(a)) => a.clone(),
        other => panic!("{name} 非音訊參數:{other:?}"),
    };
    let codec = format!("{:?}", acp.codec);
    let mut dec = codec_registry()
        .make_audio_decoder(&acp, &AudioDecoderOptions::default())
        .expect("解碼器建立");
    let mut samples: u64 = 0;
    loop {
        match fmt.next_packet() {
            Ok(Some(p)) => {
                if let Ok(buf) = dec.decode(&p) {
                    samples += buf.samples_interleaved() as u64;
                }
            }
            Ok(None) => break,
            Err(symphonia::core::errors::Error::ResetRequired) => break,
            Err(_) => break,
        }
    }
    (codec, samples)
}

// spec: AU-009.F1(Opus fixture 實解:探測→adapter→取樣)
#[test]
fn opus_fixture_decodes() {
    let (_codec, samples) = decode_fixture("tone_opus.ogg");
    assert!(samples > 0, "Opus fixture 應產出取樣");
}

// spec: AU-009.N3(MP3 回歸)
#[test]
fn mp3_fixture_decodes() {
    let (_codec, samples) = decode_fixture("tone_mp3.mp3");
    assert!(samples > 0, "MP3 fixture 應產出取樣");
}

// spec: AU-009.N3(AAC-LC ADTS 回歸)
#[test]
fn aac_lc_fixture_decodes() {
    let (_codec, samples) = decode_fixture("tone_aac_lc.aac");
    assert!(samples > 0, "AAC-LC fixture 應產出取樣");
}

// --- 真實串流 e2e(需網路;URL 可經環境變數覆寫)---

/// 抓取 URL 前 `cap` 位元組(下載中斷/靜默即回傳已得部分)。
fn fetch_capped(url: &str, cap: usize) -> Vec<u8> {
    use std::io::Read;
    let client = reqwest::blocking::Client::builder()
        .user_agent("MyRadio/dev-test")
        .build()
        .expect("http client");
    let mut resp = client.get(url).send().expect("串流可連線");
    let mut buf = Vec::with_capacity(cap.min(1 << 20));
    let body = resp.by_ref();
    while buf.len() < cap {
        let mut tmp = vec![0u8; 64 * 1024];
        match body.read(&mut tmp) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                tmp.truncate(n);
                buf.extend_from_slice(&tmp);
            }
        }
    }
    buf
}

/// 位元組餵入解碼緒(與 decode.rs 內 run_fixture 同構):Ready → DeviceCfg → Ended。
fn run_bytes(bytes: Vec<u8>) -> (u32, usize, usize) {
    use myradio::audio::buffer::AudioBuffer;
    use myradio::audio::decode::{run, Ctrl, DeviceCfg};
    use myradio::audio::stream::Chunk;
    use std::sync::Arc;

    let (chunk_tx, chunk_rx) = crossbeam_channel::unbounded();
    let (ctrl_tx, ctrl_rx) = crossbeam_channel::unbounded();
    let (devcfg_tx, devcfg_rx) = crossbeam_channel::unbounded();
    let buffer = Arc::new(AudioBuffer::new(48_000 * 2 * 20));
    for c in bytes.chunks(16 * 1024) {
        chunk_tx.send(Chunk::Audio(c.to_vec())).unwrap();
    }
    drop(chunk_tx);
    let buf2 = Arc::clone(&buffer);
    std::thread::spawn(move || run(chunk_rx, ctrl_tx, devcfg_rx, myradio::audio::gain_from(100, false), buf2));

    let ready = match ctrl_rx.recv_timeout(std::time::Duration::from_secs(20)) {
        Ok(Ctrl::Ready { rate, ch, .. }) => (rate, ch),
        other => panic!("expected Ready, got {other:?}"),
    };
    let _ = devcfg_tx.send(DeviceCfg { rate: 48_000, ch: 2 });
    match ctrl_rx.recv_timeout(std::time::Duration::from_secs(20)) {
        Ok(Ctrl::Ended(_)) | Err(_) => {}
        other => panic!("expected Ended, got {other:?}"),
    }
    (ready.0, ready.1, buffer.filled())
}

// spec: AU-009.F2(HE-AAC 真實串流;URL 可能失效 — 重取法:RB API
// codec=AAC+、hidebroken=true;2026-12-17 實測見 ADR-002 spike 記錄)
#[test]
#[ignore = "需要網路:真實 HE-AAC(AAC+)radio 串流"]
fn he_aac_real_stream_e2e() {
    let url = std::env::var("MYRADIO_HE_AAC_URL")
        .unwrap_or_else(|_| "http://25453.live.streamtheworld.com/SUPER_FMAAC_SC".into());
    let bytes = fetch_capped(&url, 2_000_000);
    assert!(bytes.len() > 10_000, "串流資料過少:{}", bytes.len());
    let (rate, _ch, samples) = run_bytes(bytes);
    assert!(rate > 0);
    assert!(samples > 0, "HE-AAC 串流應產出取樣(SBR 輸出率={rate}Hz)");
}

// spec: AU-009.F1(Opus 真實串流;walmradio 為 M0 測試電台家族)
#[test]
#[ignore = "需要網路:真實 Opus radio 串流"]
fn opus_real_stream_e2e() {
    let url = std::env::var("MYRADIO_OPUS_URL")
        .unwrap_or_else(|_| "https://icecast.walmradio.com:8443/classic_opus".into());
    let bytes = fetch_capped(&url, 2_000_000);
    assert!(bytes.len() > 10_000, "串流資料過少:{}", bytes.len());
    let (rate, _ch, samples) = run_bytes(bytes);
    assert_eq!(rate, 48_000);
    assert!(samples > 0, "Opus 串流應產出取樣");
}