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