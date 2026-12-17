//! Audio output via cpal: device-config selection and stream management.
//! Ported from the validated M0 spike (`spike/src/output.rs`).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SupportedStreamConfig};

use crate::audio::buffer::AudioBuffer;
use crate::audio::{read_gain, GainRef};

/// Pick an F32 output configuration for a stream of `stream_rate` Hz /
/// `stream_ch` channels.
///
/// Preference order:
/// 1. exact rate + channel match,
/// 2. same rate, stereo (the decode thread will remap),
/// 3. the device default config (if F32; the decode thread will resample/remap).
///
/// Returns (device_rate, device_channels, chosen config).
pub fn select_config(stream_rate: u32, stream_ch: usize) -> Result<(u32, u16, SupportedStreamConfig), String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or_else(|| "no default output device".to_string())?;

    let mut exact = None;
    let mut stereo = None;
    for range in device
        .supported_output_configs()
        .map_err(|e| format!("supported_output_configs: {e}"))?
    {
        if range.sample_format() != SampleFormat::F32 || !range.contains_rate(stream_rate) {
            continue;
        }
        let cfg = match range.try_with_sample_rate(stream_rate) {
            Some(c) => c,
            None => continue,
        };
        let ch = cfg.channels();
        if ch as usize == stream_ch {
            exact = Some(cfg);
            break;
        }
        if ch == 2 && stereo.is_none() {
            stereo = Some(cfg);
        }
    }

    if let Some(cfg) = exact {
        return Ok((cfg.sample_rate(), cfg.channels(), cfg));
    }
    if let Some(cfg) = stereo {
        tracing::debug!(stream_ch, "outputting stereo (remap in decode thread)");
        return Ok((cfg.sample_rate(), cfg.channels(), cfg));
    }

    let def = device.default_output_config().map_err(|e| format!("default_output_config: {e}"))?;
    if def.sample_format() == SampleFormat::F32 {
        tracing::debug!(rate = def.sample_rate(), ch = def.channels(), "using device default (resample in decode thread)");
        return Ok((def.sample_rate(), def.channels(), def));
    }

    Err(format!(
        "device has no F32 output config (stream wants {stream_rate}Hz/{stream_ch}ch, \
         device default is {:?})",
        def.sample_format()
    ))
}

/// Pull one output callback's worth of samples and apply the live gain
/// (AU-002.F1/N1).
///
/// The buffer holds *raw* samples; the gain is read here — once per output
/// callback — so a volume/mute change is audible within a single output
/// block regardless of how much audio is already buffered.
pub fn pull_with_gain(out: &mut [f32], buffer: &AudioBuffer, gain: &GainRef, underruns: &AtomicU64) {
    let got = buffer.pull(out);
    if got < out.len() {
        underruns.fetch_add(1, Ordering::Relaxed);
    }
    let g = read_gain(gain);
    if g != 1.0 {
        for s in out.iter_mut() {
            *s *= g;
        }
    }
}

/// Start playing from the shared [`AudioBuffer`]. The stream is paused on
/// creation; this calls `play()` and returns the handle (drop it to stop).
pub fn start_stream(rate: u32, ch: u16, buffer: Arc<AudioBuffer>, gain: GainRef, underruns: Arc<AtomicU64>) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or_else(|| "no default output device".to_string())?;

    let config = cpal::StreamConfig {
        channels: ch,
        sample_rate: rate,
        buffer_size: cpal::BufferSize::Default,
    };

    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                pull_with_gain(data, &buffer, &gain, &underruns);
            },
            |err| tracing::error!(error = %err, "cpal stream error"),
            None,
        )
        .map_err(|e| format!("build_output_stream: {e}"))?;

    stream.play().map_err(|e| format!("stream.play: {e}"))?;
    tracing::info!(rate, ch, "audio output started");
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{gain_from, GainRef};
    use std::sync::atomic::Ordering;

    // spec: AU-002.F1, AU-002.N1(輸出端增益:靜音/音量變更在下一個輸出
    // 區塊即反映,與緩衝水位無關 — 2026-12 使用者回報 bug 的回歸測試)
    #[test]
    fn au_002_n1_output_gain_applied_per_callback() {
        let buffer = AudioBuffer::new(64);
        let gain: GainRef = gain_from(100, false);
        let underruns = AtomicU64::new(0);
        buffer.push(&[1.0, -1.0, 0.5, -0.5]);

        // unity 增益:取樣直通。
        let mut out = [0.0f32; 4];
        pull_with_gain(&mut out, &buffer, &gain, &underruns);
        assert_eq!(out, [1.0, -1.0, 0.5, -0.5]);

        // 靜音:緩衝中(以舊增益編碼的)取樣立即歸零 —— 不等待緩衝排空。
        // 舊實作在解碼端套用增益,已緩衝音訊以原音量播完(ICY ~2–3 s、
        // HLS 可達 ~20 s),調整感受上失效。
        gain.store(0.0f32.to_bits(), Ordering::Relaxed); // 與 engine apply_gain 等價
        buffer.push(&[1.0, 1.0, 1.0, 1.0]);
        pull_with_gain(&mut out, &buffer, &gain, &underruns);
        assert_eq!(out, [0.0, 0.0, 0.0, 0.0]);

        // 音量 25%:下一個輸出區塊即縮放。
        gain.store(0.25f32.to_bits(), Ordering::Relaxed);
        buffer.push(&[1.0, 1.0, 1.0, 1.0]);
        pull_with_gain(&mut out, &buffer, &gain, &underruns);
        assert_eq!(out, [0.25, 0.25, 0.25, 0.25]);

        // underrun 零填充部分不受增益影響(0 × g = 0)。
        gain.store(1.0f32.to_bits(), Ordering::Relaxed);
        let mut out2 = [7.0f32; 8]; // buffer 已空
        pull_with_gain(&mut out2, &buffer, &gain, &underruns);
        assert_eq!(out2, [0.0; 8]);
        assert_eq!(underruns.load(Ordering::Relaxed), 1);
    }
}
