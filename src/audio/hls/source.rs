//! 區段來源(AU-008.F2):清單解析 → 區段依序下載 → Chunk 位元組流。
//!
//! live 語義:視窗耗盡後依 target duration 刷新清單、追蹤 MEDIA-SEQUENCE
//! 遞增;區段/清單失敗以指數退避重試(AU-003 語義),窮盡 → 可重試的
//! session 結束(引擎接手重連);`stop` 可在任何等待點中斷。
//!
//! 產出的區段位元組(TS/fMP4 原始)於 T13 加入解多工轉換後才與解碼管線
//! 對接;本模組專注清單/區段生命週期。

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::Sender;

use crate::audio::stream::{Chunk, SessionEnd};
use crate::audio::stream_err::StreamError;

/// 抓取抽象(單元測試注入失敗/無網路;AU-008 Acceptance)。
pub trait Fetcher {
    fn get_text(&self, url: &str) -> Result<String, StreamError>;
    fn get_bytes(&self, url: &str) -> Result<Vec<u8>, StreamError>;
}

/// HTTP 實作(SY-010 網路紀律:共用 UA、逾時)。
pub struct HttpFetcher {
    client: reqwest::blocking::Client,
}

impl HttpFetcher {
    pub fn new() -> Result<Self, StreamError> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(crate::audio::stream::UA)
            .connect_timeout(crate::audio::hls::FETCH_CONNECT_TIMEOUT)
            .timeout(crate::audio::hls::FETCH_TIMEOUT)
            .build()
            .map_err(StreamError::other)?;
        Ok(Self { client })
    }
}

impl Fetcher for HttpFetcher {
    fn get_text(&self, url: &str) -> Result<String, StreamError> {
        let resp = self.client.get(url).send().map_err(|e| StreamError::from_reqwest(&e))?;
        if !resp.status().is_success() {
            return Err(StreamError::http(resp.status().as_u16()));
        }
        resp.text().map_err(StreamError::other)
    }

    fn get_bytes(&self, url: &str) -> Result<Vec<u8>, StreamError> {
        let resp = self.client.get(url).send().map_err(|e| StreamError::from_reqwest(&e))?;
        if !resp.status().is_success() {
            return Err(StreamError::http(resp.status().as_u16()));
        }
        resp.bytes().map(|b| b.to_vec()).map_err(StreamError::other)
    }
}

/// 區段/清單重試:指數退避 1s→2s→4s…上限 30s,至多 [`MAX_RETRIES`] 次
/// (AU-003 語義;不可重試錯誤立即回傳)。
pub const MAX_RETRIES: u32 = 5;
const BACKOFF_CAP: Duration = Duration::from_secs(30);

fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(1u64 << (attempt - 1)).min(BACKOFF_CAP)
}

/// live 清單刷新無 target duration 時的保守預設。
const DEFAULT_REFRESH: Duration = Duration::from_secs(5);

/// 抓取活動餵狗包層:成功的清單/區段抓取更新 `last_rx`
/// (stall watchdog 語義 — HLS 無 ICY 位元組流,心跳改由此餵;失敗不餵)。
pub struct Heartbeat<F: Fetcher> {
    pub inner: F,
    pub last_rx: Arc<AtomicU64>,
}

impl<F: Fetcher> Fetcher for Heartbeat<F> {
    fn get_text(&self, url: &str) -> Result<String, StreamError> {
        let r = self.inner.get_text(url);
        if r.is_ok() {
            self.last_rx.store(crate::audio::stream::now_ms(), Ordering::Relaxed);
        }
        r
    }
    fn get_bytes(&self, url: &str) -> Result<Vec<u8>, StreamError> {
        let r = self.inner.get_bytes(url);
        if r.is_ok() {
            self.last_rx.store(crate::audio::stream::now_ms(), Ordering::Relaxed);
        }
        r
    }
}

