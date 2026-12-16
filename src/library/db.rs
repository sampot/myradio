//! SQLite connection, schema migrations and corruption recovery (T1.4).
//!
//! Schema follows SPEC §5.5. Migrations are versioned with `PRAGMA
//! user_version`; corruption triggers a backup-and-rebuild (FR-11).

use std::path::{Path, PathBuf};

use rusqlite::Connection;

/// Current schema version. Bump when adding a migration below.
pub const SCHEMA_VERSION: i64 = 1;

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
fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 1 {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(SCHEMA_V1)?;
        tx.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))?;
        tx.commit()?;
        tracing::info!("schema migrated to v{SCHEMA_VERSION}");
    }
    // Future: if version < 2 { ... }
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
}