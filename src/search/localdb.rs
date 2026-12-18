//! Local mirror of the Radio Browser station database (v0.2.0).
//!
//! One SQLite file (`radio-browser.db`, next to the library database) filled
//! by [`super::sync`]; searches run against it locally so the network is
//! only used for syncing — never per search.
//!
//! The file is replaced **atomically** at the end of a successful sync
//! (staging file + rename), so there are no in-place migrations and no
//! long-lived connections: readers open it per query, which also keeps the
//! rename race-free on all platforms.

use std::path::{Path, PathBuf};

use rusqlite::{params, params_from_iter, types::Value, Connection, OpenFlags};

use super::client::SearchParams;
use super::model::SearchStation;

/// Schema of the mirror database. Rebuilt wholesale by every sync, so no
/// `user_version` bookkeeping is needed.
pub const RB_SCHEMA: &str = r#"
CREATE TABLE rb_stations (
    stationuuid  TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    url          TEXT,
    url_resolved TEXT,
    homepage     TEXT,
    favicon      TEXT,
    tags         TEXT,
    country      TEXT,
    countrycode  TEXT,
    language     TEXT,
    codec        TEXT,
    bitrate      INTEGER,
    hls          INTEGER NOT NULL DEFAULT 0,
    lastcheckok  INTEGER,
    clickcount   INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_rb_clickcount ON rb_stations(clickcount DESC);
CREATE INDEX idx_rb_countrycode ON rb_stations(countrycode);

CREATE TABLE rb_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

const STATION_COLS: &str = "stationuuid, name, url, url_resolved, homepage, favicon, tags, \
     country, countrycode, language, codec, bitrate, hls, lastcheckok, clickcount";

/// `<app_dir>/radio-browser.db`
pub fn default_path() -> Option<PathBuf> {
    Some(crate::logging::app_dir()?.join("radio-browser.db"))
}

/// Current unix time in seconds.
pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Open the mirror for reading. A missing/corrupt file is an error — callers
/// treat that as "not synced" and fall back to the remote search.
pub fn open_read(path: &Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
}

/// What the last successful sync recorded (shown in the search panel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RbInfo {
    /// Unix seconds when the sync completed.
    pub synced_at: i64,
    /// Stations in the mirror.
    pub row_count: i64,
}

/// Sync meta of `path`; None when the file/tables are missing or unreadable
/// (= not synced yet or damaged — search then falls back to remote).
pub fn info(path: &Path) -> Option<RbInfo> {
    let conn = open_read(path).ok()?;
    let meta = |key: &str| -> Option<i64> {
        conn.query_row("SELECT value FROM rb_meta WHERE key = ?1", params![key], |r| r.get::<_, String>(0))
            .ok()
            .and_then(|v| v.parse().ok())
    };
    Some(RbInfo {
        synced_at: meta("synced_at")?,
        row_count: meta("row_count").unwrap_or(0),
    })
}

/// True when a (re)sync is due: never synced, or the last sync is at least
/// `max_age_secs` old.
pub fn needs_sync(path: &Path, now: i64, max_age_secs: i64) -> bool {
    match info(path) {
        None => true,
        Some(i) => now.saturating_sub(i.synced_at) >= max_age_secs,
    }
}

