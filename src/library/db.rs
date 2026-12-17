//! SQLite connection, schema migrations and corruption recovery (T1.4).
//!
//! Schema follows SPEC §5.5. Migrations are versioned with `PRAGMA
//! user_version`; corruption triggers a backup-and-rebuild (FR-11).

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};

use crate::library::normalize::normalize_url;

/// Current schema version. Bump when adding a migration below.
pub const SCHEMA_VERSION: i64 = 2;

pub(crate) const SCHEMA_V1: &str = r#"
CREATE TABLE stations (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    rb_uuid       TEXT UNIQUE,
    name          TEXT NOT NULL,
    url           TEXT NOT NULL,
    url_resolved  TEXT,
    homepage      TEXT,
    favicon       TEXT,
    tags          TEXT,
    country       TEXT,
    countrycode   TEXT,
    language      TEXT,
    codec         TEXT,
    bitrate       INTEGER,
    is_hls        INTEGER NOT NULL DEFAULT 0,
    is_favorite   INTEGER NOT NULL DEFAULT 0,
    sort_order    INTEGER NOT NULL DEFAULT 0,
    play_count    INTEGER NOT NULL DEFAULT 0,
    last_played_at TEXT,
    created_at    TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at    TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE UNIQUE INDEX idx_stations_url ON stations(url);

CREATE TABLE play_history (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    station_id   INTEGER REFERENCES stations(id) ON DELETE SET NULL,
    station_name TEXT NOT NULL,
    started_at   TEXT NOT NULL,
    ended_at     TEXT
);
CREATE INDEX idx_history_started ON play_history(started_at);
"#;

/// Open (and migrate) the database at `path`, recovering from corruption by
/// moving the bad file aside and creating a fresh one.
///
/// Returns `(repo-connection, rebuilt_flag)`; `rebuilt` is true when the old
/// file could not be opened and was backed up (UI should notify the user).
pub fn open(path: &Path) -> rusqlite::Result<(Connection, bool)> {
    let mut rebuilt = false;

    if path.exists() && !is_healthy(path)? {
        let backup = corrupt_backup_path(path);
        tracing::error!(path = %path.display(), backup = %backup.display(), "database corrupt; rebuilding");
        std::fs::rename(path, &backup).ok();
        // Drop stale WAL/SHM sidecars so the fresh database starts clean.
        for suffix in ["-wal", "-shm"] {
            let mut side = path.as_os_str().to_os_string();
            side.push(suffix);
            std::fs::remove_file(PathBuf::from(side)).ok();
        }
        rebuilt = true;
    }

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
    migrate(&conn)?;
    Ok((conn, rebuilt))
}

/// `PRAGMA integrity_check` — cheap enough for a station library.
fn is_healthy(path: &Path) -> rusqlite::Result<bool> {
    let Ok(conn) = Connection::open(path) else { return Ok(false) };
    let Ok(row) = conn.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)) else {
        return Ok(false);
    };
    Ok(row == "ok")
}

fn corrupt_backup_path(path: &Path) -> PathBuf {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".corrupt-{ts}"));
    PathBuf::from(name)
}

