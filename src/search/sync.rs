//! One-shot bulk sync of the Radio Browser database into the local mirror
//! (v0.2.0, `localdb.rs`).
//!
//! Pages through `/json/stations` (5,000 rows/request — measured 2026-12:
//! ≈6 MB / 4 s per page), writes a **staging file**, then swaps it in with
//! an atomic rename. The live database is only touched by the final rename,
//! so a failed/partial sync leaves the previous database fully usable.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};

use super::client;
use super::localdb::{self, RB_SCHEMA};
use super::model::SearchStation;

/// Rows per API request (also the seed import's chunk size).
pub const PAGE_SIZE: u32 = 5_000;
/// Safety stop so a misbehaving server can't loop forever (1M rows max).
const MAX_PAGES: u32 = 200;

const INSERT_SQL: &str = "INSERT INTO rb_stations \
     (stationuuid, name, url, url_resolved, homepage, favicon, tags, country, countrycode, \
      language, codec, bitrate, hls, lastcheckok, clickcount) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15) \
     ON CONFLICT(stationuuid) DO UPDATE SET \
      name = excluded.name, url = excluded.url, url_resolved = excluded.url_resolved, \
      homepage = excluded.homepage, favicon = excluded.favicon, tags = excluded.tags, \
      country = excluded.country, countrycode = excluded.countrycode, \
      language = excluded.language, codec = excluded.codec, bitrate = excluded.bitrate, \
      hls = excluded.hls, lastcheckok = excluded.lastcheckok, clickcount = excluded.clickcount";

/// Progress tick reported after each completed page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncProgress {
    /// Rows downloaded so far (this sync).
    pub rows: usize,
}

/// Result of a successful sync.
#[derive(Debug, Clone, PartialEq)]
pub struct SyncSummary {
    /// Stations in the new mirror.
    pub rows: i64,
    /// Unix seconds when the sync completed.
    pub synced_at: i64,
    /// Rows skipped by the format filter (SR-002.F9).
    pub skipped: usize,
}

/// Sync `db_path` from the live API (production entry point).
pub fn sync_default(db_path: &Path, on_progress: impl FnMut(SyncProgress)) -> Result<SyncSummary, String> {
    sync(db_path, localdb::now_unix(), fetch_page, on_progress)
}

/// One page from the real API: mirror-walked GET with the sync filters
/// (`hidebroken`, clickcount order — same semantics as the remote search).
fn fetch_page(offset: u32) -> Result<Vec<SearchStation>, String> {
    let query = vec![
        ("hidebroken".to_string(), "true".to_string()),
        ("order".to_string(), "clickcount".to_string()),
        ("reverse".to_string(), "true".to_string()),
        ("limit".to_string(), PAGE_SIZE.to_string()),
        ("offset".to_string(), offset.to_string()),
    ];
    client::get_json("/json/stations", &query)
}

/// Core sync loop, seam-injected for tests: `fetch(offset)` returns one page
/// (an empty page ends the sync).
pub fn sync<F, G>(db_path: &Path, now: i64, mut fetch: F, mut progress: G) -> Result<SyncSummary, String>
where
    F: FnMut(u32) -> Result<Vec<SearchStation>, String>,
    G: FnMut(SyncProgress),
{
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("建立資料目錄失敗:{e}"))?;
    }
    let staging = staging_path(db_path);
    cleanup_staging(&staging);

    let result = build_staging(db_path, &staging, now, &mut fetch, &mut progress);
    if result.is_err() {
        // Never leave a half-built mirror behind; the old db stays in place.
        cleanup_staging(&staging);
    }
    result
}

