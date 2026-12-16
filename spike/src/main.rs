mod buffer;
mod decode;
mod icy;
mod net;
mod output;
mod probe;
mod wav;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::bounded;

use buffer::AudioBuffer;

pub const UA: &str = "MyRadio-spike/0.1 (cross-platform desktop radio player; M0 validation)";

/// How a playback session ended.
#[derive(Debug, Clone)]
pub enum EndReason {
    /// Stopped by user request.
    UserStop,
    DurationReached,
    /// The server closed the stream.
    StreamEnded,
    Network(String),
    DecodeInit(String),
    Decode(String),
}

impl std::fmt::Display for EndReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EndReason::UserStop => write!(f, "user stop"),
            EndReason::DurationReached => write!(f, "duration reached"),
            EndReason::StreamEnded => write!(f, "stream ended by server"),
            EndReason::Network(e) => write!(f, "network error: {e}"),
            EndReason::DecodeInit(e) => write!(f, "decoder init failed: {e}"),
            EndReason::Decode(e) => write!(f, "decode error: {e}"),
        }
    }
}

/// Network thread → decode thread.
pub enum Chunk {
    Audio(Vec<u8>),
    End(EndReason),
}

/// Decode thread → main thread.
pub enum Ctrl {
    /// Format probed successfully; the stream is `rate` Hz / `ch` channels.
    Ready { rate: u32, ch: usize },
    Failed(String),
    Ended(EndReason),
}

/// Main thread → decode thread: the output device configuration to convert to.
#[derive(Debug, Clone, Copy)]
pub struct DeviceCfg {
    pub rate: u32,
    pub ch: u16,
}

#[derive(Default)]
pub struct Stats {
    pub bytes_in: AtomicU64,
    pub packets: AtomicU64,
    pub frames_decoded: AtomicU64,
    pub underruns: AtomicU64,
    pub rms: AtomicU32,  // f32 bits, most recent
    pub peak: AtomicU32, // f32 bits, most recent
    pub dev_rate: AtomicU32,
    pub dev_ch: AtomicU32,
}

pub struct Args {
    pub url: String,
    pub probe: bool,
    pub seconds: Option<u64>,
    pub http1_only: bool,
    pub no_audio: bool,
    pub dump_wav: Option<PathBuf>,
    pub retries: u32,
    pub volume: f32, // linear gain 0.0–1.0
}

impl Args {
    fn usage() -> String {
        "MyRadio M0 spike — internet-radio audio pipeline validation\n\n\
         USAGE:\n    spike [OPTIONS] <STREAM-URL>\n\n\
         OPTIONS:\n\
         \x20   --probe           probe mode: report headers / ICY metadata / container \
         & codec facts, no audio output\n\
         \x20   --seconds N       stop playback after N seconds\n\
         \x20   --http1-only      force HTTP/1.1 (some servers return an empty reply over h2)\n\
         \x20   --no-audio        decode only, no sound-device output (throughput/CPU tests)\n\
         \x20   --dump-wav PATH   write the decoded (device-format) audio to a 16-bit WAV\n\
         \x20   --retries N       max reconnect attempts (default 10)\n\
         \x20   --volume N        volume 0-100 (default 100)\n\
         \x20   -h, --help        print this help\n"
            .to_string()
    }

    fn parse() -> Result<Args, String> {
        let mut args = Args {
            url: String::new(),
            probe: false,
            seconds: None,
            http1_only: false,
            no_audio: false,
            dump_wav: None,
            retries: 10,
            volume: 1.0,
        };
        let mut it = std::env::args().skip(1);
        while let Some(a) = it.next() {
            match a.as_str() {
                "--probe" => args.probe = true,
                "--http1-only" => args.http1_only = true,
                "--no-audio" => args.no_audio = true,
                "-h" | "--help" => {
                    println!("{}", Args::usage());
                    std::process::exit(0);
                }
                "--seconds" => {
                    let v = it.next().ok_or("--seconds requires a value")?;
                    args.seconds = Some(v.parse().map_err(|_| format!("invalid --seconds: {v}"))?);
                }
                "--dump-wav" => {
                    let v = it.next().ok_or("--dump-wav requires a path")?;
                    args.dump_wav = Some(PathBuf::from(v));
                }
                "--retries" => {
                    let v = it.next().ok_or("--retries requires a value")?;
                    args.retries = v.parse().map_err(|_| format!("invalid --retries: {v}"))?;
                }
                "--volume" => {
                    let v = it.next().ok_or("--volume requires a value")?;
                    let n: f32 = v.parse().map_err(|_| format!("invalid --volume: {v}"))?;
                    args.volume = n.clamp(0.0, 100.0) / 100.0;
                }
                s if s.starts_with('-') => return Err(format!("unknown option: {s}")),
                s => {
                    if args.url.is_empty() {
                        args.url = s.to_string();
                    } else {
                        return Err(format!("unexpected argument: {s}"));
                    }
                }
            }
        }
        if args.url.is_empty() {
            return Err("missing <STREAM-URL>".into());
        }
        Ok(args)
    }
}

