//! Audio output via cpal: device-config selection and stream management.

use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SupportedStreamConfig};

use crate::buffer::AudioBuffer;
use crate::Stats;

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
        eprintln!("[cpal] note: stream is {stream_ch}ch, outputting stereo (remap in decode thread)");
        return Ok((cfg.sample_rate(), cfg.channels(), cfg));
    }

    let def = device.default_output_config().map_err(|e| format!("default_output_config: {e}"))?;
    if def.sample_format() == SampleFormat::F32 {
        eprintln!(
            "[cpal] note: using device default {}Hz/{}ch (resample + remap in decode thread)",
            def.sample_rate(),
            def.channels()
        );
        return Ok((def.sample_rate(), def.channels(), def));
    }

    Err(format!(
        "device has no F32 output config (stream wants {stream_rate}Hz/{stream_ch}ch, \
         device default is {:?})",
        def.sample_format()
    ))
}

/// Start playing from the shared [`AudioBuffer`]. The stream is paused on
/// creation; this calls `play()` and returns the handle (drop it to stop).
pub fn start_stream(
    rate: u32,
    ch: u16,
    buffer: Arc<AudioBuffer>,
    stats: Arc<Stats>,
) -> Result<cpal::Stream, String> {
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
                let got = buffer.pull(data);
                if got < data.len() {
                    stats.underruns.fetch_add(1, Relaxed);
                }
            },
            |err| eprintln!("[cpal] stream error: {err}"),
            None,
        )
        .map_err(|e| format!("build_output_stream: {e}"))?;

    stream.play().map_err(|e| format!("stream.play: {e}"))?;
    eprintln!("[cpal] output started: {rate} Hz, {ch} ch, f32");
    Ok(stream)
}