/// 生產入口(引擎用):HttpFetcher + 餵狗 + 可中斷等待。等待以 250ms
/// 粒度檢查 `stop`,停止/換台不必等完整退避或刷新週期。
pub fn run_station(playlist_url: &str, stop: &AtomicBool, chunk_tx: Sender<Chunk>, last_rx: &Arc<AtomicU64>) {
    let fetcher = match HttpFetcher::new() {
        Ok(f) => f,
        Err(e) => {
            let _ = chunk_tx.send(Chunk::End(SessionEnd::Network(e)));
            return;
        }
    };
    let hb = Heartbeat { inner: fetcher, last_rx: Arc::clone(last_rx) };
    run(
        playlist_url,
        &hb,
        stop,
        chunk_tx,
        &mut |d: Duration| {
            let step = Duration::from_millis(250);
            let mut left = d;
            while left > step && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(step);
                left -= step;
            }
        },
    );
}

/// 執行 HLS 區段來源。永遠恰好送出一個 `Chunk::End`(或接收端已關閉)。
///
/// `sleep` 是等待鉤子(測試注入 no-wait 並記錄退避排程)。
pub fn run(
    playlist_url: &str,
    fetcher: &dyn Fetcher,
    stop: &AtomicBool,
    chunk_tx: Sender<Chunk>,
    sleep: &mut dyn FnMut(Duration),
) {
    if stop.load(Ordering::Relaxed) {
        let _ = chunk_tx.send(Chunk::End(SessionEnd::Stopped));
        return;
    }

    // --- 解析到 media playlist(master → 最高 BANDWIDTH variant)---
    let mut playlist;
    let mut playlist_url = playlist_url.to_string();
    match fetch_playlist_chain(&playlist_url, fetcher, stop, sleep) {
        Ok((pl, url)) => {
            playlist = pl;
            playlist_url = url;
        }
        Err(e) => {
            let _ = chunk_tx.send(Chunk::End(classify_end(e, stop)));
            return;
        }
    }

    let mut next_seq: u64 = 0; // 下一待輸出區段的序號(絕對)
    let mut is_vod = playlist.is_vod;
    // fMP4(AU-008.F4):EXT-X-MAP init section 快取,串接在首個 media 區段前。
    let mut init_pending: Option<Vec<u8>> = None;
    let mut init_done = false;

    loop {
        // 不支援的標記:F7 加密、BYTERANGE(明確錯誤、不重試)。
        if let Err(e) = check_unsupported(&playlist) {
            let _ = chunk_tx.send(Chunk::End(SessionEnd::Network(e)));
            return;
        }

        // fMP4:init 取得一次(每 playlist window 同款;discontinuity 換 map
        // 為邊緣案例,本版本以首份為準)。
        if playlist.has_map && !init_done {
            let uri = match playlist.map_uri.clone() {
                Some(u) => u,
                None => {
                    let _ = chunk_tx.send(Chunk::End(SessionEnd::Network(StreamError::unsupported(
                        "EXT-X-MAP 缺少 URI",
                    ))));
                    return;
                }
            };
            match with_retry(|| fetcher.get_bytes(&uri), stop, sleep) {
                Ok(bytes) => {
                    init_pending = Some(bytes);
                    init_done = true;
                }
                Err(e) => {
                    let _ = chunk_tx.send(Chunk::End(classify_end(e, stop)));
                    return;
                }
            }
        }

        // --- 輸出目前視窗的新區段 ---
        let base_seq = playlist.media_sequence;
        for (i, seg) in playlist.segments.iter().enumerate() {
            let seq = base_seq + i as u64;
            if seq < next_seq {
                continue;
            }
            if stop.load(Ordering::Relaxed) {
                let _ = chunk_tx.send(Chunk::End(SessionEnd::Stopped));
                return;
            }
            let url = seg.url.clone();
            let bytes = match with_retry(|| fetcher.get_bytes(&url), stop, sleep) {
                Ok(b) => b,
                Err(e) => {
                    let _ = chunk_tx.send(Chunk::End(classify_end(e, stop)));
                    return;
                }
            };
            let payload = match segment_payload(&bytes) {
                Ok(p) => p,
                Err(e) => {
                    // 區段內容損壞/無法解多工:可重試分類(重連自 live edge
                    // 續播;永久損壞則重連亦窮盡收束)。
                    let _ = chunk_tx.send(Chunk::End(classify_end(e, stop)));
                    return;
                }
            };
            // fMP4:init 串接在首個 media 區段前(僅一次)。
            let payload = match init_pending.take() {
                Some(init) => {
                    let mut v = Vec::with_capacity(init.len() + payload.len());
                    v.extend_from_slice(&init);
                    v.extend_from_slice(&payload);
                    v
                }
                None => payload,
            };
            if chunk_tx.send(Chunk::Audio(payload)).is_err() {
                return; // 引擎已拆
            }
            next_seq = seq + 1;
        }

        if is_vod {
            let _ = chunk_tx.send(Chunk::End(SessionEnd::StreamEnded));
            return;
        }

        // --- live:依 target duration 刷新(滑動窗口)---
        let wait = playlist.target_duration.map(Duration::from_secs).unwrap_or(DEFAULT_REFRESH);
        sleep(wait);
        if stop.load(Ordering::Relaxed) {
            let _ = chunk_tx.send(Chunk::End(SessionEnd::Stopped));
            return;
        }
        match fetch_playlist_chain(&playlist_url, fetcher, stop, sleep) {
            Ok((pl, url)) => {
                playlist = pl;
                playlist_url = url;
                is_vod = playlist.is_vod;
            }
            Err(e) => {
                let _ = chunk_tx.send(Chunk::End(classify_end(e, stop)));
                return;
            }
        }
    }
}

