//! Built-in seed database (v0.2.0): the first-launch bootstrap.
//!
//! `assets/rb_seed.json` (regenerate: `cargo run --example gen_rb_seed`) is
//! compiled into the binary via [`SEED_JSON`] and imported into
//! `radio-browser.db` on the first launch when no mirror exists yet — so
//! search works offline immediately, without waiting for the full download.
//!
//! The seed is a snapshot (top stations by clickcount, non-HLS). Its
//! `generated_at` is stored as the mirror's `synced_at`, so once the
//! snapshot ages past `rb_sync_days` the regular background sync replaces
//! it with the full database automatically.

use std::path::Path;

use super::model::SearchStation;
use super::sync;

/// The compiled-in seed snapshot.
pub const SEED_JSON: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/rb_seed.json"));

/// Seed file shape (produced by `examples/gen_rb_seed.rs`).
#[derive(Debug, serde::Deserialize)]
pub struct SeedFile {
    /// Unix seconds when the snapshot was generated.
    pub generated_at: i64,
    /// Human-readable provenance (informational).
    #[serde(default)]
    pub source: String,
    /// The stations, clickcount order.
    pub stations: Vec<SearchStation>,
}

/// Import the built-in seed into `db_path` when no mirror exists yet.
///
/// `Ok(None)` = a database is already present (nothing to do). The import
/// runs through the same staging + atomic-rename machinery as a network
/// sync (the seed served in [`sync::PAGE_SIZE`] chunks), so a failure can
/// never leave a partial database behind.
pub fn import_if_missing(
    db_path: &Path,
    on_progress: impl FnMut(sync::SyncProgress),
) -> Result<Option<sync::SyncSummary>, String> {
    if db_path.exists() {
        return Ok(None);
    }
    import_snapshot(SEED_JSON, db_path, on_progress).map(Some)
}

