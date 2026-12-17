//! StationRepo: the typed API over the stations/play_history tables (T1.5).
//!
// Favorites/reorder/editor APIs are consumed by the Phase-4 UI (T1.15–T1.20);
// allow dead-code warnings until then.
#![allow(dead_code)]
//!
//! The connection lives on the UI thread (small data, local file); the audio
//! engine never touches SQLite — the UI passes plain [`StationRef`]-shaped
//! data to the engine via commands.

use rusqlite::{params, Connection, OptionalExtension};

use super::db;

/// A station row.
#[derive(Debug, Clone, PartialEq)]
pub struct Station {
    pub id: i64,
    pub rb_uuid: Option<String>,
    pub name: String,
    pub url: String,
    pub url_resolved: Option<String>,
    pub homepage: Option<String>,
    pub favicon: Option<String>,
    pub tags: Option<String>,
    pub country: Option<String>,
    pub countrycode: Option<String>,
    pub language: Option<String>,
    pub codec: Option<String>,
    pub bitrate: Option<i64>,
    pub is_hls: bool,
    pub is_favorite: bool,
    pub sort_order: i64,
    pub play_count: i64,
    pub last_played_at: Option<String>,
}

impl Station {
    /// The URL the audio engine should actually connect to.
    pub fn play_url(&self) -> &str {
        self.url_resolved.as_deref().filter(|s| !s.is_empty()).unwrap_or(&self.url)
    }

    /// 轉成 [NewStation](保留所有欄位)— 編輯器與 v0.1.1 串流自愈
    /// (替換播放 URL)使用。`play_count`/`sort_order` 等非編輯欄位除外。
    pub fn to_new_station(&self) -> NewStation {
        NewStation {
            rb_uuid: self.rb_uuid.clone(),
            name: self.name.clone(),
            url: self.url.clone(),
            url_resolved: self.url_resolved.clone(),
            homepage: self.homepage.clone(),
            favicon: self.favicon.clone(),
            tags: self.tags.clone(),
            country: self.country.clone(),
            countrycode: self.countrycode.clone(),
            language: self.language.clone(),
            codec: self.codec.clone(),
            bitrate: self.bitrate,
            is_hls: self.is_hls,
        }
    }
}

/// Input for add/update (UI editor + future search import).
#[derive(Debug, Clone, Default)]
pub struct NewStation {
    pub rb_uuid: Option<String>,
    pub name: String,
    pub url: String,
    pub url_resolved: Option<String>,
    pub homepage: Option<String>,
    pub favicon: Option<String>,
    pub tags: Option<String>,
    pub country: Option<String>,
    pub countrycode: Option<String>,
    pub language: Option<String>,
    pub codec: Option<String>,
    pub bitrate: Option<i64>,
    pub is_hls: bool,
}

#[derive(Debug)]
pub enum AddError {
    /// Another station already uses this URL (FR-01).
    DuplicateUrl(String),
    Db(rusqlite::Error),
}

impl PartialEq for AddError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (AddError::DuplicateUrl(a), AddError::DuplicateUrl(b)) => a == b,
            (AddError::Db(a), AddError::Db(b)) => a.to_string() == b.to_string(),
            _ => false,
        }
    }
}

impl std::fmt::Display for AddError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AddError::DuplicateUrl(u) => write!(f, "URL 已存在:{u}"),
            AddError::Db(e) => write!(f, "資料庫錯誤:{e}"),
        }
    }
}

impl From<rusqlite::Error> for AddError {
    fn from(e: rusqlite::Error) -> Self {
        AddError::Db(e)
    }
}

pub struct StationRepo {
    conn: Connection,
    /// True when the database file was corrupt and got rebuilt on open (FR-11).
    pub rebuilt: bool,
}

const STATION_COLS: &str = "id, rb_uuid, name, url, url_resolved, homepage, favicon, tags, \
     country, countrycode, language, codec, bitrate, is_hls, is_favorite, sort_order, \
     play_count, last_played_at";

fn row_to_station(row: &rusqlite::Row) -> rusqlite::Result<Station> {
    Ok(Station {
        id: row.get("id")?,
        rb_uuid: row.get("rb_uuid")?,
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
        is_hls: row.get::<_, i64>("is_hls")? != 0,
        is_favorite: row.get::<_, i64>("is_favorite")? != 0,
        sort_order: row.get("sort_order")?,
        play_count: row.get("play_count")?,
        last_played_at: row.get("last_played_at")?,
    })
}

