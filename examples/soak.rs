//! MyRadio soak 工具(T18/SY-006):完整播放管線(source → decode →
//! 即時消費)接真實電台,週期性取樣 RSS 與解碼計數,偵測穩態洩漏。
//!
//! 用法:
//! ```sh
//! cargo run --release --example soak -- <url> [分鐘,預設 60]
//! ```
//!
//! RSS 取樣用 `ps`(macOS/Linux;Windows 無 — 本工具僅開發用)。
//! 每分鐘輸出:`mem_rss_kb decoded_samples buffer_filled dropped`。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{bounded, unbounded};

use myradio::audio::buffer::AudioBuffer;
use myradio::audio::decode::{run as decode_run, Ctrl, DeviceCfg};
use myradio::audio::hls::source;

fn rss_kb() -> u64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", &std::process::id().to_string()])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&out.stdout).trim().parse().unwrap_or(0) * 1024
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let url = args.first().cloned().expect("用法:soak <url> [分鐘]");
    let minutes: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60);

    let stop = Arc::new(AtomicBool::new(false));
    let last_rx = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let (chunk_tx, chunk_rx) = bounded(256);
    let (ctrl_tx, ctrl_rx) = unbounded();
    let (devcfg_tx, devcfg_rx) = unbounded();
    let buffer = Arc::new(AudioBuffer::new(48_000 * 2 * 30));

    let buf2 = Arc::clone(&buffer);
    std::thread::spawn(move || {
        decode_run(chunk_rx, ctrl_tx, devcfg_rx, myradio::audio::gain_from(100, false), buf2)
    });
    {
        let url = url.clone();
        let stop = Arc::clone(&stop);
        let last_rx = Arc::clone(&last_rx);
        std::thread::spawn(move || {
            source::run_station(&url, &stop, chunk_tx, &last_rx);
        });
    }

    // 等 Ready → 送 DeviceCfg(48k stereo,與輸出端一致)。
    let rate = match ctrl_rx.recv_timeout(Duration::from_secs(60)) {
        Ok(Ctrl::Ready { rate, .. }) => {
            eprintln!("ready: {rate}Hz");
            rate
        }
        Ok(other) => panic!("unexpected ctrl: {other:?}"),
        Err(e) => panic!("等 Ready 逾時:{e}"),
    };
    let _ = devcfg_tx.send(DeviceCfg { rate: 48_000, ch: 2 });

    // 即時消費迴圈:48k stereo = 96_000 samples/s;每 30 秒取樣 RSS、
    // 每分鐘報表。ctrl 執行緒收錯誤(Failed/Stalled)立即中止。
    let ctrl_rx2 = ctrl_rx; // recv_timeout 佔用;單執行緒即可
    let start = Instant::now();
    let total = Duration::from_secs(minutes * 60);
    let mut chunk = vec![0f32; 4800]; // 50ms
    let mut next_report = Instant::now() + Duration::from_secs(60);
    let mut last_samples: u64 = 0;

    while start.elapsed() < total {
        if !stop.load(Ordering::Relaxed) {
            let n = buffer.pull(&mut chunk);
            let _ = n; // 消費即丟(soak 不聽聲)
        }
        match ctrl_rx2.try_recv() {
            Ok(Ctrl::Failed(e)) => {
                eprintln!("decode failed at {:?}: {e:?}", start.elapsed());
                std::process::exit(2);
            }
            Ok(Ctrl::Ended(end)) => {
                eprintln!("串流結束(重試窮盡?)at {:?}: {end:?}", start.elapsed());
                std::process::exit(3);
            }
            Ok(Ctrl::Ready { .. }) | Ok(Ctrl::SuspectLoop) => {}
            Err(_) => {}
        }
        if Instant::now() >= next_report {
            let samples = buffer.dropped();
            eprintln!(
                "[{:>4}] rss_kb={} filled={} dropped={} (+{})",
                start.elapsed().as_secs() / 60,
                rss_kb() / 1024,
                buffer.filled(),
                samples,
                samples.saturating_sub(last_samples),
            );
            last_samples = samples;
            next_report += Duration::from_secs(60);
        }
        let _ = rate;
        std::thread::sleep(Duration::from_millis(50));
    }

    stop.store(true, Ordering::Relaxed);
    eprintln!("soak 完成:{} 分鐘;最終 rss_kb={}", minutes, rss_kb() / 1024);
}