fn main() {
    let args = match Args::parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}\n");
            eprintln!("{}", Args::usage());
            std::process::exit(2);
        }
    };

    if args.probe {
        probe::run(&args);
        return;
    }

    let stats = Arc::new(Stats::default());
    let last_meta: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let start = Instant::now();

    let mut attempt = 0u32;
    loop {
        attempt += 1;
        eprintln!("[main] === attempt #{attempt}: {} ===", args.url);
        // Fresh token per attempt: run_once sets it to tear down its workers,
        // which must not leak into the next attempt's backoff/session.
        let token = Arc::new(AtomicBool::new(false));
        let (reason, retry) = run_once(&args, &token, &stats, &last_meta);
        if !retry {
            eprintln!("[main] session ended: {reason}");
            break;
        }
        if attempt >= args.retries {
            eprintln!("[main] giving up after {attempt} attempt(s): {reason}");
            break;
        }
        let delay = backoff_secs(attempt);
        eprintln!(
            "[main] {reason} → reconnecting in {delay}s (attempt {}/{})",
            attempt + 1,
            args.retries
        );
        thread::sleep(Duration::from_secs(delay));
    }

    let el = start.elapsed().as_secs_f64().max(0.001);
    let bytes = stats.bytes_in.load(Relaxed);
    eprintln!("[main] === summary: {el:.1}s elapsed, {attempt} attempt(s) ===");
    eprintln!(
        "[main] rx={:.2} MB (avg {:.0} kb/s), packets={}, frames_out={}, underruns={}",
        bytes as f64 / 1e6,
        bytes as f64 * 8.0 / 1000.0 / el,
        stats.packets.load(Relaxed),
        stats.frames_decoded.load(Relaxed),
        stats.underruns.load(Relaxed),
    );
    let meta = last_meta.lock().ok().and_then(|m| m.clone());
    eprintln!("[main] last metadata: {}", meta.unwrap_or_else(|| "(none)".into()));
}

/// Exponential backoff: 1, 2, 4, 8, 16, 30, 30, … seconds.
fn backoff_secs(attempt: u32) -> u64 {
    match attempt {
        1 => 1,
        2 => 2,
        3 => 4,
        4 => 8,
        5 => 16,
        _ => 30,
    }
}

fn retryable(r: &EndReason) -> bool {
    !matches!(r, EndReason::UserStop | EndReason::DurationReached)
}

