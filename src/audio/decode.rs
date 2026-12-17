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
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource};
use symphonia::core::meta::MetadataOptions;

use crate::audio::buffer::AudioBuffer;
use crate::audio::loopcheck::LoopDetector;
use crate::audio::stream::{Chunk, SessionEnd};
use crate::audio::stream_err::StreamError;
use crate::audio::{read_gain, GainRef};

/// Decode thread → engine.
#[derive(Debug)]
pub enum Ctrl {
    /// Format probed; the stream is `rate` Hz / `ch` channels.
    Ready { rate: u32, ch: usize },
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

    let _ = ctrl_tx.send(Ctrl::Ready { rate, ch });

    // --- wait for the engine to pick a device config ---
    let dev = match devcfg_rx.recv() {
        Ok(d) => d,
        Err(_) => return, // engine gone / session torn down
    };

    let mut decoder = match symphonia::default::get_codecs().make_audio_decoder(&acp, &AudioDecoderOptions::default())
    {
        Ok(d) => d,
        Err(e) => {
            // Most likely a codec symphonia cannot decode (e.g. Opus, HE-AAC).
            let _ = ctrl_tx.send(Ctrl::Failed(StreamError::unsupported(format!("no decoder: {e}"))));
            return;
        }
    };

    let mut conv = Converter::new(rate, ch, dev.rate, dev.ch as usize);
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
                            continue;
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
}