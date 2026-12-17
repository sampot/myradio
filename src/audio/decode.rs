//! Decode thread: probe the stream with symphonia, decode packets, convert to
//! the device format (rate/channels) and feed the shared [`AudioBuffer`].
//!
//! Ported from the validated M0 spike (`spike/src/decode.rs`) with these
//! product changes: volume/mute is applied from a shared atomic gain, errors
//! are classified into [`StreamError`], and progress is reported via `Ctrl`
//! events instead of stderr.

use std::io::{self, Read};
use std::sync::{Arc, Mutex};

use crossbeam_channel::{Receiver, Sender};
use symphonia::core::codecs::audio::{AudioCodecId, AudioDecoderOptions};
use symphonia::core::codecs::CodecParameters;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource};
use symphonia::core::meta::MetadataOptions;

use crate::audio::buffer::AudioBuffer;
use crate::audio::codec_registry::codec_registry;
use crate::audio::loopcheck::LoopDetector;
use crate::audio::stream::{Chunk, SessionEnd};
use crate::audio::stream_err::StreamError;
use crate::audio::{read_gain, GainRef};

/// Decode thread → engine.
#[derive(Debug)]
pub enum Ctrl {
    /// 格式已探測且首個可解碼封包已確認;串流實際輸出 `rate` Hz / `ch` 聲道
    /// (SBR 調整後),`codec` 為顯示名(AU-009.F4;空=未知)。
    Ready { rate: u32, ch: usize, codec: &'static str },
    /// Initialization failed with a classified error.
    Failed(StreamError),
    /// The session ended (stream closed, decode error, …).
    Ended(SessionEnd),
    /// 串流內容疑似循環片段(見 [`crate::audio::loopcheck`])。非終止性:
    /// 解碼續行,引擎轉發為 [`crate::audio::Event::StreamSuspectLoop`]。
    SuspectLoop,
}

/// Engine → decode thread: the output device configuration to convert to.
#[derive(Debug, Clone, Copy)]
pub struct DeviceCfg {
    pub rate: u32,
    pub ch: u16,
}

/// Bridges a crossbeam channel of network chunks into a blocking `Read`.
struct ChannelSource {
    rx: Mutex<Receiver<Chunk>>,
    cur: Vec<u8>,
    pos: usize,
    end: Arc<Mutex<Option<SessionEnd>>>,
}

impl Read for ChannelSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            if self.pos < self.cur.len() {
                let n = buf.len().min(self.cur.len() - self.pos);
                buf[..n].copy_from_slice(&self.cur[self.pos..self.pos + n]);
                self.pos += n;
                return Ok(n);
            }
            // Need the next chunk (blocks).
            let chunk = {
                let rx = self.rx.lock().unwrap();
                match rx.recv() {
                    Ok(Chunk::Audio(v)) => v,
                    Ok(Chunk::End(r)) => {
                        *self.end.lock().unwrap() = Some(r);
                        return Ok(0); // EOF for symphonia
                    }
                    Err(_) => return Ok(0), // channel disconnected
                }
            };
            self.cur = chunk;
            self.pos = 0;
            if self.cur.is_empty() {
                continue;
            }
        }
    }
}

/// Converts decoded samples to the device's rate/channels.
///
/// - Sample rate: linear interpolation resampler over a small FIFO.
/// - Channels: 1↔2 remap; anything else is a crude clamp (warns once).
struct Converter {
    in_rate: u32,
    out_rate: u32,
    in_ch: usize,
    out_ch: usize,
    /// Valid input samples live in `fifo[offset..]`.
    fifo: Vec<f32>,
    offset: usize,
    /// Fractional frame position, relative to `offset`.
    read_pos: f64,
    remap_warned: bool,
}

impl Converter {
    fn new(in_rate: u32, in_ch: usize, out_rate: u32, out_ch: usize) -> Self {
        Self { in_rate, out_rate, in_ch, out_ch, fifo: Vec::new(), offset: 0, read_pos: 0.0, remap_warned: false }
    }

    fn push(&mut self, samples: &[f32]) {
        // Compact when at least half of the buffer has been consumed.
        if self.offset > 0 && self.offset * 2 >= self.fifo.len() {
            self.fifo.drain(..self.offset);
            self.offset = 0;
        }
        self.fifo.extend_from_slice(samples);
        // Bound memory: keep at most ~2 s of input.
        let cap = self.in_rate as usize * self.in_ch * 2;
        let valid = self.fifo.len() - self.offset;
        if valid > cap {
            let excess = valid - cap;
            self.offset += excess;
            self.read_pos = (self.read_pos - excess as f64 / self.in_ch as f64).max(0.0);
        }
    }

