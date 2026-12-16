//! Decode thread: probe the stream with symphonia, decode packets, convert to
//! the device format (rate/channels), and feed the shared [`AudioBuffer`].
//!
//! The network thread's byte chunks arrive over a crossbeam channel and are
//! exposed to symphonia as a blocking, non-seekable [`Read`] source wrapped in
//! symphonia's `ReadOnlySource` (which implements the `MediaSource` trait).

use std::io::{self, Read};
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};

use crossbeam_channel::{Receiver, Sender};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::formats::probe::Hint;

use crate::buffer::AudioBuffer;
use crate::wav::WavWriter;
use crate::{Chunk, Ctrl, DeviceCfg, EndReason, Stats};

/// Bridges a crossbeam channel of network chunks into a blocking `Read`.
struct ChannelSource {
    rx: Mutex<Receiver<Chunk>>,
    cur: Vec<u8>,
    pos: usize,
    end: Arc<Mutex<Option<EndReason>>>,
}

impl ChannelSource {
    fn new(rx: Receiver<Chunk>, end: Arc<Mutex<Option<EndReason>>>) -> Self {
        Self { rx: Mutex::new(rx), cur: Vec::new(), pos: 0, end }
    }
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
/// - Volume: linear gain applied on push.
struct Converter {
    in_rate: u32,
    out_rate: u32,
    in_ch: usize,
    out_ch: usize,
    volume: f32,
    /// Valid input samples live in `fifo[offset..]`.
    fifo: Vec<f32>,
    offset: usize,
    /// Fractional frame position, relative to `offset`.
    read_pos: f64,
    remap_warned: bool,
}

impl Converter {
    fn new(in_rate: u32, in_ch: usize, out_rate: u32, out_ch: usize, volume: f32) -> Self {
        Self {
            in_rate,
            out_rate,
            in_ch,
            out_ch,
            volume,
            fifo: Vec::new(),
            offset: 0,
            read_pos: 0.0,
            remap_warned: false,
        }
    }

    fn push(&mut self, samples: &[f32]) {
        // Compact when at least half of the buffer has been consumed.
        if self.offset > 0 && self.offset * 2 >= self.fifo.len() {
            self.fifo.drain(..self.offset);
            self.offset = 0;
        }
        if self.volume != 1.0 {
            self.fifo.extend(samples.iter().map(|&s| s * self.volume));
        } else {
            self.fifo.extend_from_slice(samples);
        }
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
                    eprintln!("[decode] note: crude channel remap {}ch → {}ch", self.in_ch, self.out_ch);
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
#[allow(clippy::too_many_arguments)]
pub fn run(
    chunk_rx: Receiver<Chunk>,
    ctrl_tx: Sender<Ctrl>,
    devcfg_rx: Receiver<DeviceCfg>,
    buffer: Arc<AudioBuffer>,
    stats: &Stats,
    dump_wav: Option<PathBuf>,
    volume: f32,
) {
    let end_slot: Arc<Mutex<Option<EndReason>>> = Arc::new(Mutex::new(None));
    let source = ChannelSource::new(chunk_rx, end_slot.clone());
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
            let msg = match &net_end {
                Some(r @ (EndReason::Network(_) | EndReason::StreamEnded | EndReason::UserStop)) => r.to_string(),
                _ => format!("format probe failed: {e}"),
            };
            let _ = ctrl_tx.send(Ctrl::Failed(msg));
            return;
        }
    };
    eprintln!(
        "[decode] container: {} ({})",
        fmt.format_info().short_name,
        fmt.format_info().long_name
    );

    // --- audio track & codec parameters ---
    let track = match fmt.default_track(TrackType::Audio) {
        Some(t) => t,
        None => {
            let _ = ctrl_tx.send(Ctrl::Failed("no audio track".into()));
            return;
        }
    };
    let acp = match &track.codec_params {
        Some(CodecParameters::Audio(a)) => a.clone(),
        _ => {
            let _ = ctrl_tx.send(Ctrl::Failed("track has no audio codec params".into()));
            return;
        }
    };
    let rate = match acp.sample_rate {
        Some(r) => r,
        None => {
            let _ = ctrl_tx.send(Ctrl::Failed("unknown sample rate".into()));
            return;
        }
    };
    let ch = acp.channels.as_ref().map(|c| c.count()).unwrap_or(2).max(1);
    eprintln!("[decode] stream: {rate} Hz, {ch} ch, codec {:?}", acp.codec);

    let _ = ctrl_tx.send(Ctrl::Ready { rate, ch });

    // --- wait for the main thread to pick a device config ---
    let dev = match devcfg_rx.recv() {
        Ok(d) => d,
        Err(_) => return, // main thread gone
    };
    eprintln!("[decode] device: {} Hz, {} ch", dev.rate, dev.ch);

    let mut decoder = match symphonia::default::get_codecs().make_audio_decoder(&acp, &AudioDecoderOptions::default())
    {
        Ok(d) => d,
        Err(e) => {
            let _ = ctrl_tx.send(Ctrl::Failed(format!("decoder creation failed: {e}")));
            return;
        }
    };

    let mut conv = Converter::new(rate, ch, dev.rate, dev.ch as usize, volume);
    let mut wav: Option<WavWriter> = match dump_wav {
        Some(p) => match WavWriter::create(&p, dev.rate, dev.ch) {
            Ok(w) => {
                eprintln!("[decode] WAV dump → {}", p.display());
                Some(w)
            }
            Err(e) => {
                eprintln!("[decode] WAV dump disabled: {e}");
                None
            }
        },
        None => None,
    };