/// Search the local mirror. Mirrors the remote search semantics: broken
/// stations hidden (`hidebroken`), clickcount-desc, and a stable
/// name+uuid tie-breaker so paging never repeats or skips rows.
pub fn search(conn: &Connection, p: &SearchParams) -> rusqlite::Result<Vec<SearchStation>> {
    let mut sql = format!("SELECT {STATION_COLS} FROM rb_stations WHERE COALESCE(lastcheckok, 1) = 1");
    let mut args: Vec<String> = Vec::new();

    let name = p.name.trim();
    if !name.is_empty() {
        // Substring, case-insensitive for ASCII (SQLite LIKE default).
        sql.push_str(" AND name LIKE '%' || ? || '%' ESCAPE '\\'");
        args.push(like_escape(name));
    }
    if let Some(v) = trimmed(&p.country) {
        // The remote API accepts country name or ISO code — match either,
        // exactly (country names are a small closed set).
        sql.push_str(" AND (country = ? COLLATE NOCASE OR countrycode = ? COLLATE NOCASE)");
        args.push(v.to_string());
        args.push(v.to_string());
    }
    if let Some(v) = trimmed(&p.language) {
        // Substring: "chin" should find "chinese".
        sql.push_str(" AND language LIKE '%' || ? || '%' ESCAPE '\\'");
        args.push(like_escape(v));
    }
    if let Some(v) = trimmed(&p.tag) {
        // Exact tag match within the comma list (inner spaces ignored).
        sql.push_str(" AND (',' || REPLACE(tags, ' ', '') || ',') LIKE '%,' || ? || ',%' ESCAPE '\\'");
        args.push(like_escape(v));
    }
    if let Some(v) = trimmed(&p.codec) {
        sql.push_str(" AND codec = ? COLLATE NOCASE");
        args.push(v.to_string());
    }

    sql.push_str(" ORDER BY clickcount DESC, name ASC, stationuuid ASC LIMIT ? OFFSET ?");
    let mut vals: Vec<Value> = args.into_iter().map(Value::Text).collect();
    vals.push(Value::Integer(i64::from(p.limit.clamp(1, 100))));
    vals.push(Value::Integer(i64::from(p.offset)));

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(vals.iter()), row_to_station)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Escape LIKE metacharacters for use with `ESCAPE '\'`.
fn like_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in s.chars() {
        if matches!(c, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn trimmed(opt: &Option<String>) -> Option<&str> {
    opt.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

/// 國家選單選項(SR-001.F7):見 [`distinct_facet_values`]。
pub fn distinct_countries(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    distinct_facet_values(conn, "country")
}

/// 語言選單選項(SR-001.F7):見 [`distinct_facet_values`]。
pub fn distinct_languages(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    distinct_facet_values(conn, "language")
}

/// 選單選項:非空 DISTINCT 值,依站數遞減、同數按名稱遞增;僅 hidebroken
/// 語義內之車站(與 [`search`] 一致)。欄位名稱來自內部呼叫端(固定兩值),
/// 非使用者輸入。
fn distinct_facet_values(conn: &Connection, column: &'static str) -> rusqlite::Result<Vec<String>> {
    debug_assert!(matches!(column, "country" | "language"));
    let sql = format!(
        "SELECT {column} FROM rb_stations \
         WHERE COALESCE(lastcheckok, 1) = 1 AND {column} IS NOT NULL AND TRIM({column}) != '' \
         GROUP BY {column} ORDER BY COUNT(*) DESC, {column} ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

fn row_to_station(row: &rusqlite::Row) -> rusqlite::Result<SearchStation> {
    Ok(SearchStation {
        stationuuid: row.get("stationuuid")?,
        name: row.get("name")?,
        url: row.get("url")?,
        url_resolved: row.get("url_resolved")?,
        homepage: row.get("homepage")?,
        favicon: row.get("favicon")?,
        tags: row.get("tags")?,
        country: row.get("country")?,
        countrycode: row.get("countrycode")?,
        language: row.get("language")?,
        codec: row.get("codec")?,
        bitrate: row.get("bitrate")?,
        hls: row.get("hls")?,
        lastcheckok: row.get("lastcheckok")?,
        clickcount: row.get("clickcount")?,
    })
}

/// Unix seconds → "YYYY-MM-DD" (UTC calendar date; fine for a "last
/// synced" label).
pub fn format_date(unix_secs: i64) -> String {
    let (y, m, d) = civil_from_days(unix_secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1970-01-01 → (year, month, day). Howard Hinnant's
/// `civil_from_days` — avoids a date crate for one label.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("myradio-test-{}-{name}.sqlite", std::process::id()));
        for f in [&p, &p.with_extension("sqlite-wal"), &p.with_extension("sqlite-shm")] {
            let _ = std::fs::remove_file(f);
        }
        p
    }

    /// In-memory mirror with a small fixture set.
    fn fixture() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(RB_SCHEMA).unwrap();
        // uuid, name, country, code, language, tags, codec, bitrate, hls, lastcheckok, clickcount
        let rows = [
            ("u1", "Jazz FM", "United States", "US", "english", "jazz,smooth", "MP3", 128, 0, 1, 500),
            ("u2", "Classic Jazz 24", "Germany", "DE", "english", "jazz,classical", "AAC", 192, 0, 1, 900),
            ("u3", "Rock Radio", "Taiwan", "TW", "chinese", "rock", "MP3", 128, 0, 1, 700),
            ("u4", "Broken Jazz", "France", "FR", "french", "jazz", "MP3", 128, 0, 0, 800),
            ("u5", "Unknown Check", "Japan", "JP", "japanese", "citypop", "OGG", 256, 1, -1, 600),
        ];
        for (uuid, name, country, code, lang, tags, codec, bitrate, hls, check, clicks) in rows {
            conn.execute(
                "INSERT INTO rb_stations (stationuuid, name, url, url_resolved, country, countrycode, \
                 language, tags, codec, bitrate, hls, lastcheckok, clickcount) \
                 VALUES (?1, ?2, NULL, NULL, ?3, ?4, ?5, ?6, ?7, ?8, ?9, \
                 CASE WHEN ?10 < 0 THEN NULL ELSE ?10 END, ?11)",
                params![uuid, name, country, code, lang, tags, codec, bitrate, hls, check, clicks],
            )
            .unwrap();
        }
        conn
    }

    fn params(name: &str) -> SearchParams {
        SearchParams {
            name: name.into(),
            limit: 50,
            ..Default::default()
        }
    }

    fn names(list: &[SearchStation]) -> Vec<&str> {
        list.iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn empty_query_lists_all_by_clickcount() {
        let conn = fixture();
        let list = search(&conn, &params("")).unwrap();
        // u4 (broken) hidden; u5 has hls=1 but is still listed (UI labels it).
        assert_eq!(names(&list), vec!["Classic Jazz 24", "Rock Radio", "Unknown Check", "Jazz FM"]);
    }

    #[test]
    fn name_substring_is_case_insensitive() {
        let conn = fixture();
        assert_eq!(names(&search(&conn, &params("jazz")).unwrap()).len(), 2); // u1, u2 (u4 broken)
        assert_eq!(names(&search(&conn, &params("JAZZ")).unwrap()).len(), 2);
        assert_eq!(names(&search(&conn, &params("zzz")).unwrap()).len(), 0);
    }

    #[test]
    fn like_wildcards_in_query_are_literal() {
        let conn = fixture();
        conn.execute(
            "INSERT INTO rb_stations (stationuuid, name, clickcount) VALUES ('u6', '100% Radio', 10)",
            [],
        )
        .unwrap();
        // "%" must not match everything — only the literal-% name.
        let got = {
            let list = search(&conn, &params("%")).unwrap();
            names(&list).into_iter().map(str::to_string).collect::<Vec<_>>()
        };
        assert_eq!(got, vec!["100% Radio"]);
    }

    #[test]
    fn country_matches_name_or_code() {
        let conn = fixture();
        let mut p = params("");
        p.country = Some("taiwan".into());
        assert_eq!(names(&search(&conn, &p).unwrap()), vec!["Rock Radio"]);
        p.country = Some("TW".into());
        assert_eq!(names(&search(&conn, &p).unwrap()), vec!["Rock Radio"]);
        p.country = Some("  ".into());
        assert_eq!(search(&conn, &p).unwrap().len(), 4); // blank = no filter
    }

    #[test]
    fn language_is_substring() {
        let conn = fixture();
        let mut p = params("");
        p.language = Some("chin".into());
        assert_eq!(names(&search(&conn, &p).unwrap()), vec!["Rock Radio"]);
    }

    /// SR-001.F7:國家/語言選單選項 — 非空 DISTINCT 值、依站數遞減、同數按
    /// 名稱遞增;僅 hidebroken 語義內之車站(與搜尋一致,同 F6)。
    #[test]
    fn sr_001_f7_facet_options_frequency_ordered() {
        // spec: SR-001.F7
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(RB_SCHEMA).unwrap();
        // (country, language, lastcheckok)
        let rows: [(&str, &str, i64); 8] = [
            ("United States", "english", 1),
            ("United States", "english", 1),
            ("Germany", "german", 1),
            ("Taiwan", "chinese", 1),
            ("France", "french", 0),   // broken → 與搜尋同隱 → 不進選單
            ("", "spanish", 1),        // 空 country 不進國家選單;spanish 進語言選單
            ("Norway", "", 1),         // Norway 進國家選單;空 language 不進語言選單
            ("Japan", "japanese", -1), // NULL lastcheckok → COALESCE=1 → 進選單
        ];
        for (i, (country, lang, check)) in rows.into_iter().enumerate() {
            conn.execute(
                "INSERT INTO rb_stations (stationuuid, name, country, language, lastcheckok, clickcount) \
                 VALUES (?1, ?2, NULLIF(?3, ''), NULLIF(?4, ''), \
                 CASE WHEN ?5 < 0 THEN NULL ELSE ?5 END, 10)",
                params![format!("u{i}"), "X", country, lang, check],
            )
            .unwrap();
        }

        let countries = distinct_countries(&conn).unwrap();
        // US=2 最多;Germany/Japan/Norway/Taiwan 各 1 → 名稱遞增;
        // France 隱藏;空值剔除。
        assert_eq!(countries, vec!["United States", "Germany", "Japan", "Norway", "Taiwan"]);

        let languages = distinct_languages(&conn).unwrap();
        // english=2 最多;chinese/german/japanese/spanish 各 1 → 名稱遞增;
        // french(broken)、空值剔除。
        assert_eq!(languages, vec!["english", "chinese", "german", "japanese", "spanish"]);
    }

    #[test]
    fn tag_matches_whole_segment_only() {
        let conn = fixture();
        let mut p = params("");
        p.tag = Some("jazz".into());
        assert_eq!(names(&search(&conn, &p).unwrap()).len(), 2); // u1, u2 (u4 broken)
        p.tag = Some("jaz".into());
        assert_eq!(search(&conn, &p).unwrap().len(), 0); // not a whole tag
    }

    #[test]
    fn codec_is_case_insensitive_exact() {
        let conn = fixture();
        let mut p = params("");
        p.codec = Some("aac".into());
        assert_eq!(names(&search(&conn, &p).unwrap()), vec!["Classic Jazz 24"]);
    }

    #[test]
    fn broken_hidden_but_null_check_kept() {
        let conn = fixture();
        let all = search(&conn, &params("")).unwrap();
        assert!(all.iter().all(|s| s.name != "Broken Jazz"), "lastcheckok=0 hidden");
        assert!(all.iter().any(|s| s.name == "Unknown Check"), "NULL lastcheckok kept");
    }

    #[test]
    fn paging_is_stable_and_complete() {
        let conn = fixture();
        let mut p = params("");
        p.limit = 2;
        let page0 = search(&conn, &p).unwrap();
        p.offset = 2;
        let page1 = search(&conn, &p).unwrap();
        assert_eq!(page0.len(), 2);
        assert_eq!(page1.len(), 2);
        let mut all = names(&page0);
        all.extend(names(&page1));
        assert_eq!(all, vec!["Classic Jazz 24", "Rock Radio", "Unknown Check", "Jazz FM"]);
    }

    #[test]
    fn rows_carry_all_display_fields() {
        let conn = fixture();
        let list = search(&conn, &params("jazz")).unwrap();
        let s = list.iter().find(|s| s.name == "Jazz FM").unwrap();
        assert_eq!(s.stationuuid, "u1");
        assert_eq!(s.codec.as_deref(), Some("MP3"));
        assert_eq!(s.bitrate, Some(128));
        assert_eq!(s.clickcount, Some(500));
        assert!(!s.is_hls());
        // Import mapping still works from a local row.
        let n = s.to_new_station();
        assert_eq!(n.rb_uuid.as_deref(), Some("u1"));
        assert!(n.tags.as_deref().is_some_and(|t| t.contains("jazz")));
    }

    // --- info / needs_sync / format_date ---

    fn seeded_db(name: &str, synced_at: i64, row_count: i64) -> PathBuf {
        let path = temp_path(name);
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(RB_SCHEMA).unwrap();
        conn.execute(
            "INSERT INTO rb_meta (key, value) VALUES ('synced_at', ?1), ('row_count', ?2)",
            params![synced_at.to_string(), row_count.to_string()],
        )
        .unwrap();
        drop(conn);
        path
    }

    #[test]
    fn info_reads_meta() {
        let path = seeded_db("info", 1_700_000_000, 42_331);
        let info = info(&path).unwrap();
        assert_eq!(info.synced_at, 1_700_000_000);
        assert_eq!(info.row_count, 42_331);
    }

    #[test]
    fn missing_or_damaged_db_is_not_synced() {
        assert!(info(Path::new("/nonexistent/radio-browser.db")).is_none());
        let path = temp_path("garbage");
        std::fs::write(&path, b"not a database").unwrap();
        assert!(info(&path).is_none());
        assert!(needs_sync(&path, now_unix(), 7 * 86_400));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn needs_sync_respects_age() {
        let now = 1_700_000_000;
        let fresh = seeded_db("fresh", now - 86_400, 10); // 1 day old
        assert!(!needs_sync(&fresh, now, 7 * 86_400));
        let stale = seeded_db("stale", now - 8 * 86_400, 10); // 8 days old
        assert!(needs_sync(&stale, now, 7 * 86_400));
        let boundary = seeded_db("boundary", now - 7 * 86_400, 10); // exactly 7 days
        assert!(needs_sync(&boundary, now, 7 * 86_400));
        std::fs::remove_file(fresh).ok();
        std::fs::remove_file(stale).ok();
        std::fs::remove_file(boundary).ok();
    }

    #[test]
    fn format_date_known_values() {
        assert_eq!(format_date(0), "1970-01-01");
        assert_eq!(format_date(1_700_000_000), "2023-11-14");
        assert_eq!(format_date(1_765_680_000), "2025-12-14"); // check: Sun Dec 14 2025
        assert_eq!(format_date(-86_400), "1969-12-31"); // pre-epoch
    }
}