fn build_staging<F, G>(
    db_path: &Path,
    staging: &Path,
    now: i64,
    fetch: &mut F,
    progress: &mut G,
) -> Result<SyncSummary, String>
where
    F: FnMut(u32) -> Result<Vec<SearchStation>, String>,
    G: FnMut(SyncProgress),
{
    let conn = Connection::open(staging).map_err(|e| format!("建立暫存資料庫失敗:{e}"))?;
    conn.execute_batch("PRAGMA journal_mode = DELETE; PRAGMA synchronous = NORMAL;")
        .map_err(|e| format!("設定暫存資料庫失敗:{e}"))?;
    conn.execute_batch(RB_SCHEMA).map_err(|e| format!("建立資料表失敗:{e}"))?;

    let summary = {
        let tx = conn.unchecked_transaction().map_err(|e| format!("開啟交易失敗:{e}"))?;
        let mut stmt = tx.prepare(INSERT_SQL).map_err(|e| format!("準備寫入敘述失敗:{e}"))?;
        let mut downloaded = 0usize;
        let mut skipped = 0usize;
        let mut exhausted = false;
        for page in 0..MAX_PAGES {
            let page_rows = fetch(page * PAGE_SIZE)?;
            for s in &page_rows {
                // SR-002.F9:不支援格式不入鏡像(同步與 seed 匯入共用此路徑)。
                if !s.is_format_supported() {
                    skipped += 1;
                    continue;
                }
                stmt.execute(rusqlite::params![
                    s.stationuuid,
                    s.name,
                    s.url,
                    s.url_resolved,
                    s.homepage,
                    s.favicon,
                    s.tags,
                    s.country,
                    s.countrycode,
                    s.language,
                    s.codec,
                    s.bitrate,
                    s.hls.unwrap_or(0),
                    s.lastcheckok,
                    s.clickcount.unwrap_or(0),
                ])
                .map_err(|e| format!("寫入電台失敗:{e}"))?;
            }
            downloaded += page_rows.len();
            progress(SyncProgress { rows: downloaded });
            if page_rows.is_empty() {
                exhausted = true;
                break;
            }
        }
        if !exhausted {
            // Server kept serving full pages past the safety cap — the mirror
            // is truncated; log loudly so the next sync can correct it.
            tracing::warn!(pages = MAX_PAGES, rows = downloaded, "同步達到頁數上限,結果可能被截斷");
        }
        drop(stmt); // release the borrow on `tx` before querying/committing
        let count: i64 = tx
            .query_row("SELECT COUNT(*) FROM rb_stations", [], |r| r.get(0))
            .map_err(|e| format!("統計失敗:{e}"))?;
        tx.execute(
            "INSERT OR REPLACE INTO rb_meta (key, value) VALUES ('synced_at', ?1), ('row_count', ?2)",
            params![now.to_string(), count.to_string()],
        )
        .map_err(|e| format!("寫入同步資訊失敗:{e}"))?;
        tx.commit().map_err(|e| format!("提交交易失敗:{e}"))?;
        SyncSummary { rows: count, synced_at: now, skipped }
    };
    drop(conn); // close before the rename (Windows file locking)

    // Atomic swap: the live db is replaced only when the new one is complete.
    std::fs::rename(staging, db_path).map_err(|e| format!("換入新資料庫失敗:{e}"))?;
    // Stale sidecars of the old file (shouldn't exist with journal_mode=DELETE).
    for suffix in ["-wal", "-shm"] {
        let mut side = db_path.as_os_str().to_os_string();
        side.push(suffix);
        std::fs::remove_file(PathBuf::from(side)).ok();
    }
    tracing::info!(rows = summary.rows, "電台資料庫同步完成");
    if summary.skipped > 0 {
        // Charter: tracing logs are English.
        tracing::info!(skipped = summary.skipped, "unsupported formats skipped (SR-002.F9)");
    }
    Ok(summary)
}

fn staging_path(db: &Path) -> PathBuf {
    let mut p = db.as_os_str().to_os_string();
    p.push(".sync-tmp");
    PathBuf::from(p)
}

