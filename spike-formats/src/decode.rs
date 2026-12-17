//! 解碼驗證:probe → 自建 registry 取解碼器 → 解碼統計(選寫 WAV)。
//!
//! 檔案與 HTTP 串流兩條來源共用同一解碼路徑;串流用於真實電台
//! (HE-AAC/AAC+、Opus、其後 HLS)的實測驗證。

use std::error::Error;
use std::fmt;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

use symphonia::core::codecs::audio::well_known::{CODEC_ID_AAC, CODEC_ID_FLAC, CODEC_ID_MP3, CODEC_ID_OPUS, CODEC_ID_VORBIS};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::formats::probe::Hint;

use crate::registry::codec_registry;
use crate::wav::WavWriter;

/// 可讀的 codec 名稱(well-known ID 比對;未知者以 hex 顯示)。
fn codec_name(id: symphonia::core::codecs::audio::AudioCodecId) -> String {
    if id == CODEC_ID_AAC {
        "aac".into()
    } else if id == CODEC_ID_MP3 {
        "mp3".into()
    } else if id == CODEC_ID_OPUS {
        "opus".into()
    } else if id == CODEC_ID_VORBIS {
        "vorbis".into()
    } else if id == CODEC_ID_FLAC {
        "flac".into()
    } else {
        format!("{id:?}")
    }
}

/// 解碼結果統計(供 spike 判讀與測試斷言)。
#[derive(Debug, Clone, Default)]
pub struct DecodeStats {
    /// 容器格式短名(如 "adts"、"ogg"、"isomp4")。
    pub container: String,
    /// 解碼器 codec 短名(如 "aac"、"opus"、"mp3")。
    pub codec: String,
    pub sample_rate: Option<u32>,
    /// 解碼器實際輸出的取樣率(HE-AAC+SBR 時 = 2× 核心率;核心率見 sample_rate)。
    pub decoded_rate: Option<u32>,
    pub channels: usize,
    pub packets: u64,
    /// 交錯取樣總數(= frames × channels)。
    pub samples: u64,
    pub peak: f32,
    pub rms: f32,
    /// samples / channels / sample_rate。
    pub duration_secs: f64,
    /// 平方和累計(計算全域 RMS 用;非公開欄位)。
    sum_sq: f64,
}

impl fmt::Display for DecodeStats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "container={} codec={} {}Hz(decoded {}Hz) {}ch packets={} samples={} peak={:.4} rms={:.4} duration={:.2}s",
            self.container, self.codec,
            self.sample_rate.unwrap_or(0), self.decoded_rate.unwrap_or(0), self.channels,
            self.packets, self.samples, self.peak, self.rms, self.duration_secs
        )
    }
}

/// reqwest blocking 回應包成 blocking `Read`(含逾時),供串流 probe/解碼。
struct UrlSource {
    resp: reqwest::blocking::Response,
}

impl std::io::Read for UrlSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.resp.read(buf)
    }
}

fn open_source(file: Option<&Path>, url: Option<&str>) -> Result<Box<dyn MediaSource>, Box<dyn Error>> {
    match (file, url) {
        // File 直接實作 MediaSource(可 seek)— isomp4 等容器需要 seek 到 moov。
        (Some(p), None) => Ok(Box::new(File::open(p)?)),
        (None, Some(u)) => {
            let client = reqwest::blocking::Client::builder()
                .user_agent(concat!("spike-formats/", env!("CARGO_PKG_VERSION"), " (v0.3.0 format spike)"))
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(30))
                .build()?;
            let resp = client.get(u).send()?;
            if !resp.status().is_success() {
                return Err(format!("HTTP {}: {u}", resp.status()).into());
            }
            Ok(Box::new(ReadOnlySource::new(UrlSource { resp })))
        }
        _ => Err("need exactly one of <file> or <url>".into()),
    }
}

/// probe + 解碼;`max_secs` 限制解碼時長(串流防呆),`wav_out` 選寫 16-bit PCM。
pub fn decode(
    file: Option<&Path>,
    url: Option<&str>,
    wav_out: Option<&Path>,
    max_secs: Option<f64>,
) -> Result<DecodeStats, Box<dyn Error>> {
    decode_source(open_source(file, url)?, wav_out, max_secs)
}