impl StationRepo {
    /// Open `<app_dir>/myradio.db` (the standard location).
    pub fn open_default() -> rusqlite::Result<StationRepo> {
        let dir = crate::logging::app_dir().ok_or_else(|| {
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
                Some("no user data dir".into()),
            )
        })?;
        StationRepo::open(&dir.join("myradio.db"))
    }

    pub fn open(path: &std::path::Path) -> rusqlite::Result<StationRepo> {
        let (conn, rebuilt) = db::open(path)?;
        Ok(StationRepo { conn, rebuilt })
    }

    /// In-memory repo (tests; also the fallback when the database file is
    /// unusable — changes then live only for the session).
    pub fn open_in_memory() -> StationRepo {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(super::db::SCHEMA_V1).unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        StationRepo { conn, rebuilt: false }
    }

    // --- queries ---

    pub fn list(&self) -> rusqlite::Result<Vec<Station>> {
        self.query_all(&format!("SELECT {STATION_COLS} FROM stations ORDER BY sort_order, id"), &[])
    }

    pub fn list_favorites(&self) -> rusqlite::Result<Vec<Station>> {
        self.query_all(
            &format!("SELECT {STATION_COLS} FROM stations WHERE is_favorite = 1 ORDER BY sort_order, id"),
            &[],
        )
    }

    /// Recently played stations (FR-08): deduped by station, newest first.
    pub fn recent(&self, limit: usize) -> rusqlite::Result<Vec<Station>> {
        self.query_all(
            &format!(
                "SELECT {STATION_COLS} FROM stations \
                 WHERE id IN (SELECT station_id FROM play_history WHERE station_id IS NOT NULL) \
                 ORDER BY (SELECT MAX(started_at) FROM play_history h WHERE h.station_id = stations.id) DESC, \
                  (SELECT MAX(h.id) FROM play_history h WHERE h.station_id = stations.id) DESC \
                 LIMIT {limit}"
            ),
            &[],
        )
    }

    pub fn get(&self, id: i64) -> rusqlite::Result<Option<Station>> {
        self.conn
            .query_row(
                &format!("SELECT {STATION_COLS} FROM stations WHERE id = ?1"),
                params![id],
                row_to_station,
            )
            .optional()
    }

    /// Is this URL already in the library (by `url` or `url_resolved`)?
    /// True when a station with this Radio Browser uuid is already in the
    /// library (FR-07 dedupe, T2.4).
    pub fn exists_uuid(&self, uuid: &str) -> rusqlite::Result<bool> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM stations WHERE rb_uuid = ?1", [uuid], |r| r.get(0))?;
        Ok(n > 0)
    }

    pub fn url_exists(&self, url: &str, exclude_id: Option<i64>) -> rusqlite::Result<bool> {
        let sql = match exclude_id {
            Some(_) => "SELECT 1 FROM stations WHERE (url = ?1 OR url_resolved = ?1) AND id != ?2",
            None => "SELECT 1 FROM stations WHERE url = ?1 OR url_resolved = ?1",
        };
        let mut stmt = self.conn.prepare(sql)?;
        let found = match exclude_id {
            Some(ex) => stmt.exists(params![url, ex])?,
            None => stmt.exists(params![url])?,
        };
        Ok(found)
    }

    // --- mutations ---

    pub fn add(&self, new: &NewStation) -> Result<Station, AddError> {
        if self.url_exists(&new.url, None)? {
            return Err(AddError::DuplicateUrl(new.url.clone()));
        }
        // A station whose *resolved* mirror collides with an existing one is
        // a duplicate too (FR-01).
        if let Some(res) = &new.url_resolved {
            if self.url_exists(res, None)? {
                return Err(AddError::DuplicateUrl(new.url.clone()));
            }
        }
        let next_order: i64 =
            self.conn.query_row("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM stations", [], |r| r.get(0))?;
        self.conn.execute(
            "INSERT INTO stations (rb_uuid, name, url, url_resolved, homepage, favicon, tags, \
             country, countrycode, language, codec, bitrate, is_hls, sort_order) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                new.rb_uuid, new.name, new.url, new.url_resolved, new.homepage, new.favicon,
                new.tags, new.country, new.countrycode, new.language, new.codec, new.bitrate,
                new.is_hls as i64, next_order,
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        self.get(id)?.ok_or_else(|| AddError::Db(rusqlite::Error::QueryReturnedNoRows))
    }

    pub fn update(&self, id: i64, new: &NewStation) -> Result<Station, AddError> {
        if self.url_exists(&new.url, Some(id))? {
            return Err(AddError::DuplicateUrl(new.url.clone()));
        }
        self.conn.execute(
            "UPDATE stations SET rb_uuid = ?1, name = ?2, url = ?3, url_resolved = ?4, \
             homepage = ?5, favicon = ?6, tags = ?7, country = ?8, countrycode = ?9, \
             language = ?10, codec = ?11, bitrate = ?12, is_hls = ?13, updated_at = datetime('now') \
             WHERE id = ?14",
            params![
                new.rb_uuid, new.name, new.url, new.url_resolved, new.homepage, new.favicon,
                new.tags, new.country, new.countrycode, new.language, new.codec, new.bitrate,
                new.is_hls as i64, id,
            ],
        )?;
        self.get(id)?.ok_or_else(|| AddError::Db(rusqlite::Error::QueryReturnedNoRows))
    }

    pub fn delete(&self, id: i64) -> rusqlite::Result<()> {
        // play_history.station_id is ON DELETE SET NULL → history rows survive
        // with their redundant station_name (SPEC §5.5).
        self.conn.execute("DELETE FROM stations WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn set_favorite(&self, id: i64, fav: bool) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE stations SET is_favorite = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![fav as i64, id],
        )?;
        Ok(())
    }

    /// Persist a new manual order (drag & drop): `sort_order` = position.
    pub fn reorder(&mut self, ids_in_order: &[i64]) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        for (idx, id) in ids_in_order.iter().enumerate() {
            tx.execute("UPDATE stations SET sort_order = ?1 WHERE id = ?2", params![idx as i64, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    // --- play history (FR-02 / FR-08) ---

    /// Record the start of a listening session; returns the history row id.
    /// Also bumps play_count/last_played_at on the station.
    pub fn record_play_start(&mut self, station_id: i64, station_name: &str) -> rusqlite::Result<i64> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO play_history (station_id, station_name, started_at) VALUES (?1, ?2, datetime('now'))",
            params![station_id, station_name],
        )?;
        let hid = tx.last_insert_rowid();
        tx.execute(
            "UPDATE stations SET play_count = play_count + 1, last_played_at = datetime('now'), \
             updated_at = datetime('now') WHERE id = ?1",
            params![station_id],
        )?;
        tx.commit()?;
        Ok(hid)
    }

    pub fn record_play_end(&self, history_id: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE play_history SET ended_at = datetime('now') WHERE id = ?1 AND ended_at IS NULL",
            params![history_id],
        )?;
        Ok(())
    }

    /// Close any still-open history rows (app shutdown / unexpected stop).
    pub fn close_open_history(&self) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE play_history SET ended_at = datetime('now') WHERE ended_at IS NULL",
            [],
        )?;
        Ok(())
    }

    // --- helpers ---

    fn query_all(&self, sql: &str, params: &[&dyn rusqlite::ToSql]) -> rusqlite::Result<Vec<Station>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params, row_to_station)?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new(name: &str, url: &str) -> NewStation {
        NewStation { name: name.into(), url: url.into(), ..Default::default() }
    }

    #[test]
    fn crud_roundtrip() {
        let repo = StationRepo::open_in_memory();
        let s = repo.add(&new("KEXP", "https://kexp.example/live.mp3")).unwrap();
        assert!(s.id > 0);
        assert_eq!(s.name, "KEXP");
        assert!(!s.is_favorite);

        let mut upd = new("KEXP Renamed", "https://kexp.example/live.mp3");
        upd.codec = Some("MP3".into());
        upd.bitrate = Some(128);
        let s2 = repo.update(s.id, &upd).unwrap();
        assert_eq!(s2.name, "KEXP Renamed");
        assert_eq!(s2.codec.as_deref(), Some("MP3"));

        let got = repo.get(s.id).unwrap().unwrap();
        assert_eq!(got.name, "KEXP Renamed");

        repo.delete(s.id).unwrap();
        assert!(repo.get(s.id).unwrap().is_none());
    }

    #[test]
    fn duplicate_url_rejected() {
        let repo = StationRepo::open_in_memory();
        repo.add(&new("A", "https://same.example/x.mp3")).unwrap();
        let err = repo.add(&new("B", "https://same.example/x.mp3")).unwrap_err();
        assert_eq!(err, AddError::DuplicateUrl("https://same.example/x.mp3".into()));
        // Also caught against url_resolved of an existing row.
        let mut c = new("C", "https://c.example/x.aac");
        c.url_resolved = Some("https://same.example/x.mp3".into());
        assert!(matches!(repo.add(&c), Err(AddError::DuplicateUrl(_))));
        // Update to someone else's URL is also rejected; self-update is fine.
        let a = repo.list().unwrap().remove(0); // the same.example station
        repo.add(&new("B", "https://b.example/x")).unwrap();
        let b = repo.list().unwrap().into_iter().find(|s| s.name == "B").unwrap();
        let mut same = new("B2", "https://same.example/x.mp3");
        assert!(matches!(repo.update(b.id, &same), Err(AddError::DuplicateUrl(_))));
        same.name = "A".into();
        assert!(repo.update(a.id, &same).is_ok()); // A keeps its own URL
    }

    #[test]
    fn favorites_and_ordering() {
        let mut repo = StationRepo::open_in_memory();
        let a = repo.add(&new("A", "https://a.example/1")).unwrap();
        let b = repo.add(&new("B", "https://b.example/1")).unwrap();
        let c = repo.add(&new("C", "https://c.example/1")).unwrap();

        repo.set_favorite(b.id, true).unwrap();
        repo.set_favorite(c.id, true).unwrap();
        let favs = repo.list_favorites().unwrap();
        assert_eq!(favs.len(), 2);
        assert_eq!(favs[0].name, "B"); // sort_order preserved within favorites

        repo.reorder(&[c.id, a.id, b.id]).unwrap();
        let all = repo.list().unwrap();
        let names: Vec<_> = all.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["C", "A", "B"]);
        let favs = repo.list_favorites().unwrap();
        assert_eq!(favs[0].name, "C");
    }

    #[test]
    fn play_history_and_recent() {
        let mut repo = StationRepo::open_in_memory();
        let a = repo.add(&new("A", "https://a.example/1")).unwrap();
        let b = repo.add(&new("B", "https://b.example/1")).unwrap();

        let h1 = repo.record_play_start(a.id, "A").unwrap();
        repo.record_play_end(h1).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100)); // started_at has 1s granularity
        let h2 = repo.record_play_start(b.id, "B").unwrap();
        let _h3 = repo.record_play_start(a.id, "A").unwrap(); // A again → most recent

        let recent = repo.recent(20).unwrap();
        let names: Vec<_> = recent.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["A", "B"]); // deduped, newest first

        let a2 = repo.get(a.id).unwrap().unwrap();
        assert_eq!(a2.play_count, 2);
        assert!(a2.last_played_at.is_some());

        // Open rows get closed on shutdown.
        assert!(repo.close_open_history().is_ok());
        let open: i64 = repo
            .conn
            .query_row("SELECT count(*) FROM play_history WHERE ended_at IS NULL", [], |r| r.get(0))
            .unwrap();
        assert_eq!(open, 0);
        let _ = h2;
    }

    #[test]
    fn delete_keeps_history_with_name() {
        let mut repo = StationRepo::open_in_memory();
        let a = repo.add(&new("A", "https://a.example/1")).unwrap();
        let h = repo.record_play_start(a.id, "A").unwrap();
        repo.delete(a.id).unwrap();
        let name: String = repo
            .conn
            .query_row("SELECT station_name FROM play_history WHERE id = ?1", params![h], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "A");
        let sid: Option<i64> = repo
            .conn
            .query_row("SELECT station_id FROM play_history WHERE id = ?1", params![h], |r| r.get(0))
            .unwrap();
        assert_eq!(sid, None); // ON DELETE SET NULL
    }

    #[test]
    fn play_url_prefers_resolved() {
        let repo = StationRepo::open_in_memory();
        let mut n = new("RB", "https://redirect.example/x");
        n.url_resolved = Some("https://direct.example/x.aac".into());
        let s = repo.add(&n).unwrap();
        assert_eq!(s.play_url(), "https://direct.example/x.aac");
        let s2 = repo.add(&new("plain", "https://plain.example/x.mp3")).unwrap();
        assert_eq!(s2.play_url(), "https://plain.example/x.mp3");
    }
}