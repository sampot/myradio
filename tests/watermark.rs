//! T18 soak 前的水位節流驗證(AU-008.F3:輸出時序由緩衝高/低水位吸收)。
//!
//! HLS 區段以網路速度送達(快於實際播放),decode 執行緒若無節流會跑在
//! 消費之前,緩衝頂滿後環形丟最舊取樣(audible 跳幀)。本測試驗證:
//! 小緩衝 + 加長 fixture(重複串接,ES 訊框自足)+ 即時速率消費者 →
//! filled 峰值不得超過高水位(~75% cap + 一個packet 餘量)。

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use myradio::audio::buffer::AudioBuffer;
use myradio::audio::decode::{run as decode_run, Ctrl, DeviceCfg};
use myradio::audio::stream::Chunk;

// spec: AU-008.F3(水位節流:供給快於消費時 filled 不得頂滿)
#[test]
fn decode_throttles_at_high_watermark() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tone_aac_lc.aac"))
        .expect("fixture");
    // 加長:重複 ~8 份 → 數秒音訊,確保測試期間供給一直快於消費。
    let mut payload = Vec::new();
    for _ in 0..8 {
        payload.extend_from_slice(&bytes);
    }

    // 小緩衝:1 秒(48k stereo)。高水位 75% → 峰值應 ≤ ~80% cap。
    let cap = 48_000 * 2;
    let buffer = Arc::new(AudioBuffer::new(cap));
    let peak = Arc::new(AtomicUsize::new(0));
    let running = Arc::new(AtomicBool::new(true));

    // 監聽執行緒:取 filled 峰值。
    {
        let buffer = Arc::clone(&buffer);
        let peak = Arc::clone(&peak);
        let running = Arc::clone(&running);
        std::thread::spawn(move || {
            while running.load(Ordering::Relaxed) {
                peak.fetch_max(buffer.filled(), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(2));
            }
        });
    }

    // 消費者:即時速率(48k stereo = 96_000 samples/s;50ms × 4800)。
    {
        let buffer = Arc::clone(&buffer);
        let running = Arc::clone(&running);
        std::thread::spawn(move || {
            let mut out = vec![0f32; 4800];
            while running.load(Ordering::Relaxed) {
                buffer.pull(&mut out);
                std::thread::sleep(Duration::from_millis(50));
            }
        });
    }

    let (chunk_tx, chunk_rx) = crossbeam_channel::unbounded();
    let (ctrl_tx, ctrl_rx) = crossbeam_channel::unbounded();
    let (devcfg_tx, devcfg_rx) = crossbeam_channel::unbounded();
    for c in payload.chunks(4096) {
        chunk_tx.send(Chunk::Audio(c.to_vec())).unwrap();
    }
    drop(chunk_tx);

    let buf2 = Arc::clone(&buffer);
    std::thread::spawn(move || {
        decode_run(chunk_rx, ctrl_tx, devcfg_rx, myradio::audio::gain_from(100, false), buf2)
    });

    // 主執行緒:Ready → DeviceCfg;等 Ended(節流生效時總時長 ≈ 音訊長度)。
    let start = Instant::now();
    let mut devcfg_sent = false;
    loop {
        match ctrl_rx.recv_timeout(Duration::from_secs(60)) {
            Ok(Ctrl::Ready { .. }) if !devcfg_sent => {
                let _ = devcfg_tx.send(DeviceCfg { rate: 48_000, ch: 2 });
                devcfg_sent = true;
            }
            Ok(Ctrl::Ended(_)) => break,
            Ok(_) => {}
            Err(e) => panic!("ctrl 逾時:{e}"),
        }
        assert!(start.elapsed() < Duration::from_secs(90), "解碼逾時");
    }
    running.store(false, Ordering::Relaxed);

    let p = peak.load(Ordering::Relaxed);
    eprintln!("peak={p} cap={cap} ({:.0}%) elapsed={:?}", p as f64 / cap as f64 * 100.0, start.elapsed());
    // 無節流:peak == cap(頂滿);有節流:peak ≤ ~80%。
    assert!(p * 100 <= cap * 82, "水位節流失效:peak={p} cap={cap}");
}