    let mut decoded: Vec<f32> = Vec::with_capacity(8192);
    let mut converted: Vec<f32> = Vec::with_capacity(8192);

    let reason = loop {
        match fmt.next_packet() {
            Ok(Some(packet)) => {
                stats.packets.fetch_add(1, Relaxed);
                match decoder.decode(&packet) {
                    Ok(buf) => {
                        let n = buf.samples_interleaved();
                        if n == 0 {
                            continue;
                        }
                        decoded.clear();
                        decoded.resize(n, 0.0);
                        buf.copy_to_slice_interleaved(decoded.as_mut_slice());

                        // Level stats (pre-volume).
                        let mut sum = 0f64;
                        let mut peak = 0f32;
                        for &s in &decoded {
                            sum += f64::from(s) * f64::from(s);
                            let a = s.abs();
                            if a > peak {
                                peak = a;
                            }
                        }
                        let rms = (sum / decoded.len() as f64).sqrt() as f32;
                        stats.rms.store(rms.to_bits(), Relaxed);
                        stats.peak.store(peak.to_bits(), Relaxed);

                        conv.push(&decoded);
                        loop {
                            converted.clear();
                            let produced = conv.drain(&mut converted, 4096);
                            if produced == 0 {
                                break;
                            }
                            stats.frames_decoded.fetch_add(produced as u64, Relaxed);
                            if let Some(w) = wav.as_mut() {
                                if let Err(e) = w.write(&converted) {
                                    eprintln!("[decode] WAV write error: {e}");
                                    wav = None;
                                }
                            }
                            buffer.push(&converted);
                        }
                    }
                    Err(e) => break EndReason::Decode(format!("{e}")),
                }
            }
            Ok(None) => break EndReason::StreamEnded,
            Err(Error::ResetRequired) => break EndReason::Decode("ResetRequired (unexpected on a live stream)".into()),
            Err(e) => break EndReason::Decode(format!("{e}")),
        }
    };

    // Prefer the network thread's end reason when the stream simply ended.
    let reason = match (&reason, end_slot.lock().ok().and_then(|e| e.clone())) {
        (EndReason::StreamEnded, Some(net_end)) if matches!(net_end, EndReason::StreamEnded | EndReason::UserStop) => {
            net_end
        }
        (EndReason::StreamEnded, Some(net_end)) => net_end,
        _ => reason,
    };

    eprintln!("[decode] ended: {reason}");
    let _ = ctrl_tx.send(Ctrl::Ended(reason));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converter_passthrough_same_rate() {
        let mut c = Converter::new(48_000, 2, 48_000, 2, 1.0);
        c.push(&[0.1, 0.2, 0.3, 0.4]);
        let mut out = Vec::new();
        let n = c.drain(&mut out, 100);
        assert_eq!(n, 2);
        assert_eq!(out, vec![0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn converter_mono_to_stereo() {
        let mut c = Converter::new(44_100, 1, 44_100, 2, 1.0);
        c.push(&[0.5, 0.25]);
        let mut out = Vec::new();
        c.drain(&mut out, 100);
        assert_eq!(out, vec![0.5, 0.5, 0.25, 0.25]);
    }

    #[test]
    fn converter_stereo_to_mono() {
        let mut c = Converter::new(44_100, 2, 44_100, 1, 1.0);
        c.push(&[0.8, 0.2]);
        let mut out = Vec::new();
        c.drain(&mut out, 100);
        assert_eq!(out, vec![0.5]);
    }

    #[test]
    fn converter_resample_48k_to_24k() {
        let mut c = Converter::new(48_000, 1, 24_000, 1, 1.0);
        c.push(&[0.0, 1.0, 2.0, 3.0]);
        let mut out = Vec::new();
        let n = c.drain(&mut out, 100);
        assert_eq!(n, 2); // output frames at input positions 0 and 2
        assert_eq!(out, vec![0.0, 2.0]);
    }

    #[test]
    fn converter_resample_with_interpolation() {
        // 24k → 48k (upsample): output positions 0.0, 0.5, 1.0 of the input.
        let mut c = Converter::new(24_000, 1, 48_000, 1, 1.0);
        c.push(&[0.0, 1.0]);
        let mut out = Vec::new();
        let n = c.drain(&mut out, 100);
        assert_eq!(n, 3);
        assert!((out[0] - 0.0).abs() < 1e-6);
        assert!((out[1] - 0.5).abs() < 1e-6); // midpoint of 0.0 and 1.0
        assert!((out[2] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn converter_volume() {
        let mut c = Converter::new(48_000, 1, 48_000, 1, 0.5);
        c.push(&[1.0, -0.5]);
        let mut out = Vec::new();
        c.drain(&mut out, 100);
        assert_eq!(out, vec![0.5, -0.25]);
    }

    #[test]
    fn converter_waits_for_two_frames_when_resampling() {
        let mut c = Converter::new(48_000, 1, 24_000, 1, 1.0);
        c.push(&[1.0]); // only one frame: cannot interpolate yet
        let mut out = Vec::new();
        assert_eq!(c.drain(&mut out, 100), 0);
        c.push(&[2.0]);
        assert!(c.drain(&mut out, 100) > 0);
    }
}
