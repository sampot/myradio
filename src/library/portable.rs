//! 電台清單 JSON 匯出/匯入(LI-003.F1/F2/F4)。
//!
//! 交換格式(schema version 1):
//! ```json
//! { "version": 1, "exported_at": "...Z", "stations": [ { "name": "...", ... } ] }
//! ```
//! 欄位照 LI-003.F1:name、url、homepage、favicon、tags、country、
//! countrycode、language、codec、bitrate、is_favorite、sort_order、
//! play_count、last_played_at、rb_uuid — 不含內部 id 與
//! created_at/updated_at(也不含 url_resolved/is_hls:播放時可再解析、
//! 匯入時沿用既有值)。

use serde::{Deserialize, Serialize};

use super::repo::{Station, StationRepo};

/// 匯出檔案 schema 版本(LI-003.F1)。
pub const EXPORT_VERSION: u32 = 1;

/// 一個電台的交換欄位(LI-003.F1 欄位清單,順序即序列化順序)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportStation {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub favicon: Option<String>,
    #[serde(default)]
    pub tags: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub countrycode: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default)]
    pub bitrate: Option<i64>,
    #[serde(default)]
    pub is_favorite: bool,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub play_count: i64,
    #[serde(default)]
    pub last_played_at: Option<String>,
    #[serde(default)]
    pub rb_uuid: Option<String>,
}

impl ExportStation {
    /// 庫內電台 → 交換欄位。
    pub fn from_station(s: &Station) -> Self {
        Self {
            name: s.name.clone(),
            url: s.url.clone(),
            homepage: s.homepage.clone(),
            favicon: s.favicon.clone(),
            tags: s.tags.clone(),
            country: s.country.clone(),
            countrycode: s.countrycode.clone(),
            language: s.language.clone(),
            codec: s.codec.clone(),
            bitrate: s.bitrate,
            is_favorite: s.is_favorite,
            sort_order: s.sort_order,
            play_count: s.play_count,
            last_played_at: s.last_played_at.clone(),
            rb_uuid: s.rb_uuid.clone(),
        }
    }
}

/// 匯出檔案外殼。
#[derive(Debug, Serialize, Deserialize)]
pub struct ExportFile {
    pub version: u32,
    pub exported_at: String,
    pub stations: Vec<ExportStation>,
}

/// epoch 秒 → RFC3339 UTC(如 `2024-01-01T00:00:00Z`)。
///
/// 不引入時間 crate:Howard Hinnant `civil_from_days` 算法(公曆),
/// 幾行搞定且無依賴。
pub fn epoch_to_rfc3339(epoch_secs: u64) -> String {
    let days = (epoch_secs / 86_400) as i64;
    let tod = epoch_secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60
    )
}

/// 天數(自 1970-01-01,可為負)→ 公曆 (年, 月, 日)。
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

/// 全部電台 → pretty JSON 字串(LI-003.F1)。
pub fn export_to_string(repo: &StationRepo) -> Result<String, Box<dyn std::error::Error>> {
    let stations = repo.list()?;
    let file = ExportFile {
        version: EXPORT_VERSION,
        exported_at: epoch_to_rfc3339(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        ),
        stations: stations.iter().map(ExportStation::from_station).collect(),
    };
    let mut s = serde_json::to_string_pretty(&file)?;
    s.push('\n');
    Ok(s)
}

// spec: LI-003.F1(匯出:schema/欄位齊全/排除內部欄位)
#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::NewStation;

    fn new(name: &str, url: &str) -> NewStation {
        NewStation { name: name.into(), url: url.into(), ..Default::default() }
    }

    // spec: LI-003.F1(epoch → RFC3339 UTC;已知錨點驗證)
    #[test]
    fn epoch_to_rfc3339_known_values() {
        assert_eq!(epoch_to_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(epoch_to_rfc3339(946_684_800), "2000-01-01T00:00:00Z");
        assert_eq!(epoch_to_rfc3339(951_782_400), "2000-02-29T00:00:00Z"); // 閏日錨點
        assert_eq!(epoch_to_rfc3339(1_704_067_200), "2024-01-01T00:00:00Z");
        assert_eq!(epoch_to_rfc3339(1_704_067_200 + 3661), "2024-01-01T01:01:01Z");
        // 閏日錨點:2024-02-29
        assert_eq!(epoch_to_rfc3339(1_709_164_800), "2024-02-29T00:00:00Z");
    }

    #[test]
    fn export_schema_and_field_set() {
        let mut repo = StationRepo::open_in_memory();
        let a = repo.add(&new("KEXP", "https://kexp.example/live.mp3")).unwrap();
        let mut full = new("完整台", "https://full.example/x.aac");
        full.rb_uuid = Some("uuid-full".into());
        full.homepage = Some("https://full.example".into());
        full.favicon = Some("https://full.example/f.png".into());
        full.tags = Some("talk,news".into());
        full.country = Some("US".into());
        full.countrycode = Some("US".into());
        full.language = Some("english".into());
        full.codec = Some("AAC".into());
        full.bitrate = Some(128);
        repo.add(&full).unwrap();
        repo.set_favorite(a.id, true).unwrap();
        repo.record_play_start(a.id, "KEXP").unwrap();

        let json = export_to_string(&repo).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert_eq!(v["version"], EXPORT_VERSION);
        assert!(v["exported_at"].as_str().is_some_and(|s| s.ends_with('Z')));
        let stations = v["stations"].as_array().expect("stations array");
        assert_eq!(stations.len(), 2);

        // F1 欄位清單齊全
        let s0 = &stations[0];
        for field in [
            "name", "url", "homepage", "favicon", "tags", "country", "countrycode", "language",
            "codec", "bitrate", "is_favorite", "sort_order", "play_count", "last_played_at",
            "rb_uuid",
        ] {
            assert!(s0.get(field).is_some(), "缺少欄位:{field}");
        }
        // 內部欄位不匯出
        for absent in ["id", "created_at", "updated_at", "url_resolved", "is_hls"] {
            assert!(s0.get(absent).is_none(), "不應匯出:{absent}");
        }
        // 值正確(含最愛/播放統計)
        assert_eq!(s0["name"], "KEXP");
        assert_eq!(s0["is_favorite"], true);
        assert_eq!(s0["play_count"], 1);
        assert!(s0["last_played_at"].as_str().is_some());
        let s1 = &stations[1];
        assert_eq!(s1["rb_uuid"], "uuid-full");
        assert_eq!(s1["bitrate"], 128);
        assert_eq!(s1["tags"], "talk,news");
    }

    #[test]
    fn export_empty_library_is_valid() {
        let repo = StationRepo::open_in_memory();
        let json = export_to_string(&repo).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["stations"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn export_to_string_compiles() {
        // compile guard:函式存在且回傳 Result<String, _>
        let repo = StationRepo::open_in_memory();
        let _r: Result<String, _> = export_to_string(&repo);
    }
}