/// 加密/BYTERANGE 等本版本不支援的標記(F7)。
fn check_unsupported(pl: &crate::audio::hls::playlist::MediaPlaylist) -> Result<(), StreamError> {
    if pl.has_key {
        return Err(StreamError::unsupported("加密串流(EXT-X-KEY)不支援"));
    }
    if pl.segments.iter().any(|s| s.byte_range) {
        return Err(StreamError::unsupported("EXT-X-BYTERANGE 區段不支援"));
    }
    Ok(())
}

/// 區段位元組轉換(AU-008.F3):TS 區段解多工成 ES;其餘原樣通過
/// (fMP4 init 串接見 T14)。
fn segment_payload(bytes: &[u8]) -> Result<Vec<u8>, StreamError> {
    if looks_like_ts(bytes) {
        crate::audio::hls::demux::demux_audio(bytes).map(|a| a.es).map_err(StreamError::other)
    } else {
        Ok(bytes.to_vec())
    }
}

/// TS 研判:0x47 sync + 188-byte 對齊(lenient:短於兩封包不判 TS)。
fn looks_like_ts(bytes: &[u8]) -> bool {
    bytes.first() == Some(&0x47) && bytes.len() >= 2 * 188 && bytes.len().is_multiple_of(188)
}

/// stop 已設 → Stopped(引擎主動拆);否則保留網路錯誤分類。
fn classify_end(e: StreamError, stop: &AtomicBool) -> SessionEnd {
    if stop.load(Ordering::Relaxed) {
        SessionEnd::Stopped
    } else {
        SessionEnd::Network(e)
    }
}

/// 指數退避重試(AU-003 語義):不可重試錯誤立即回傳;stop 設定時中止。
fn with_retry<T>(
    op: impl Fn() -> Result<T, StreamError>,
    stop: &AtomicBool,
    sleep: &mut dyn FnMut(Duration),
) -> Result<T, StreamError> {
    let mut attempt: u32 = 0;
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(StreamError::other("已停止"));
        }
        match op() {
            Ok(v) => return Ok(v),
            Err(e) if !e.retryable() => return Err(e),
            Err(e) => {
                attempt += 1;
                if attempt > MAX_RETRIES {
                    return Err(e);
                }
                tracing::debug!(attempt, error = %e, "hls fetch failed; backing off");
                sleep(backoff(attempt));
            }
        }
    }
}