    /// Convert available input into output frames (interleaved), appending to
    /// `dst`. Returns the number of output frames produced.
    fn drain(&mut self, dst: &mut Vec<f32>, max_frames: usize) -> usize {
        let available = (self.fifo.len() - self.offset) / self.in_ch;
        let need_interp = self.in_rate != self.out_rate;
        if available == 0 || (need_interp && available < 2) {
            return 0;
        }

        let step = self.in_rate as f64 / self.out_rate as f64;
        let mut produced = 0usize;
        let mut frame: Vec<f32> = Vec::with_capacity(self.in_ch.max(self.out_ch));

        while produced < max_frames {
            let pos = self.read_pos + produced as f64 * step;
            let i0 = pos.floor() as usize;
            let frac = pos - i0 as f64;
            if i0 >= available {
                break;
            }
            if frac > 0.0 && i0 + 1 >= available {
                break; // wait for more data to interpolate
            }
            frame.clear();
            let base = self.offset + i0 * self.in_ch;
            let a = &self.fifo[base..base + self.in_ch];
            if frac > 0.0 {
                let b = &self.fifo[base + self.in_ch..base + 2 * self.in_ch];
                let fr = frac as f32;
                frame.extend(a.iter().zip(b).map(|(&x, &y)| x + (y - x) * fr));
            } else {
                frame.extend_from_slice(a);
            }
            self.remap(&frame, dst);
            produced += 1;
        }

        if produced > 0 {
            // Drop consumed input frames, keeping the frame the next output interpolates from.
            let next_pos = self.read_pos + produced as f64 * step;
            let keep_from = (next_pos.floor() as usize).min(available);
            if keep_from > 0 {
                self.offset += keep_from * self.in_ch;
                self.read_pos = next_pos - keep_from as f64;
            }
        }
        produced
    }

    fn remap(&mut self, src: &[f32], dst: &mut Vec<f32>) {
        match (self.in_ch, self.out_ch) {
            (i, o) if i == o => dst.extend_from_slice(src),
            (1, 2) => {
                dst.push(src[0]);
                dst.push(src[0]);
            }
            (2, 1) => dst.push((src[0] + src[1]) * 0.5),
            _ => {
                if !self.remap_warned {
                    tracing::warn!(in_ch = self.in_ch, out_ch = self.out_ch, "crude channel remap");
                    self.remap_warned = true;
                }
                for c in 0..self.out_ch {
                    dst.push(src[c.min(self.in_ch - 1)]);
                }
            }
        }
    }
}

/// Codec 顯示名(AU-009.F4):AAC 以輸出率 2× 探測率偵測 HE-AAC(SBR)。
/// 未知 id → 空字串(UI 不顯示)。
pub fn codec_display(codec: AudioCodecId, probe_rate: u32, out_rate: u32) -> &'static str {
    use symphonia::core::codecs::audio::well_known::{
        CODEC_ID_AAC, CODEC_ID_FLAC, CODEC_ID_MP3, CODEC_ID_OPUS, CODEC_ID_VORBIS,
    };
    if codec == CODEC_ID_AAC {
        return if out_rate == probe_rate * 2 { "AAC+" } else { "AAC" };
    }
    if codec == CODEC_ID_OPUS {
        "Opus"
    } else if codec == CODEC_ID_MP3 {
        "MP3"
    } else if codec == CODEC_ID_VORBIS {
        "Vorbis"
    } else if codec == CODEC_ID_FLAC {
        "FLAC"
    } else {
        ""
    }
}