fn cleanup_staging(staging: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let mut p = staging.as_os_str().to_os_string();
        p.push(suffix);
        std::fs::remove_file(PathBuf::from(p)).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::SearchParams;

    fn station(uuid: &str, name: &str, url: &str, clicks: i64) -> SearchStation {
        serde_json::from_value(serde_json::json!({
            "stationuuid": uuid,
            "name": name,
            "url": url,
            "url_resolved": url,
            "clickcount": clicks,
            "hls": 0,
            // SR-002.F9:fixture 須帶支援清單內的 codec,否則被格式過濾剔除
            // (過濾本身由 sr_002_f9_* 測試覆蓋)。
            "codec": "MP3",
        }))
        .unwrap()
    }

    /// Station with explicit codec/hls (SR-002.F9 tests).
    fn st_codec(uuid: &str, name: &str, codec: Option<&str>, hls: i64, clicks: i64) -> SearchStation {
        serde_json::from_value(serde_json::json!({
            "stationuuid": uuid,
            "name": name,
            "url": format!("http://{uuid}/"),
            "url_resolved": format!("http://{uuid}/"),
            "codec": codec,
            "clickcount": clicks,
            "hls": hls,
        }))
        .unwrap()
    }

    fn temp_path(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("myradio-sync-test-{}-{name}.sqlite", std::process::id()));
        cleanup_staging(&p);
        let _ = std::fs::remove_file(&p);
        p
    }

    /// A fetcher serving canned pages in order; the last page ends the sync.
    fn scripted(pages: Vec<Result<Vec<SearchStation>, String>>) -> impl FnMut(u32) -> Result<Vec<SearchStation>, String> {
        let mut pages = pages.into_iter();
        move |_offset| pages.next().unwrap_or_else(|| Ok(vec![]))
    }

    /// Seed the target with an "old" mirror so swaps are observable.
    fn seed_old_db(path: &Path) {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(RB_SCHEMA).unwrap();
        conn.execute(
            "INSERT INTO rb_stations (stationuuid, name, clickcount) VALUES ('old', 'OLD STATION', 1)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO rb_meta (key, value) VALUES ('synced_at', '1'), ('row_count', '1')",
            [],
        )
        .unwrap();
        drop(conn);
    }

    #[test]
    fn sync_builds_mirror_and_replaces_old_db() {
        let path = temp_path("swap");
        seed_old_db(&path);

        let pages = vec![
            Ok(vec![station("a", "Alpha", "http://a/", 30), station("b", "Beta", "http://b/", 20)]),
            Ok(vec![station("c", "Gamma", "http://c/", 10)]),
            Ok(vec![]), // end
        ];
        let mut ticks = 0;
        let summary = sync(&path, 1_700_000_000, scripted(pages), |_| ticks += 1).unwrap();

        assert_eq!(summary.rows, 3);
        assert_eq!(summary.synced_at, 1_700_000_000);
        assert_eq!(ticks, 3); // one progress tick per page incl. the empty one

        let info = localdb::info(&path).unwrap();
        assert_eq!(info.row_count, 3);
        assert_eq!(info.synced_at, 1_700_000_000);

        let conn = localdb::open_read(&path).unwrap();
        let list = localdb::search(
            &conn,
            &SearchParams { name: "alp".into(), limit: 10, ..Default::default() },
        )
        .unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].url_resolved.as_deref(), Some("http://a/"));
        // The old database content is gone (atomic replace).
        let stale: i64 = conn
            .query_row("SELECT COUNT(*) FROM rb_stations WHERE stationuuid = 'old'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stale, 0);
        assert!(!staging_path(&path).exists());
    }

    #[test]
    fn failed_sync_keeps_previous_db_and_cleans_staging() {
        let path = temp_path("fail");
        seed_old_db(&path);

        let pages = vec![
            Ok(vec![station("a", "Alpha", "http://a/", 30)]),
            Err("de1.api.radio-browser.info: HTTP 500".to_string()),
        ];
        let err = sync(&path, 1_700_000_000, scripted(pages), |_| {}).unwrap_err();
        assert!(err.contains("HTTP 500"), "error should carry the mirror detail: {err}");

        // Old mirror still intact and readable.
        let info = localdb::info(&path).unwrap();
        assert_eq!(info.synced_at, 1);
        let conn = localdb::open_read(&path).unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM rb_stations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        assert!(!staging_path(&path).exists(), "staging must be cleaned up");
    }

    #[test]
    fn duplicate_uuids_across_pages_are_updated_not_duplicated() {
        let path = temp_path("dedupe");
        let pages = vec![
            Ok(vec![station("a", "Alpha v1", "http://a/old", 30), station("b", "Beta", "http://b/", 20)]),
            Ok(vec![station("a", "Alpha v2", "http://a/new", 31)]), // same uuid, newer data
            Ok(vec![]),
        ];
        let summary = sync(&path, 100, scripted(pages), |_| {}).unwrap();
        assert_eq!(summary.rows, 2);

        let conn = localdb::open_read(&path).unwrap();
        let url: String = conn
            .query_row("SELECT url_resolved FROM rb_stations WHERE stationuuid = 'a'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(url, "http://a/new");
    }

    #[test]
    fn empty_result_still_produces_a_valid_mirror() {
        let path = temp_path("empty");
        let summary = sync(&path, 5, scripted(vec![Ok(vec![])]), |_| {}).unwrap();
        assert_eq!(summary.rows, 0);
        assert!(localdb::info(&path).is_some());
    }

    /// SR-002.F9:同步寫入時過濾不支援格式 — 非 HLS 且 codec 不在白名單
    /// (FLV、UNKNOWN、遺失)的車站不入庫;hls=1 一律保留(AU-008 容器,
    /// codec 欄位不可靠 — UNKNOWN 含 BBC Radio 4 等可播電台)。
    #[test]
    fn sr_002_f9_sync_skips_unsupported_codecs() {
        let path = temp_path("codec-filter");
        let pages = vec![
            Ok(vec![
                st_codec("mp3", "MP3 One", Some("MP3"), 0, 70),
                st_codec("flv", "FLV One", Some("FLV"), 0, 60),
                st_codec("unk", "Unknown One", Some("UNKNOWN"), 0, 50),
                st_codec("unk-hls", "Unknown HLS", Some("UNKNOWN"), 1, 40),
                st_codec("aac-h264", "AAC With Video", Some("AAC,H.264"), 1, 30),
                st_codec("nocodec", "No Codec", None, 0, 20),
                st_codec("flac", "FLAC One", Some("flac"), 0, 10),
            ]),
            Ok(vec![]),
        ];
        let summary = sync(&path, 100, scripted(pages), |_| {}).unwrap();

        // 保留:mp3、unk-hls、aac-h264、flac(大小寫不敏感);剔除:flv、unk、nocodec。
        assert_eq!(summary.rows, 4, "只有可播格式入庫");
        assert_eq!(summary.skipped, 3, "剔除數須計入摘要");

        let conn = localdb::open_read(&path).unwrap();
        let stored: i64 = conn
            .query_row("SELECT COUNT(*) FROM rb_stations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stored, 4, "資料庫實體不得含不支援格式");
        let list = localdb::search(
            &conn,
            &SearchParams { name: String::new(), limit: 50, ..Default::default() },
        )
        .unwrap();
        let mut found: Vec<&str> = list.iter().map(|s| s.name.as_str()).collect();
        found.sort_unstable();
        assert_eq!(found, vec!["AAC With Video", "FLAC One", "MP3 One", "Unknown HLS"]);
        std::fs::remove_file(&path).ok();
    }

    /// Live end-to-end (network): sync the real database and search the
    /// local mirror. Run with: cargo test -p myradio -- --ignored
    #[test]
    #[ignore = "needs network"]
    fn live_sync_then_local_search() {
        let path = temp_path("live");
        let summary = sync_default(&path, |p| tracing::info!(rows = p.rows, "sync progress")).expect("live sync failed");
        assert!(summary.rows > 1_000, "expected a full-ish mirror, got {}", summary.rows);

        let conn = localdb::open_read(&path).unwrap();
        let list = localdb::search(
            &conn,
            &SearchParams { name: "jazz".into(), limit: 10, ..Default::default() },
        )
        .unwrap();
        assert!(!list.is_empty(), "expected jazz stations in the local mirror");
        assert!(list.iter().all(|s| !s.stationuuid.is_empty()));
        tracing::info!(first = %list[0].name, results = list.len(), "local search after live sync ok");
        std::fs::remove_file(&path).ok();
    }
}