/// 抓取並解析清單;master 跟隨最高 BANDWIDTH 的 variant(F1)。
/// 回傳 (media playlist, 其絕對 URL)。
fn fetch_playlist_chain(
    start_url: &str,
    fetcher: &dyn Fetcher,
    stop: &AtomicBool,
    sleep: &mut dyn FnMut(Duration),
) -> Result<(crate::audio::hls::playlist::MediaPlaylist, String), StreamError> {
    let mut url = start_url.to_string();
    loop {
        let u = url.clone();
        let text = with_retry(|| fetcher.get_text(&u), stop, sleep)?;
        match crate::audio::hls::playlist::playlist_kind(&text) {
            Some("master") => {
                let variants = crate::audio::hls::playlist::parse_master(&text, &url)
                    .map_err(StreamError::unsupported)?;
                let best = variants
                    .iter()
                    .max_by_key(|v| v.bandwidth)
                    .ok_or_else(|| StreamError::unsupported("master playlist: no variants"))?;
                url = best.url.clone();
            }
            Some("media") => {
                let pl = crate::audio::hls::playlist::parse_media(&text, &url)
                    .map_err(StreamError::unsupported)?;
                return Ok((pl, url));
            }
            _ => return Err(StreamError::unsupported("不是有效的 m3u8 播放清單")),
        }
    }
}

// ---------------------------------------------------------------- tests