/// One playback session: network thread + decode thread + optional cpal output.
/// Returns (end reason, whether the caller should retry).
fn run_once(
    args: &Args,
    token: &Arc<AtomicBool>,
    stats: &Arc<Stats>,
    last_meta: &Arc<Mutex<Option<String>>>,
) -> (EndReason, bool) {
    let (chunk_tx, chunk_rx) = bounded::<Chunk>(8);
    let (ctrl_tx, ctrl_rx) = bounded::<Ctrl>(4);
    let (devcfg_tx, devcfg_rx) = bounded::<DeviceCfg>(1);
    // ~30 s at 48 kHz stereo; capacity is in samples, independent of the device rate.
    let buffer = Arc::new(AudioBuffer::new(30 * 48_000 * 2));

    // --- network thread ---
    {
        let token = token.clone();
        let stats = stats.clone();
        let last_meta = last_meta.clone();
        let url = args.url.clone();
        let http1_only = args.http1_only;
        thread::spawn(move || net::run(&url, http1_only, &token, chunk_tx, &stats, &last_meta));
    }

    // --- decode thread ---
    {
        let stats = stats.clone();
        let buffer = buffer.clone();
        let dump_wav = args.dump_wav.clone();
        let volume = args.volume;
        thread::spawn(move || decode::run(chunk_rx, ctrl_tx, devcfg_rx, buffer, &stats, dump_wav, volume));
    }

    // --- wait for the decoder to come up ---
    let ctrl = match ctrl_rx.recv_timeout(Duration::from_secs(30)) {
        Ok(c) => c,
        Err(_) => return (EndReason::DecodeInit("timeout waiting for decoder".into()), true),
    };

    let stream: Option<cpal::Stream> = match ctrl {
        Ctrl::Ready { rate, ch } => {
            stats.dev_rate.store(rate, Relaxed);
            stats.dev_ch.store(ch as u32, Relaxed);
            if args.no_audio {
                eprintln!("[main] --no-audio: decode-only mode (buffer will overflow by design)");
                if devcfg_tx.send(DeviceCfg { rate, ch: ch as u16 }).is_err() {
                    return (EndReason::DecodeInit("decode thread gone".into()), false);
                }
                None
            } else {
                match output::select_config(rate, ch) {
                    Err(e) => return (EndReason::DecodeInit(format!("audio device: {e}")), false),
                    Ok((drate, dch, _cfg)) => {
                        stats.dev_rate.store(drate, Relaxed);
                        stats.dev_ch.store(dch as u32, Relaxed);
                        if devcfg_tx.send(DeviceCfg { rate: drate, ch: dch }).is_err() {
                            return (EndReason::DecodeInit("decode thread gone".into()), false);
                        }
                        match output::start_stream(drate, dch, buffer.clone(), stats.clone()) {
                            Ok(s) => Some(s),
                            Err(e) => return (EndReason::DecodeInit(format!("audio output: {e}")), false),
                        }
                    }
                }
            }
        }
        Ctrl::Failed(e) => return (EndReason::DecodeInit(e), true),
        Ctrl::Ended(r) => {
            let retry = retryable(&r);
            return (r, retry);
        }
    };

    // --- stats printer thread ---
    let stats_thread = {
        let stop = token.clone();
        let sstats = stats.clone();
        let sbuffer = buffer.clone();
        let smeta = last_meta.clone();
        let t0 = Instant::now();
        thread::spawn(move || {
            let mut last_bytes = sstats.bytes_in.load(Relaxed);
            let mut last_t = Instant::now();
            while !stop.load(Relaxed) {
                thread::sleep(Duration::from_secs(2));
                if stop.load(Relaxed) {
                    break;
                }
                let dt = last_t.elapsed().as_secs_f64().max(0.001);
                let bytes = sstats.bytes_in.load(Relaxed);
                let kbps = (bytes - last_bytes) as f64 * 8.0 / 1000.0 / dt;
                last_bytes = bytes;
                last_t = Instant::now();

                let el = t0.elapsed().as_secs_f64();
                let drate = sstats.dev_rate.load(Relaxed).max(1) as f64;
                let dch = sstats.dev_ch.load(Relaxed).max(1) as f64;
                let buf_secs = sbuffer.filled() as f64 / (drate * dch);
                let rms = f32::from_bits(sstats.rms.load(Relaxed));
                let peak = f32::from_bits(sstats.peak.load(Relaxed));
                let db = if rms > 1e-6 { 20.0 * (rms as f64).log10() } else { -100.0 };
                let meta = smeta.lock().ok().and_then(|m| m.clone()).unwrap_or_default();
                let meta_part = if meta.is_empty() { String::new() } else { format!(" meta=\"{meta}\"") };
                eprintln!(
                    "[stats t={el:5.1}s] rx={:.2}MB ({kbps:.0} kb/s) pk={} fr={} buf={buf_secs:.1}s \
                     rms={rms:.4} ({db:.1} dB) peak={peak:.2} underrun={} drop={}{}",
                    bytes as f64 / 1e6,
                    sstats.packets.load(Relaxed),
                    sstats.frames_decoded.load(Relaxed),
                    sstats.underruns.load(Relaxed),
                    sbuffer.dropped(),
                    meta_part,
                );
            }
        })
    };

    // --- wait for the session to end ---
    let reason = if let Some(secs) = args.seconds {
        let t0 = Instant::now();
        while t0.elapsed().as_secs() < secs && !token.load(Relaxed) {
            thread::sleep(Duration::from_millis(100));
        }
        token.store(true, Relaxed);
        EndReason::DurationReached
    } else {
        match ctrl_rx.recv() {
            Ok(Ctrl::Ended(r)) => r,
            Ok(Ctrl::Failed(e)) => {
                token.store(true, Relaxed);
                drop(stream);
                let _ = stats_thread.join();
                return (EndReason::DecodeInit(e), true);
            }
            Ok(Ctrl::Ready { .. }) => unreachable!("Ready already consumed"),
            Err(_) => EndReason::UserStop,
        }
    };

    token.store(true, Relaxed);
    drop(stream);
    let _ = stats_thread.join();
    let retry = retryable(&reason);
    (reason, retry)
}
