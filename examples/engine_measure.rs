//! SY-005 量測工具:完整引擎播放(串流+解碼+輸出)的 RSS/CPU 取樣。
//!
//! 用法:`cargo run --release --example engine_measure -- <url> [秒,預設 60]`
//! 週期性輸出 `elapsed rss_kb`;CPU 由外層 `top -l 2 -pid <pid>` 取樣。

use myradio::audio::{AudioEngine, Command, StationRef};

fn rss_kb() -> u64 {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", &std::process::id().to_string()])
        .output()
        .expect("ps");
    String::from_utf8_lossy(&out.stdout).trim().parse().unwrap_or(0) * 1024
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let url = args.first().cloned().expect("用法:engine_measure <url> [秒]");
    let secs: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60);

    let engine = AudioEngine::spawn(myradio::audio::gain_from(100, false), 8);
    engine.send(Command::Play(StationRef::new(0, String::from("measure"), url)));

    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(secs) {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let e = start.elapsed().as_secs();
        if e.is_multiple_of(10) && e > 0 {
            eprintln!("[{:>3}s] rss_kb={}", e, rss_kb() / 1024);
        }
    }
    let mut engine = engine;
    engine.shutdown();
    eprintln!("done;最終 rss_kb={}", rss_kb() / 1024);
}
