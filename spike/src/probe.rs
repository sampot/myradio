//! Probe mode: report stream headers, ICY metadata, and container/codec facts
//! without touching the audio device.
//!
//! Useful for triaging stations: does it have ICY metadata? What container and
//! codec does symphonia detect? What sample format comes out of the decoder?

use std::io::Read;
use std::time::{Duration, Instant};

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::formats::probe::Hint;

use crate::icy::{self, IcySplitter};
use crate::net;
use crate::Args;

const MAX_BYTES: usize = 512 * 1024;
const MAX_SECS: u64 = 8;

pub fn run(args: &Args) {
    eprintln!("[probe] {}", args.url);

    let client = match net::build_client(args.http1_only) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[probe] client build failed: {e}");
            return;
        }
    };

    let mut resp = match client.get(&args.url).header("Icy-MetaData", "1").send() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[probe] request failed: {e}");
            return;
        }
    };
    eprintln!("[probe] HTTP {} from {}", resp.status(), resp.url());

    let headers = resp.headers();
    for name in [
        "content-type",
        "icy-name",
        "icy-br",
        "icy-metaint",
        "icy-genre",
        "ice-audio-info",
        "server",
    ] {
        if let Some(v) = headers.get(name).and_then(|v| v.to_str().ok()) {
            let v: String = v.chars().take(90).collect();
            eprintln!("[probe] {name}: {v}");
        }
    }

    let metaint = headers
        .get("icy-metaint")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|&n| n > 0);

    // Collect a bounded amount of data.
    let deadline = Instant::now() + Duration::from_secs(MAX_SECS);
    let mut data: Vec<u8> = Vec::with_capacity(64 * 1024);
    let mut buf = [0u8; 16 * 1024];
    let mut read_err = None;
    while data.len() < MAX_BYTES && Instant::now() < deadline {
        match resp.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => data.extend_from_slice(&buf[..n]),
            Err(e) => {
                read_err = Some(e.to_string());
                break;
            }
        }
    }
    if let Some(e) = read_err {
        eprintln!("[probe] read error (after {} bytes): {e}", data.len());
    }
    eprintln!("[probe] collected {} bytes", data.len());
    if data.is_empty() {
        return;
    }
    eprintln!("[probe] first bytes: {:02x?}", &data[..data.len().min(16)]);

    // ICY split: audio bytes vs metadata blocks.
    let mut splitter = IcySplitter::new(metaint);
    let mut audio: Vec<u8> = Vec::with_capacity(data.len());
    let mut meta_blocks = 0u64;
    let mut titles: Vec<String> = Vec::new();
    splitter.feed(
        &data,
        &mut |a| audio.extend_from_slice(a),
        &mut |m| {
            meta_blocks += 1;
            if let Some(t) = icy::parse_stream_title(m) {
                if titles.len() < 3 {
                    titles.push(t);
                }
            }
        },
    );
    eprintln!(
        "[probe] metaint={metaint:?}, metadata blocks={meta_blocks}, titles found: {:?}",
        titles
    );
    if titles.is_empty() {
        eprintln!("[probe] → no StreamTitle observed in the collected window");
    }

    // Symphonia probe on the audio-only bytes (seekable Cursor).
    let mss = MediaSourceStream::new(
        Box::new(std::io::Cursor::new(audio)),
        MediaSourceStreamOptions::default(),
    );
    let mut fmt = match symphonia::default::get_probe().probe(
        &Hint::new(),
        mss,
        FormatOptions::default(),
        MetadataOptions::default(),
    ) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("[probe] SYMPHONIA PROBE FAILED: {e}");
            return;
        }
    };
    eprintln!(
        "[probe] container: {} ({})",
        fmt.format_info().short_name,
        fmt.format_info().long_name
    );

    let Some(track) = fmt.default_track(TrackType::Audio) else {
        eprintln!("[probe] no audio track");
        return;
    };
    let Some(CodecParameters::Audio(acp)) = &track.codec_params else {
        eprintln!("[probe] track has no audio codec params");
        return;
    };
    eprintln!(
        "[probe] codec={:?} rate={:?} channels={:?} sample_format={:?}",
        acp.codec,
        acp.sample_rate,
        acp.channels.as_ref().map(|c| c.count()),
        acp.sample_format
    );

    // Decode the first packet to learn the decoder's output sample format.
    let mut decoder = match symphonia::default::get_codecs().make_audio_decoder(acp, &AudioDecoderOptions::default()) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("[probe] no decoder available: {e}");
            return;
        }
    };
    loop {
        match fmt.next_packet() {
            Ok(Some(p)) => match decoder.decode(&p) {
                Ok(b) => {
                    eprintln!(
                        "[probe] first packet decoded: {} frames, spec={:?}, planes={}",
                        b.frames(),
                        b.spec(),
                        b.num_planes()
                    );
                    break;
                }
                Err(e) => {
                    eprintln!("[probe] decode error: {e}");
                    break;
                }
            },
            Ok(None) => {
                eprintln!("[probe] stream ended without packets");
                break;
            }
            Err(e) => {
                eprintln!("[probe] next_packet error: {e}");
                break;
            }
        }
    }
}