/// Apply all migrations newer than `PRAGMA user_version`.
pub(crate) fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 1 {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(SCHEMA_V1)?;
        tx.execute_batch("PRAGMA user_version = 1")?;
        tx.commit()?;
        tracing::info!("schema migrated to v1");
    }
    let v2: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if v2 < 2 {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch("ALTER TABLE stations ADD COLUMN url_normalized TEXT")?;
        // 回填:正規化鍵由 Rust 端計算(規則見 library::normalize,LI-003.F3)。
        let mut stmt = tx.prepare("SELECT id, url FROM stations")?;
        let rows: Vec<(i64, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, rusqlite::Error>>()?;
        drop(stmt);
        for (id, url) in &rows {
            tx.execute(
                "UPDATE stations SET url_normalized = ?1 WHERE id = ?2",
                params![normalize_url(url), id],
            )?;
        }
        // 放寬 LI-001.F3:原始 url UNIQUE → 正規化鍵 UNIQUE(舊索引移除;
        // 正規化鍵唯一已蘊含原始 url 唯一)。
        tx.execute_batch("DROP INDEX IF EXISTS idx_stations_url")?;
        match tx.execute_batch(
            "CREATE UNIQUE INDEX idx_stations_url_normalized ON stations(url_normalized)",
        ) {
            Ok(()) => {}
            Err(e) => {
                // 舊庫正規化後有重複:不破壞資料,降級為非唯一索引;
                // 新重複由應用層檢查(repo::find_duplicate)守。
                tracing::warn!(error = %e, "normalized URL duplicates in legacy data; unique index downgraded");
                tx.execute_batch("CREATE INDEX idx_stations_url_normalized ON stations(url_normalized)")?;
            }
        }
        tx.execute_batch("PRAGMA user_version = 2")?;
        tx.commit()?;
        tracing::info!("schema migrated to v2");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("myradio-test-{}-{name}.db", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    #[test]
    fn open_creates_schema() {
        let path = temp_path("fresh");
        let (conn, rebuilt) = open(&path).unwrap();
        assert!(!rebuilt);
        let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        let n: i64 = conn
            .query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN ('stations','play_history')", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 2);
        drop(conn);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn corrupt_file_is_backed_up_and_rebuilt() {
        let path = temp_path("corrupt");
        std::fs::write(&path, b"this is not a sqlite database at all").unwrap();
        let (conn, rebuilt) = open(&path).unwrap();
        assert!(rebuilt);
        // Tables usable after rebuild.
        conn.execute("INSERT INTO stations(name, url) VALUES ('x', 'http://x')", []).unwrap();
        drop(conn);
        // A backup file must exist next to the (fresh) database.
        let prefix = path.file_name().unwrap().to_string_lossy().to_string();
        let has_backup = std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.starts_with(&prefix) && name.contains(".corrupt-")
            });
        assert!(has_backup, "corrupt backup file not found");
        // Cleanup: fresh db + any backups from this test.
        for e in std::fs::read_dir(std::env::temp_dir()).unwrap().filter_map(|e| e.ok()) {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(&prefix) {
                std::fs::remove_file(e.path()).ok();
                std::fs::remove_file(e.path().with_extension("db-wal")).ok();
                std::fs::remove_file(e.path().with_extension("db-shm")).ok();
            }
        }
    }

    #[test]
    fn migrate_is_idempotent() {
        let path = temp_path("idem");
        let (conn, _) = open(&path).unwrap();
        drop(conn);
        let (conn2, rebuilt) = open(&path).unwrap(); // second open: no re-migration
        assert!(!rebuilt);
        let v: i64 = conn2.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, SCHEMA_VERSION);
        drop(conn2);
        std::fs::remove_file(&path).ok();
    }

    /// 建一個 v1 舊庫(SCHEMA_V1、無 url_normalized 欄位)並塞資料。
    fn make_v1_db(path: &Path, rows: &[(&str, &str)]) {
        use rusqlite::params;
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(SCHEMA_V1).unwrap();
        conn.execute_batch("PRAGMA user_version = 1").unwrap();
        for (name, url) in rows {
            conn.execute("INSERT INTO stations(name, url) VALUES (?1, ?2)", params![name, url])
                .unwrap();
        }
        drop(conn);
    }

    // spec: LI-003.F3(migration v2:回填正規化鍵 + UNIQUE 索引)
    #[test]
    fn migrate_v2_backfills_normalized_keys() {
        let path = temp_path("v2backfill");
        make_v1_db(
            &path,
            &[("A", "https://A.Example:443/stream/"), ("B", "http://b.example:80/x")],
        );
        let (conn, _) = open(&path).unwrap();
        let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, 2);
        let na: String = conn
            .query_row("SELECT url_normalized FROM stations WHERE name = 'A'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(na, "https://a.example/stream");
        let nb: String = conn
            .query_row("SELECT url_normalized FROM stations WHERE name = 'B'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(nb, "http://b.example/x");
        // UNIQUE 索引生效:插入相同正規化鍵被拒。
        let dup = conn.execute(
            "INSERT INTO stations(name, url, url_normalized) VALUES ('C', 'https://x.example/y', 'https://a.example/stream')",
            [],
        );
        assert!(dup.is_err(), "unique index should reject normalized duplicate");
        drop(conn);
        std::fs::remove_file(&path).ok();
    }

    // spec: LI-003.F3(舊庫正規化後有重複:migration 不破壞資料,索引降級)
    #[test]
    fn migrate_v2_keeps_rows_on_normalized_collision() {
        let path = temp_path("v2collision");
        // 兩筆 v1 資料正規化後同鍵(大小寫/預設埠/尾斜線差異)。
        make_v1_db(
            &path,
            &[("A", "https://A.Example/stream/"), ("B", "https://a.example:443/stream")],
        );
        let (conn, _) = open(&path).unwrap();
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM stations", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 2, "migration must not drop rows");
        let d: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM stations WHERE url_normalized = 'https://a.example/stream'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(d, 2);
        // 降級為非唯一索引:第三筆同鍵可入(應用層檢查守新的重複)。
        conn.execute(
            "INSERT INTO stations(name, url, url_normalized) VALUES ('C', 'https://x.example/y', 'https://a.example/stream')",
            [],
        )
        .expect("downgraded index should allow insert");
        drop(conn);
        std::fs::remove_file(&path).ok();
    }
}