/// Decode-thread entry point. Runs until the stream ends or errors, then
/// reports via `ctrl_tx`.
pub fn run(
    chunk_rx: Receiver<Chunk>,
    ctrl_tx: Sender<Ctrl>,
    devcfg_rx: Receiver<DeviceCfg>,
    gain: GainRef,
    buffer: Arc<AudioBuffer>,
) {
    let end_slot: Arc<Mutex<Option<SessionEnd>>> = Arc::new(Mutex::new(None));
    let source = ChannelSource { rx: Mutex::new(chunk_rx), cur: Vec::new(), pos: 0, end: end_slot.clone() };
    let mss = MediaSourceStream::new(
        Box::new(ReadOnlySource::new(source)),
        MediaSourceStreamOptions::default(),
    );

    // --- probe the container format ---
    let mut fmt = match symphonia::default::get_probe().probe(
        &Hint::new(),
        mss,
        FormatOptions::default(),
        MetadataOptions::default(),
    ) {
        Ok(f) => f,
        Err(e) => {
            // If the network thread already reported why the stream ended
            // (DNS failure, HTTP error, …), surface that instead of the
            // generic probe failure.
            let net_end = end_slot.lock().ok().and_then(|x| x.clone());
            let err = match &net_end {
                Some(SessionEnd::Network(se)) => se.clone(),
                Some(SessionEnd::StreamEnded) | Some(SessionEnd::Stopped) => {
                    // Nothing arrived: treat as an empty/ended stream.
                    StreamError::other("串流無資料")
                }
                _ => StreamError::unsupported(format!("format probe failed: {e}")),
            };
            let _ = ctrl_tx.send(Ctrl::Failed(err));
            return;
        }
    };
    tracing::debug!(container = fmt.format_info().short_name, "probed");

    // --- audio track & codec parameters ---
    let track = match fmt.default_track(TrackType::Audio) {
        Some(t) => t,
        None => {
            let _ = ctrl_tx.send(Ctrl::Failed(StreamError::unsupported("no audio track")));
            return;
        }
    };
    let acp = match &track.codec_params {
        Some(CodecParameters::Audio(a)) => a.clone(),
        _ => {
            let _ = ctrl_tx.send(Ctrl::Failed(StreamError::unsupported("track has no audio codec params")));
            return;
        }
    };
    let rate = match acp.sample_rate {
        Some(r) => r,
        None => {
            let _ = ctrl_tx.send(Ctrl::Failed(StreamError::unsupported("unknown sample rate")));
            return;
        }
    };
    let ch = acp.channels.as_ref().map(|c| c.count()).unwrap_or(2).max(1);
    tracing::info!(rate, ch, codec = ?acp.codec, "stream format");

    // AU-009:自建註冊表(HE-AAC→FDK、Opus→libopus;ADR-002)。
    let mut decoder = match codec_registry().make_audio_decoder(&acp, &AudioDecoderOptions::default()) {
        Ok(d) => d,
        Err(e) => {
            // 探測成功但無解碼器(如 AC-3):維持 AU-006「不支援格式」提示。
            let _ = ctrl_tx.send(Ctrl::Failed(StreamError::unsupported(format!("no decoder: {e}"))));
            return;
        }
    };

    // HE-AAC(SBR)解碼輸出率 = 2× 探測核心率 — 裝置配置須按實際輸出率挑選,
    // 故 Ready 延遲到第一個可解碼封包(探測後才送;Connecting 期 stall
    // watchdog 仍涵蓋「連上但無聲」)。conv 先以探測率建佔位,Ready 時重建。
    let mut conv = Converter::new(rate, ch, rate, ch);
    let mut ready = false;
    let mut silent: u32 = 0;
    let mut decoded: Vec<f32> = Vec::with_capacity(8192);
    let mut converted: Vec<f32> = Vec::with_capacity(8192);
    // v0.1.1:偵測循環宣傳片段(失效來源的 teaser loop)。每個 packet
    // 位元組算一次雜湊,成本可忽略(~300B × ~40 fps)。
    let mut loopcheck = LoopDetector::new();

    let end = loop {
        match fmt.next_packet() {
            Ok(Some(packet)) => {
                if loopcheck.feed(&packet.data) {
                    // 非阻塞:引擎暫時忙無妨,送不出就放棄這次提示。
                    let _ = ctrl_tx.try_send(Ctrl::SuspectLoop);
                }
                match decoder.decode(&packet) {
                    Ok(buf) => {
                        let n = buf.samples_interleaved();
                        if n == 0 {
                            // 設定封包等零輸出:延後 Ready 期間無限等待會掛死
                            // 串流,超過上限以「不支援格式」收束(F3)。
                            silent += 1;
                            if !ready && silent > 32 {
                                let _ = ctrl_tx.send(Ctrl::Failed(StreamError::unsupported("串流無法解碼")));
                                return;
                            }
                            continue;
                        }
                        if !ready {
                            let spec = buf.spec();
                            let (orate, och) = (spec.rate(), spec.channels().count());
                            let name = codec_display(acp.codec, rate, orate);
                            let _ = ctrl_tx.send(Ctrl::Ready { rate: orate, ch: och, codec: name });
                            // --- wait for the engine to pick a device config ---
                            let dev = match devcfg_rx.recv() {
                                Ok(d) => d,
                                Err(_) => return, // engine gone / session torn down
                            };
                            conv = Converter::new(orate, och, dev.rate, dev.ch as usize);
                            ready = true;
                            tracing::debug!(rate = orate, ch = och, probe = rate, "decoder output (SBR-adjusted)");
                        }
                        decoded.clear();
                        decoded.resize(n, 0.0);
                        buf.copy_to_slice_interleaved(decoded.as_mut_slice());

                        conv.push(&decoded);
                        let g = read_gain(&gain);
                        loop {
                            converted.clear();
                            let produced = conv.drain(&mut converted, 4096);
                            if produced == 0 {
                                break;
                            }
                            if g != 1.0 {
                                for s in converted.iter_mut() {
                                    *s *= g;
                                }
                            }
                            // AU-008.F3:高水位節流 — 供給快於消費時暫緩
                            // (HLS 區段以網路速度送達,遠快於實時;不節流
                            // 則環形緩衝頂滿丟最舊取樣 → audible 跳幀)。
                            // 等待上限 5s:消費者若已消失(引擎拆毀)不死結。
                            let high = buffer.capacity() / 4 * 3;
                            let mut waited = std::time::Duration::ZERO;
                            while buffer.filled() >= high && waited < std::time::Duration::from_secs(5) {
                                std::thread::sleep(std::time::Duration::from_millis(5));
                                waited += std::time::Duration::from_millis(5);
                            }
                            buffer.push(&converted);
                        }
                    }
                    Err(e) => break SessionEnd::Decode(format!("{e}")),
                }
            }
            Ok(None) => break SessionEnd::StreamEnded,
            Err(SymError::ResetRequired) => break SessionEnd::Decode("ResetRequired (unexpected on a live stream)".into()),
            Err(e) => break SessionEnd::Decode(format!("{e}")),
        }
    };

    // Net-side reasons are authoritative: user/engine stop, network failure,
    // or a clean server close all explain a decode-side EOF better than the
    // generic "unexpected end of file" they can produce during teardown.
    let end = match end_slot.lock().ok().and_then(|e| e.clone()) {
        Some(net @ (SessionEnd::Stopped | SessionEnd::Network(_) | SessionEnd::StreamEnded)) => net,
        _ => end,
    };

    tracing::debug!(end = ?end, "decode thread finished");
    let _ = ctrl_tx.send(Ctrl::Ended(end));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converter_passthrough_same_rate() {
        let mut c = Converter::new(48_000, 2, 48_000, 2);
        c.push(&[0.1, 0.2, 0.3, 0.4]);
        let mut out = Vec::new();
        let n = c.drain(&mut out, 100);
        assert_eq!(n, 2);
        assert_eq!(out, vec![0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn converter_mono_to_stereo() {
        let mut c = Converter::new(44_100, 1, 44_100, 2);
        c.push(&[0.5, 0.25]);
        let mut out = Vec::new();
        c.drain(&mut out, 100);
        assert_eq!(out, vec![0.5, 0.5, 0.25, 0.25]);
    }

    #[test]
    fn converter_stereo_to_mono() {
        let mut c = Converter::new(44_100, 2, 44_100, 1);
        c.push(&[0.8, 0.2]);
        let mut out = Vec::new();
        c.drain(&mut out, 100);
        assert_eq!(out, vec![0.5]);
    }

    #[test]
    fn converter_resample_48k_to_24k() {
        let mut c = Converter::new(48_000, 1, 24_000, 1);
        c.push(&[0.0, 1.0, 2.0, 3.0]);
        let mut out = Vec::new();
        let n = c.drain(&mut out, 100);
        assert_eq!(n, 2); // output frames at input positions 0 and 2
        assert_eq!(out, vec![0.0, 2.0]);
    }

    #[test]
    fn converter_resample_with_interpolation() {
        // 24k → 48k (upsample): output positions 0.0, 0.5, 1.0 of the input.
        let mut c = Converter::new(24_000, 1, 48_000, 1);
        c.push(&[0.0, 1.0]);
        let mut out = Vec::new();
        let n = c.drain(&mut out, 100);
        assert_eq!(n, 3);
        assert!((out[0] - 0.0).abs() < 1e-6);
        assert!((out[1] - 0.5).abs() < 1e-6); // midpoint of 0.0 and 1.0
        assert!((out[2] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn converter_waits_for_two_frames_when_resampling() {
        let mut c = Converter::new(48_000, 1, 24_000, 1);
        c.push(&[1.0]); // only one frame: cannot interpolate yet
        let mut out = Vec::new();
        assert_eq!(c.drain(&mut out, 100), 0);
        c.push(&[2.0]);
        assert!(c.drain(&mut out, 100) > 0);
    }

    #[test]
    fn gain_applied_in_run_loop() {
        // Unit-level check of the gain math used by the decode loop.
        let gain = crate::audio::gain_from(50, false);
        assert!((read_gain(&gain) - 0.5).abs() < 1e-6);
        let muted = crate::audio::gain_from(50, true);
        assert_eq!(read_gain(&muted), 0.0);
    }

    // --- run() e2e(fixture 位元組餵入,無網路;AU-009)---

    fn fixture_path(name: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    /// 跑完整解碼緒路徑:fixture → chunks → Ready → DeviceCfg(48k/2)→ Ended。
    /// 回傳 (Ready rate, Ready ch, buffer 取樣數)。
    fn run_fixture(name: &str) -> (u32, usize, usize) {
        let bytes = std::fs::read(fixture_path(name)).expect("fixture 檔存在");
        let (chunk_tx, chunk_rx) = crossbeam_channel::unbounded();
        let (ctrl_tx, ctrl_rx) = crossbeam_channel::unbounded();
        let (devcfg_tx, devcfg_rx) = crossbeam_channel::unbounded();
        let buffer = Arc::new(AudioBuffer::new(48_000 * 2 * 10));
        for c in bytes.chunks(4096) {
            chunk_tx.send(Chunk::Audio(c.to_vec())).unwrap();
        }
        drop(chunk_tx); // 通道斷開 = EOF
        let gain = crate::audio::gain_from(100, false);
        let buf_for_thread = Arc::clone(&buffer);
        std::thread::spawn(move || run(chunk_rx, ctrl_tx, devcfg_rx, gain, buf_for_thread));

        let ready = match ctrl_rx.recv_timeout(std::time::Duration::from_secs(10)) {
            Ok(Ctrl::Ready { rate, ch, .. }) => (rate, ch),
            other => panic!("expected Ready, got {other:?}"),
        };
        let _ = devcfg_tx.send(DeviceCfg { rate: 48_000, ch: 2 });
        match ctrl_rx.recv_timeout(std::time::Duration::from_secs(10)) {
            Ok(Ctrl::Ended(SessionEnd::StreamEnded)) => {}
            other => panic!("expected Ended(StreamEnded), got {other:?}"),
        }
        (ready.0, ready.1, buffer.filled())
    }

    // spec: AU-009.N3(MP3 回歸:既有路徑經自建 registry 不變)
    #[test]
    fn run_mp3_fixture_e2e() {
        let (rate, _ch, samples) = run_fixture("tone_mp3.mp3");
        assert!(rate > 0);
        assert!(samples > 0, "MP3 應產出取樣");
    }

    // spec: AU-009.N3(AAC-LC ADTS 回歸)
    #[test]
    fn run_aac_lc_fixture_e2e() {
        let (rate, _ch, samples) = run_fixture("tone_aac_lc.aac");
        assert!(rate > 0);
        assert!(samples > 0, "AAC-LC 應產出取樣");
    }

    // spec: AU-009.F1(Opus 經 run() 全路徑:探測→adapter→取樣)
    #[test]
    fn run_opus_fixture_e2e() {
        let (rate, ch, samples) = run_fixture("tone_opus.ogg");
        assert_eq!(rate, 48_000, "Opus 串流固定 48kHz");
        assert_eq!(ch, 1, "fixture 為 mono");
        assert!(samples > 0, "Opus 應產出取樣");
    }

    // spec: AU-009.F4(codec 顯示名:SBR 輸出率 2× 探測率 → AAC+)
    #[test]
    fn codec_display_names() {
        use symphonia::core::codecs::audio::well_known::{
            CODEC_ID_AAC, CODEC_ID_FLAC, CODEC_ID_MP3, CODEC_ID_OPUS, CODEC_ID_VORBIS,
        };
        use symphonia::core::codecs::audio::CODEC_ID_NULL_AUDIO;
        assert_eq!(codec_display(CODEC_ID_OPUS, 48_000, 48_000), "Opus");
        assert_eq!(codec_display(CODEC_ID_AAC, 22_050, 44_100), "AAC+");
        assert_eq!(codec_display(CODEC_ID_AAC, 44_100, 44_100), "AAC");
        assert_eq!(codec_display(CODEC_ID_AAC, 24_000, 48_000), "AAC+"); // HE-AACv2
        assert_eq!(codec_display(CODEC_ID_MP3, 44_100, 44_100), "MP3");
        assert_eq!(codec_display(CODEC_ID_VORBIS, 44_100, 44_100), "Vorbis");
        assert_eq!(codec_display(CODEC_ID_FLAC, 44_100, 44_100), "FLAC");
        // 非 AAC 的 2× 不誤標;未知 id → 空字串(UI 不顯示)
        assert_eq!(codec_display(CODEC_ID_MP3, 22_050, 44_100), "MP3");
        assert_eq!(codec_display(CODEC_ID_NULL_AUDIO, 44_100, 44_100), "");
    }
}