// spec: AU-008.F2/Acceptance(清單刷新、滑動窗口、重試 — MockFetcher 注入)
#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::stream_err::StreamError;
    use crossbeam_channel::bounded;
    use std::collections::{HashMap, VecDeque};
    use std::sync::Mutex;

    /// 腳本化 fetcher:清單依序回傳、區段由 map 供給(可設定前 N 次失敗)。
    struct MockFetcher {
        playlists: Mutex<VecDeque<String>>,
        segments: Mutex<HashMap<String, (usize, Vec<u8>)>>, // url → (剩餘失敗次數, 內容)
        fetched: Mutex<Vec<String>>,
    }

    impl MockFetcher {
        fn new() -> Self {
            Self {
                playlists: Mutex::new(VecDeque::new()),
                segments: Mutex::new(HashMap::new()),
                fetched: Mutex::new(Vec::new()),
            }
        }
        fn push_playlist(&self, text: &str) -> &Self {
            self.playlists.lock().unwrap().push_back(text.to_string());
            self
        }
        fn segment(&self, url: &str, bytes: &[u8]) -> &Self {
            self.segments.lock().unwrap().insert(url.to_string(), (0, bytes.to_vec()));
            self
        }
        /// 前 n 次失敗(可重試錯誤),其後成功。
        fn segment_fail_first(&self, url: &str, n: usize, bytes: &[u8]) -> &Self {
            self.segments.lock().unwrap().insert(url.to_string(), (n, bytes.to_vec()));
            self
        }
        fn fetched_urls(&self) -> Vec<String> {
            self.fetched.lock().unwrap().clone()
        }
    }

    impl Fetcher for MockFetcher {
        fn get_text(&self, url: &str) -> Result<String, StreamError> {
            self.fetched.lock().unwrap().push(format!("playlist:{url}"));
            self.playlists
                .lock()
                .unwrap()
                .pop_front()
                .ok_or_else(|| StreamError::http(500)) // 清單耗盡 → 可重試
        }
        fn get_bytes(&self, url: &str) -> Result<Vec<u8>, StreamError> {
            self.fetched.lock().unwrap().push(format!("segment:{url}"));
            let mut map = self.segments.lock().unwrap();
            match map.get_mut(url) {
                Some((0, data)) => Ok(data.clone()),
                Some((n, _bytes)) => {
                    *n -= 1;
                    Err(StreamError::Timeout("mock segment timeout".into()))
                }
                None => Err(StreamError::http(404)), // 未知區段 → 永久失敗
            }
        }
    }

    /// 跑 run() 並收斂所有輸出(含 sleep 記錄)。
    fn drive(fetcher: &MockFetcher, url: &str, stop: &AtomicBool) -> (Vec<Chunk>, Vec<Duration>) {
        let (chunk_tx, chunk_rx) = bounded(64);
        let sleeps: Mutex<Vec<Duration>> = Mutex::new(Vec::new());
        {
            let sleeps_ref = &sleeps;
            let mut sleep_hook = move |d: Duration| sleeps_ref.lock().unwrap().push(d);
            run(url, fetcher, stop, chunk_tx, &mut sleep_hook);
        }
        let mut out = Vec::new();
        while let Ok(c) = chunk_rx.try_recv() {
            out.push(c);
        }
        let logged = sleeps.lock().unwrap().clone();
        (out, logged)
    }

    fn audio_bytes(chunks: &[Chunk]) -> Vec<Vec<u8>> {
        chunks
            .iter()
            .filter_map(|c| match c {
                Chunk::Audio(v) => Some(v.clone()),
                _ => None,
            })
            .collect()
    }

    fn end_of(chunks: &[Chunk]) -> Option<SessionEnd> {
        chunks.iter().rev().find_map(|c| match c {
            Chunk::End(e) => Some(clone_end(e)),
            _ => None,
        })
    }

    fn clone_end(e: &SessionEnd) -> SessionEnd {
        match e {
            SessionEnd::StreamEnded => SessionEnd::StreamEnded,
            SessionEnd::Network(se) => SessionEnd::Network(se.clone()),
            SessionEnd::Decode(s) => SessionEnd::Decode(s.clone()),
            SessionEnd::Stopped => SessionEnd::Stopped,
        }
    }

    const VOD: &str = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\ns1.ts\n#EXTINF:4.0,\ns2.ts\n#EXT-X-ENDLIST\n";

    // spec: AU-008.F2(VOD:依序產出全部區段 → StreamEnded)
    #[test]
    fn vod_emits_all_segments_then_ends() {
        let f = MockFetcher::new();
        f.push_playlist(VOD);
        f.segment("https://e.com/s1.ts", b"AAA");
        f.segment("https://e.com/s2.ts", b"BBB");
        let (chunks, sleeps) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        assert_eq!(audio_bytes(&chunks), vec![b"AAA".to_vec(), b"BBB".to_vec()]);
        assert!(matches!(end_of(&chunks), Some(SessionEnd::StreamEnded)));
        assert!(sleeps.is_empty(), "VOD 不刷新:sleeps={sleeps:?}");
    }

    // spec: AU-008.F2(live 滑動窗口:MEDIA-SEQUENCE 遞增追蹤)
    #[test]
    fn live_tracks_sliding_window() {
        let f = MockFetcher::new();
        // v1:seq 0、兩段;v2:seq 2、兩段;之後清單耗盡(500)→ 重試窮盡。
        f.push_playlist("#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\na.ts\n#EXTINF:4.0,\nb.ts\n");
        f.push_playlist("#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:2\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\nc.ts\n#EXTINF:4.0,\nd.ts\n");
        f.segment("https://e.com/a.ts", b"1");
        f.segment("https://e.com/b.ts", b"2");
        f.segment("https://e.com/c.ts", b"3");
        f.segment("https://e.com/d.ts", b"4");
        let (chunks, sleeps) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        assert_eq!(audio_bytes(&chunks), vec![b"1".to_vec(), b"2".to_vec(), b"3".to_vec(), b"4".to_vec()]);
        // 重試窮盡 → 可重試結束(引擎重連)。
        match end_of(&chunks) {
            Some(SessionEnd::Network(e)) => assert!(e.retryable(), "應為可重試:{e:?}"),
            other => panic!("expected retryable Network end, got {other:?}"),
        }
        // live 等待過(刷新節奏)+ 重試退避。
        assert!(!sleeps.is_empty());
        assert!(sleeps.contains(&Duration::from_secs(4)), "刷新等待應為 target duration: {sleeps:?}");
    }

    // spec: AU-008.F2(區段失敗指數退避重試 → 成功)
    #[test]
    fn segment_retry_backoff_then_success() {
        let f = MockFetcher::new();
        f.push_playlist(VOD);
        f.segment_fail_first("https://e.com/s1.ts", 2, b"AAA");
        f.segment("https://e.com/s2.ts", b"BBB");
        let (chunks, sleeps) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        assert_eq!(audio_bytes(&chunks), vec![b"AAA".to_vec(), b"BBB".to_vec()]);
        assert!(matches!(end_of(&chunks), Some(SessionEnd::StreamEnded)));
        assert_eq!(sleeps, vec![Duration::from_secs(1), Duration::from_secs(2)], "退避 1s→2s");
    }

    // spec: AU-008.F2(重試窮盡 → 可重試結束,不無限重試)
    #[test]
    fn segment_retries_exhausted_ends_session() {
        let f = MockFetcher::new();
        f.push_playlist(VOD);
        f.segment_fail_first("https://e.com/s1.ts", usize::MAX, b"AAA");
        f.segment("https://e.com/s2.ts", b"BBB");
        let (chunks, sleeps) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        assert!(audio_bytes(&chunks).is_empty());
        match end_of(&chunks) {
            Some(SessionEnd::Network(e)) => assert!(e.retryable()),
            other => panic!("expected retryable end, got {other:?}"),
        }
        // 首次 + MAX_RETRIES 次重試 → MAX_RETRIES 次退避。
        assert_eq!(sleeps.len(), MAX_RETRIES as usize);
        assert_eq!(sleeps[0], Duration::from_secs(1));
        assert_eq!(*sleeps.last().unwrap(), Duration::from_secs(16));
    }

    // spec: AU-008.F7(加密串流:明確錯誤、不重試)
    #[test]
    fn encrypted_playlist_unsupported_no_retry() {
        let enc = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k.key\"\n#EXT-X-TARGETDURATION:4\n#EXTINF:4.0,\ns1.ts\n#EXT-X-ENDLIST\n";
        let f = MockFetcher::new();
        f.push_playlist(enc);
        let (chunks, sleeps) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        assert!(audio_bytes(&chunks).is_empty());
        match end_of(&chunks) {
            Some(SessionEnd::Network(StreamError::UnsupportedFormat(m))) => {
                assert!(m.contains("加密") || m.to_lowercase().contains("encrypt"), "{m}");
            }
            other => panic!("expected unsupported end, got {other:?}"),
        }
        assert!(sleeps.is_empty(), "不支援錯誤不重試");
    }

    // spec: AU-008.F1(master playlist:跟隨最高 BANDWIDTH variant)
    #[test]
    fn master_follows_highest_bandwidth() {
        let master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=56000\nlow.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=150000\nhigh.m3u8\n";
        let f = MockFetcher::new();
        f.push_playlist(master);
        f.push_playlist(VOD);
        f.segment("https://e.com/s1.ts", b"AAA");
        f.segment("https://e.com/s2.ts", b"BBB");
        let (chunks, _) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        assert_eq!(audio_bytes(&chunks), vec![b"AAA".to_vec(), b"BBB".to_vec()]);
        let urls = f.fetched_urls();
        assert!(urls.contains(&"playlist:https://e.com/high.m3u8".into()), "{urls:?}");
        assert!(!urls.iter().any(|u| u.contains("low.m3u8")), "{urls:?}");
    }

    // spec: AU-008.F2(stop 可中斷:未設 stop 前即結束)
    #[test]
    fn stop_flag_interrupts() {
        let f = MockFetcher::new();
        f.push_playlist(VOD);
        f.segment("https://e.com/s1.ts", b"AAA");
        let stop = AtomicBool::new(true);
        let (chunks, _) = drive(&f, "https://e.com/i.m3u8", &stop);
        assert!(audio_bytes(&chunks).is_empty());
        assert!(matches!(end_of(&chunks), Some(SessionEnd::Stopped)));
    }

    // spec: AU-008.F1(垃圾內容 → 不支援錯誤,不重試)
    #[test]
    fn garbage_playlist_unsupported() {
        let f = MockFetcher::new();
        f.push_playlist("this is not a playlist");
        let (chunks, sleeps) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        assert!(audio_bytes(&chunks).is_empty());
        assert!(matches!(end_of(&chunks), Some(SessionEnd::Network(StreamError::UnsupportedFormat(_)))));
        assert!(sleeps.is_empty());
    }

    fn fixture(name: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    // spec: AU-008.F3(TS 區段解多工產品化:來源輸出 ADTS ES、非原始 TS)
    #[test]
    fn ts_segment_demuxed_to_es() {
        let ts_bytes = std::fs::read(fixture("tone_aac.ts")).expect("fixture");
        let f = MockFetcher::new();
        f.push_playlist(VOD);
        f.segment("https://e.com/s1.ts", &ts_bytes);
        f.segment("https://e.com/s2.ts", b"BBB"); // 非 TS → 原樣
        let (chunks, _) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        let audio = audio_bytes(&chunks);
        assert_eq!(audio.len(), 2);
        // s1:TS → ES(ADTS sync),不是 0x47 開頭的原始 TS
        assert_eq!(audio[0][0], 0xFF, "ADTS sync byte");
        assert_eq!(audio[0][1] & 0xF0, 0xF0, "ADTS sync continuation");
        assert!(audio[0].len() < ts_bytes.len(), "ES 應小於原始 TS(剝標頭)");
        // s2:非 TS 原樣通過
        assert_eq!(audio[1], b"BBB");
    }

    // spec: AU-008.F4(非 TS 區段(fMP4 media)本階段原樣通過 — T14 接 init 串接)
    #[test]
    fn non_ts_segment_passthrough() {
        let f = MockFetcher::new();
        f.push_playlist(VOD);
        f.segment("https://e.com/s1.ts", b"\x00\x00\x00\x20ftypisom");
        f.segment("https://e.com/s2.ts", b"BBB");
        let (chunks, _) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        let audio = audio_bytes(&chunks);
        assert_eq!(audio[0], b"\x00\x00\x00\x20ftypisom");
        assert_eq!(audio[1], b"BBB");
    }

    // spec: AU-008.F4(fMP4:EXT-X-MAP init 串接在首段之前;後續段原樣)
    #[test]
    fn fmp4_init_prepended_once() {
        let pl = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-MAP:URI=\"init.mp4\"\n\
            #EXTINF:4.0,\ns1.m4s\n#EXTINF:4.0,\ns2.m4s\n#EXT-X-ENDLIST\n";
        let f = MockFetcher::new();
        f.push_playlist(pl);
        f.segment("https://e.com/init.mp4", b"INIT");
        f.segment("https://e.com/s1.m4s", b"MOOF1");
        f.segment("https://e.com/s2.m4s", b"MOOF2");
        let (chunks, _) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        let audio = audio_bytes(&chunks);
        assert_eq!(audio, vec![b"INITMOOF1".to_vec(), b"MOOF2".to_vec()]);
        assert!(matches!(end_of(&chunks), Some(SessionEnd::StreamEnded)));
    }

    // spec: AU-008.F4(EXT-X-MAP 缺 URI → 明確錯誤,不無聲失敗)
    #[test]
    fn fmp4_map_without_uri_unsupported() {
        let pl = "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-MAP:BYTERANGE=\"1@0\"\n\
            #EXTINF:4.0,\ns1.m4s\n#EXT-X-ENDLIST\n";
        let f = MockFetcher::new();
        f.push_playlist(pl);
        let (chunks, sleeps) = drive(&f, "https://e.com/i.m3u8", &AtomicBool::new(false));
        assert!(audio_bytes(&chunks).is_empty());
        assert!(matches!(end_of(&chunks), Some(SessionEnd::Network(StreamError::UnsupportedFormat(_)))));
        assert!(sleeps.is_empty());
    }

    // spec: AU-008.F5(stall watchdog 心跳:抓取活動更新 last_rx —
    // HLS 路徑無 ICY 位元組流,心跳改由區段/清單抓取餵狗)
    #[test]
    fn heartbeat_fetcher_updates_last_rx() {
        let last_rx = std::sync::Arc::new(AtomicU64::new(0));
        let inner = MockFetcher::new();
        inner.push_playlist(VOD);
        inner.segment("https://e.com/s1.ts", b"A");
        inner.segment("https://e.com/s2.ts", b"B");
        {
            let hb = Heartbeat { inner, last_rx: std::sync::Arc::clone(&last_rx) };
            let _ = hb.get_text("https://e.com/i.m3u8").expect("text");
            assert!(last_rx.load(Ordering::Relaxed) > 0, "get_text 成功須餵狗");
            let _ = hb.get_bytes("https://e.com/s1.ts").expect("bytes");
            assert!(last_rx.load(Ordering::Relaxed) > 0, "get_bytes 成功須餵狗");
        }
        // 失敗不餵狗(維持 watchdog 語義)
        let last2 = std::sync::Arc::new(AtomicU64::new(0));
        let inner2 = MockFetcher::new(); // 無清單 → 500
        {
            let hb = Heartbeat { inner: inner2, last_rx: std::sync::Arc::clone(&last2) };
            assert!(hb.get_text("https://e.com/x.m3u8").is_err());
            assert_eq!(last2.load(Ordering::Relaxed), 0);
        }
    }
}