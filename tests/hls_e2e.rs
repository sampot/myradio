//! AU-008.F2/F3 e2e:真實 HLS 電台經完整管線(source → Chunk → decode →
//! buffer)。需要網路;URL 可經環境變數覆寫(失效時重取法:RB API
//! hls=1 + clickcount 遞減,見 plans/v0.3.0.md)。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{bounded, unbounded};

use myradio::audio::buffer::AudioBuffer;
use myradio::audio::decode::{run as decode_run, Ctrl, DeviceCfg};
use myradio::audio::hls::source::{self, HttpFetcher};

/// 完整管線 e2e:source 執行緒 + decode 執行緒;等 Ready → DeviceCfg →
/// 緩衝累積 ≥1 秒;`stop` 收束。回傳 (ready_rate, buffered samples)。
fn pipeline_e2e(playlist_url: &str, env_key: &str) -> (u32, usize) {
    let url = std::env::var(env_key).unwrap_or_else(|_| playlist_url.to_string());
    let fetcher = HttpFetcher::new().expect("http client");

    let stop = Arc::new(AtomicBool::new(false));
    let (chunk_tx, chunk_rx) = bounded(256);
    let (ctrl_tx, ctrl_rx) = unbounded();
    let (devcfg_tx, devcfg_rx) = unbounded();
    let buffer = Arc::new(AudioBuffer::new(48_000 * 2 * 30));

    let buf2 = Arc::clone(&buffer);
    std::thread::spawn(move || {
        decode_run(chunk_rx, ctrl_tx, devcfg_rx, myradio::audio::gain_from(100, false), buf2)
    });
    let stop2 = Arc::clone(&stop);
    std::thread::spawn(move || {
        let mut no_sleep = |_d: Duration| {};
        source::run(&url, &fetcher, &stop2, chunk_tx, &mut no_sleep);
    });

    // --- Ready(探測+首個可解碼區段)---
    let (rate, _ch) = match ctrl_rx.recv_timeout(Duration::from_secs(45)) {
        Ok(Ctrl::Ready { rate, ch, codec }) => {
            eprintln!("ready: {rate}Hz/{ch}ch codec={codec:?}");
            (rate, ch)
        }
        Ok(other) => panic!("unexpected ctrl: {other:?}"),
        Err(e) => panic!("timeout waiting Ready: {e}"),
    };
    let _ = devcfg_tx.send(DeviceCfg { rate: 48_000, ch: 2 });

    // --- 緩衝累積 ≥ 1 秒(48k stereo)---
    let deadline = Instant::now() + Duration::from_secs(90);
    while buffer.filled() < 48_000 * 2 {
        std::thread::sleep(Duration::from_millis(200));
        if let Ok(Ctrl::Failed(e)) = ctrl_rx.try_recv() {
            panic!("decode failed: {e:?}");
        }
        assert!(Instant::now() < deadline, "緩衝累積逾時(filled={})", buffer.filled());
    }

    stop.store(true, Ordering::Relaxed);
    let filled = buffer.filled();
    eprintln!("buffered: {filled} samples");
    assert!(filled > 0);
    (rate, filled)
}

// spec: AU-008.F2/F3(真實電台:BBC Radio 4 HE-AAC 經 TS 封裝 —
// master→variant→段→TS 解多工→FDK HE-AAC)
#[test]
#[ignore = "需要網路:真實 HLS 電台(BBC Radio 4 HE-AAC)"]
fn hls_real_station_bbc_he_aac() {
    let (rate, _filled) = pipeline_e2e(
        "http://as-hls-ww-live.akamaized.net/pool_55057080/live/ww/bbc_radio_fourfm/bbc_radio_fourfm.isml/bbc_radio_fourfm-audio%3d48000.m3u8",
        "MYRADIO_HLS_URL",
    );
    assert!(rate > 0);
}

// spec: AU-008.F2/F3(真實電台:FIP AAC-LC 經 TS、root-relative 區段 URI)
#[test]
#[ignore = "需要網路:真實 HLS 電台(FIP AAC-LC)"]
fn hls_real_station_fip_aac() {
    let (rate, _filled) = pipeline_e2e(
        "https://stream.radiofrance.fr/fip/fip.m3u8",
        "MYRADIO_HLS_URL_FIP",
    );
    assert!(rate > 0);
}