/// Import an explicit seed snapshot (test seam; `import_if_missing` passes
/// the compiled-in one).
pub fn import_snapshot(
    seed_json: &str,
    db_path: &Path,
    on_progress: impl FnMut(sync::SyncProgress),
) -> Result<sync::SyncSummary, String> {
    let seed: SeedFile = serde_json::from_str(seed_json).map_err(|e| format!("初始資料解析失敗:{e}"))?;
    let stations = seed.stations;
    let generated_at = seed.generated_at;
    let summary = sync::sync(db_path, generated_at, move |offset| {
        let start = usize::try_from(offset).unwrap_or(usize::MAX);
        if start >= stations.len() {
            return Ok(Vec::new());
        }
        let end = (start + usize::try_from(sync::PAGE_SIZE).unwrap_or(usize::MAX)).min(stations.len());
        Ok(stations[start..end].to_vec())
    }, on_progress)?;
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::{SearchParams, localdb};

    /// Small fixture in the generator's format.
    /// (SR-002.F9:每列須帶支援清單內的 codec,否則被格式過濾剔除 —
    /// 過濾本身由 `sr_002_f9_seed_import_filters_unsupported` 覆蓋。)
    const FIXTURE: &str = r#"{
      "generated_at": 1700000000,
      "source": "test fixture",
      "count": 3,
      "stations": [
        {"stationuuid":"s1","name":"Seed One","url_resolved":"http://one/","codec":"MP3","clickcount":30,"hls":0,"lastcheckok":1},
        {"stationuuid":"s2","name":"Seed Two","url_resolved":"http://two/","tags":"rock","country":"Taiwan","countrycode":"TW","language":"chinese","codec":"MP3","bitrate":128,"clickcount":20,"hls":0,"lastcheckok":1},
        {"stationuuid":"s3","name":"Broken Seed","url_resolved":"http://three/","codec":"MP3","clickcount":10,"hls":0,"lastcheckok":0}
      ]
    }"#;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("myradio-seed-test-{}-{name}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    #[test]
    fn fixture_imports_and_is_searchable() {
        let path = temp_path("fixture");
        let mut ticks = 0;
        let summary = import_snapshot(FIXTURE, &path, |_| ticks += 1).unwrap();

        // generated_at becomes synced_at; the broken row stays in the db
        // but is hidden by search (hidebroken semantics).
        assert_eq!(summary.synced_at, 1_700_000_000);
        assert_eq!(summary.rows, 3);
        assert!(ticks >= 1);

        let info = localdb::info(&path).unwrap();
        assert_eq!(info.synced_at, 1_700_000_000);
        assert_eq!(info.row_count, 3);

        let conn = localdb::open_read(&path).unwrap();
        let list = localdb::search(
            &conn,
            &SearchParams { name: "seed".into(), limit: 10, ..Default::default() },
        )
        .unwrap();
        assert_eq!(list.len(), 2); // "Broken Seed" hidden (lastcheckok=0)

        let list = localdb::search(
            &conn,
            &SearchParams { country: Some("TW".into()), limit: 10, ..Default::default() },
        )
        .unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Seed Two");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn import_skips_when_database_exists() {
        let path = temp_path("exists");
        // Any pre-existing file counts as "already set up" — the regular
        // sync/corruption paths own it from here.
        std::fs::write(&path, b"").unwrap();
        let out = import_if_missing(&path, |_| {}).unwrap();
        assert!(out.is_none());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn corrupt_seed_json_is_rejected() {
        let path = temp_path("corrupt");
        let err = import_snapshot("{not json", &path, |_| {}).unwrap_err();
        assert!(err.contains("初始資料解析失敗"), "{err}");
        assert!(!path.exists(), "no database may be created on parse failure");
    }

    /// SR-002.F9:seed 匯入與同步共用同一過濾 — 非 HLS 且 codec 不在白名單
    /// 的車站不入庫;hls=1(UNKNOWN 等)一律保留。
    #[test]
    fn sr_002_f9_seed_import_filters_unsupported() {
        let fixture = r#"{
          "generated_at": 1700000000,
          "source": "test fixture",
          "count": 4,
          "stations": [
            {"stationuuid":"f1","name":"Good MP3","url_resolved":"http://one/","codec":"MP3","clickcount":30,"hls":0,"lastcheckok":1},
            {"stationuuid":"f2","name":"Bad FLV","url_resolved":"http://two/","codec":"FLV","clickcount":20,"hls":0,"lastcheckok":1},
            {"stationuuid":"f3","name":"Unknown HLS","url_resolved":"http://three/","codec":"UNKNOWN","clickcount":10,"hls":1,"lastcheckok":1},
            {"stationuuid":"f4","name":"No Codec","url_resolved":"http://four/","clickcount":5,"hls":0,"lastcheckok":1}
          ]
        }"#;
        let path = temp_path("codec-filter");
        let summary = import_snapshot(fixture, &path, |_| {}).unwrap();

        assert_eq!(summary.rows, 2, "只匯入可播格式(Good MP3 + Unknown HLS)");
        assert_eq!(summary.skipped, 2, "FLV 與無 codec 者剔除");

        let conn = localdb::open_read(&path).unwrap();
        let list = localdb::search(
            &conn,
            &SearchParams { name: String::new(), limit: 50, ..Default::default() },
        )
        .unwrap();
        let mut found: Vec<&str> = list.iter().map(|s| s.name.as_str()).collect();
        found.sort_unstable();
        assert_eq!(found, vec!["Good MP3", "Unknown HLS"]);
        std::fs::remove_file(&path).ok();
    }

    /// The committed snapshot must parse and import (guards the asset that
    /// `include_str!` bakes into the binary).
    #[test]
    fn committed_seed_imports() {
        let path = temp_path("real");
        let summary = import_snapshot(SEED_JSON, &path, |_| {}).unwrap();
        assert!(summary.rows >= 10_000, "seed looks truncated: {}", summary.rows);
        assert!(summary.synced_at > 1_700_000_000);

        let conn = localdb::open_read(&path).unwrap();
        let list = localdb::search(
            &conn,
            &SearchParams { name: "jazz".into(), limit: 10, ..Default::default() },
        )
        .unwrap();
        assert!(!list.is_empty(), "expected jazz stations in the built-in seed");
        std::fs::remove_file(&path).ok();
    }
}