/// 解碼記憶體中的位元組(HLS 區段剝出的 ES 等;可 seek,Cursor 來源)。
pub fn decode_bytes(
    bytes: &[u8],
    wav_out: Option<&Path>,
    max_secs: Option<f64>,
) -> Result<DecodeStats, Box<dyn Error>> {
    decode_source(Box::new(std::io::Cursor::new(bytes.to_vec())), wav_out, max_secs)
}

/// WAV 寫入狀態:延遲到首個解碼輸出後建立(HE-AAC 輸出率 = 2× 核心率)。
struct WavState {
    path: PathBuf,
    writer: Option<WavWriter>,
}

/// probe + 解碼核心:一切來源最終彙聚於此。
fn decode_source(
    reader: Box<dyn MediaSource>,
    wav_out: Option<&Path>,
    max_secs: Option<f64>,
) -> Result<DecodeStats, Box<dyn Error>> {
    let mss = MediaSourceStream::new(reader, MediaSourceStreamOptions::default());

    let mut fmt = symphonia::default::get_probe()
        .probe(&Hint::new(), mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| format!("probe failed: {e}"))?;

    let mut stats = DecodeStats {
        container: fmt.format_info().short_name.to_string(),
        ..Default::default()
    };

    let track = fmt
        .default_track(TrackType::Audio)
        .ok_or("no audio track")?;
    let acp = match &track.codec_params {
        Some(CodecParameters::Audio(a)) => a.clone(),
        _ => return Err("track has no audio codec params".into()),
    };
    stats.codec = codec_name(acp.codec);
    stats.sample_rate = acp.sample_rate;
    stats.channels = acp.channels.as_ref().map(|c| c.count()).unwrap_or(2).max(1);

    let mut decoder = codec_registry()
        .make_audio_decoder(&acp, &AudioDecoderOptions::default())
        .map_err(|e| format!("decoder creation failed: {e}"))?;

    let mut wav_state: Option<WavState> = wav_out
        .map(|p| WavState { path: p.to_path_buf(), writer: None });

    let rate = f64::from(stats.sample_rate.unwrap_or(48_000));
    let max_samples = (max_secs.unwrap_or(f64::from(u32::MAX)) * rate * stats.channels as f64) as u64;

    let mut decoded: Vec<f32> = Vec::with_capacity(8192);
    loop {
        match fmt.next_packet() {
            Ok(Some(packet)) => {
                stats.packets += 1;
                match decoder.decode(&packet) {
                    Ok(buf) => {
                        let n = buf.samples_interleaved();
                        if n == 0 {
                            continue;
                        }
                        if stats.decoded_rate.is_none() {
                            stats.decoded_rate = Some(buf.spec().rate());
                            // WAV 延遲到此時建立:HE-AAC 解碼輸出率 = 2× 核心率,
                            // 用核心率寫 WAV 會慢半拍。
                            if let Some(ws) = wav_state.as_mut() {
                                if ws.writer.is_none() {
                                    let wrate = stats.decoded_rate.unwrap_or(rate as u32);
                                    ws.writer = Some(WavWriter::create(&ws.path, wrate, stats.channels as u16)?);
                                }
                            }
                        }
                        decoded.clear();
                        decoded.resize(n, 0.0);
                        buf.copy_to_slice_interleaved(decoded.as_mut_slice());

                        let mut sum = 0f64;
                        let mut peak = 0f32;
                        for &s in &decoded {
                            sum += f64::from(s) * f64::from(s);
                            let a = s.abs();
                            if a > peak {
                                peak = a;
                            }
                        }
                        stats.sum_sq += sum;
                        stats.peak = stats.peak.max(peak);
                        stats.samples += decoded.len() as u64;

                        if let Some(ws) = wav_state.as_mut() {
                            if let Some(w) = ws.writer.as_mut() {
                                w.write(&decoded)?;
                            }
                        }

                        if stats.samples >= max_samples {
                            break;
                        }
                    }
                    Err(e) => return Err(format!("decode error after {} packets: {e}", stats.packets).into()),
                }
            }
            Ok(None) => break,
            Err(SymError::ResetRequired) => return Err("ResetRequired (unexpected on a live stream)".into()),
            Err(e) => return Err(format!("format error: {e}").into()),
        }
    }

    let eff_rate = stats.decoded_rate.map(f64::from).unwrap_or(rate);
    stats.duration_secs = stats.samples as f64 / stats.channels as f64 / eff_rate;
    if stats.samples > 0 {
        stats.rms = (stats.sum_sq / stats.samples as f64).sqrt() as f32;
    }
    Ok(stats)
}
