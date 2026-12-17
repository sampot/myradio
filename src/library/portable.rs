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

use super::normalize::normalize_url;
use super::repo::{AddError, NewStation, Station, StationRepo};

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

/// 匯入衝突策略(LI-003.F2)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImportStrategy {
    #[default]
    SkipDuplicates,
    Overwrite,
}

/// 單筆驗證/寫入失敗(LI-003.F2:index 為 1-based)。
#[derive(Debug, Clone)]
pub struct ImportFailure {
    pub index: usize,
    pub name: String,
    pub reason: String,
}

/// 疑似重複(LI-003.F4;不阻擋入庫,僅列於摘要)。
#[derive(Debug, Clone)]
pub struct NearDup {
    /// 檔內位置(1-based)。
    pub index: usize,
    /// 檔內筆名稱。
    pub name: String,
    /// 與之疑似重複的既有筆名稱。
    pub existing_name: String,
    /// 疑似原因(同位址不同參數/同名)。
    pub reason: String,
}

/// 匯入結果摘要(LI-003.F2)。
#[derive(Debug, Clone, Default)]
pub struct ImportSummary {
    pub added: usize,
    pub skipped: usize,
    pub overwritten: usize,
    pub failed: Vec<ImportFailure>,
    /// 疑似重複清單(LI-003.F4)。
    pub near_dups: Vec<NearDup>,
}

#[derive(Debug)]
pub enum PortableError {
    Json(serde_json::Error),
    BadFormat(String),
    Db(rusqlite::Error),
}

impl std::fmt::Display for PortableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PortableError::Json(e) => write!(f, "JSON 解析失敗:{e}"),
            PortableError::BadFormat(m) => write!(f, "檔案格式不符:{m}"),
            PortableError::Db(e) => write!(f, "資料庫錯誤:{e}"),
        }
    }
}

impl std::error::Error for PortableError {}

/// 檔內一筆 → NewStation。
///
/// `existing` 為比對到的既有筆(覆蓋模式):
/// - rb_uuid:檔內缺漏時保留既有值(防禦性);
/// - url_resolved:URL 正規化後相同 → 保留;變更 → 清除(避免 stale);
/// - is_hls:沿用既有(檔格式不含此欄)。
fn new_station_from(st: &ExportStation, existing: Option<&Station>) -> NewStation {
    let url = st.url.trim().to_string();
    let url_resolved = existing.and_then(|e| {
        if normalize_url(&e.url) == normalize_url(&url) {
            e.url_resolved.clone()
        } else {
            None
        }
    });
    NewStation {
        rb_uuid: st
            .rb_uuid
            .clone()
            .or_else(|| existing.and_then(|e| e.rb_uuid.clone())),
        name: st.name.trim().to_string(),
        url,
        url_resolved,
        homepage: st.homepage.clone(),
        favicon: st.favicon.clone(),
        tags: st.tags.clone(),
        country: st.country.clone(),
        countrycode: st.countrycode.clone(),
        language: st.language.clone(),
        codec: st.codec.clone(),
        bitrate: st.bitrate,
        is_hls: existing.is_some_and(|e| e.is_hls),
    }
}

/// 摘要 → UI 顯示文字(LI-003.F2/F4)。
///
/// 主行「匯入完成:新增 N 筆、跳過重複 M 筆/覆蓋 O 筆、驗證失敗 K 筆」;
/// 失敗與疑似重複明細各最多列 3 筆,其餘以「另有 N 筆」帶過。
pub fn format_import_summary(s: &ImportSummary) -> String {
    let mut parts = vec![format!("新增 {} 筆", s.added)];
    if s.skipped > 0 {
        parts.push(format!("跳過重複 {} 筆", s.skipped));
    }
    if s.overwritten > 0 {
        parts.push(format!("覆蓋 {} 筆", s.overwritten));
    }
    if !s.failed.is_empty() {
        parts.push(format!("驗證失敗 {} 筆", s.failed.len()));
    }
    let mut out = format!("匯入完成:{}", parts.join("、"));
    for f in s.failed.iter().take(3) {
        out.push_str(&format!("\n第 {} 筆({}):{}", f.index, f.name, f.reason));
    }
    if s.failed.len() > 3 {
        out.push_str(&format!("\n…另有 {} 筆", s.failed.len() - 3));
    }
    if !s.near_dups.is_empty() {
        out.push_str(&format!("\n疑似重複 {} 筆:", s.near_dups.len()));
        for n in s.near_dups.iter().take(3) {
            out.push_str(&format!("\n「{}」≈「{}」({})", n.name, n.existing_name, n.reason));
        }
        if s.near_dups.len() > 3 {
            out.push_str(&format!("\n…另有 {} 筆", s.near_dups.len() - 3));
        }
    }
    out
}

/// URL 去掉 query/fragment 後的基準形式(LI-003.F4:host+path 比對)。
fn base_url(url: &str) -> String {
    let n = normalize_url(url);
    let end = n.find(['?', '#']).unwrap_or(n.len());
    n[..end].to_string()
}

/// 近重複偵測(LI-003.F4):同 host+path(query 異)或同名 → (既有筆名, 原因)。
/// 呼叫端保證正規化鍵不同(正重複已走跳過/覆蓋)。
fn find_near_dup<'a>(existing: &'a [Station], name: &str, url: &str) -> Option<(&'a str, &'static str)> {
    let base = base_url(url);
    existing
        .iter()
        .find(|s| base_url(&s.url) == base)
        .map(|s| (s.name.as_str(), "同位址、不同參數"))
        .or_else(|| {
            existing
                .iter()
                .find(|s| s.name.trim() == name)
                .map(|s| (s.name.as_str(), "名稱相同"))
        })
}

/// 匯入 JSON(LI-003.F2)。逐筆交易:驗證失敗不阻斷其餘、部分失敗不回滾。
pub fn import_from_string(
    repo: &StationRepo,
    json: &str,
    strategy: ImportStrategy,
) -> Result<ImportSummary, PortableError> {
    // 先以 Value 解析:逐筆錯誤要能定位與續跑,不能整檔一次性 deserialize。
    let v: serde_json::Value = serde_json::from_str(json).map_err(PortableError::Json)?;
    match v.get("version").and_then(serde_json::Value::as_u64) {
        Some(v) if v == EXPORT_VERSION as u64 => {}
        Some(other) => {
            return Err(PortableError::BadFormat(format!(
                "版本 {other},目前支援 {EXPORT_VERSION}"
            )));
        }
        None => return Err(PortableError::BadFormat("缺少 version 欄位".into())),
    }
    let stations = v
        .get("stations")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| PortableError::BadFormat("缺少或非法的 stations 陣列".into()))?;

    let mut summary = ImportSummary::default();
    // 近重複比對基準:彙入開始前的既有筆(檔內新筆互不比對,F4 範圍)。
    let existing_snapshot = repo.list().map_err(PortableError::Db)?;
    for (i, entry) in stations.iter().enumerate() {
        let idx = i + 1;
        let st: ExportStation = match serde_json::from_value(entry.clone()) {
            Ok(st) => st,
            Err(e) => {
                summary.failed.push(ImportFailure {
                    index: idx,
                    name: entry
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    reason: e.to_string(),
                });
                continue;
            }
        };
        let name = st.name.trim();
        let url = st.url.trim();
        if name.is_empty() || url.is_empty() {
            summary.failed.push(ImportFailure {
                index: idx,
                name: name.to_string(),
                reason: if name.is_empty() {
                    "name 必填且不可空白".into()
                } else {
                    "url 必填且不可空白".into()
                },
            });
            continue;
        }
        let existing = repo
            .find_match(&normalize_url(url), st.rb_uuid.as_deref())
            .map_err(PortableError::Db)?;
        match (&existing, strategy) {
            // 跳過模式:去重檢查(F3)命中 → 跳過。
            (Some(_), ImportStrategy::SkipDuplicates) => summary.skipped += 1,
            // 覆蓋模式:更新內容欄位;本地行為欄位(update 不寫那些欄)自然保留。
            (Some(ex), ImportStrategy::Overwrite) => {
                let new = new_station_from(&st, Some(ex));
                match repo.update(ex.id, &new) {
                    Ok(_) => summary.overwritten += 1,
                    Err(e) => summary
                        .failed
                        .push(ImportFailure { index: idx, name: name.to_string(), reason: e.to_string() }),
                }
            }
            (None, _) => {
                let new = new_station_from(&st, None);
                match repo.add(&new) {
                    Ok(s) => {
                        if let Err(e) = repo.import_restore_local(
                            s.id,
                            st.sort_order,
                            st.play_count,
                            st.last_played_at.as_deref(),
                        ) {
                            summary.failed.push(ImportFailure {
                                index: idx,
                                name: name.to_string(),
                                reason: e.to_string(),
                            });
                            continue;
                        }
                        if st.is_favorite {
                            if let Err(e) = repo.set_favorite(s.id, true) {
                                summary.failed.push(ImportFailure {
                                    index: idx,
                                    name: name.to_string(),
                                    reason: e.to_string(),
                                });
                                continue;
                            }
                        }
                        // 近重複提示(LI-003.F4;不阻擋,僅列清單)。
                        if let Some((existing_name, reason)) =
                            find_near_dup(&existing_snapshot, name, &new.url)
                        {
                            summary.near_dups.push(NearDup {
                                index: idx,
                                name: name.to_string(),
                                existing_name: existing_name.to_string(),
                                reason: reason.to_string(),
                            });
                        }
                        summary.added += 1;
                    }
                    // F3 完整規則命中(如 url_resolved 碰撞):視為重複跳過。
                    Err(AddError::DuplicateUrl(_)) => summary.skipped += 1,
                    Err(e) => summary
                        .failed
                        .push(ImportFailure { index: idx, name: name.to_string(), reason: e.to_string() }),
                }
            }
        }
    }
    Ok(summary)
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

    // --- 匯入(LI-003.F2)---

    use super::{import_from_string, ImportStrategy};
    use serde_json::json;

    fn station_json(name: serde_json::Value, url: serde_json::Value) -> serde_json::Value {
        json!({ "name": name, "url": url })
    }

    fn file_json(stations: Vec<serde_json::Value>) -> String {
        serde_json::to_string(&json!({
            "version": 1,
            "exported_at": "2026-12-17T00:00:00Z",
            "stations": stations,
        }))
        .unwrap()
    }

    #[test]
    fn import_skip_strategy_counts() {
        let repo = StationRepo::open_in_memory();
        let a = repo
            .add(&NewStation { name: "A".into(), url: "https://a.example/1".into(), ..Default::default() })
            .unwrap();
        repo.set_favorite(a.id, true).unwrap();

        // 檔:A(正規化重複)、B(新)、缺 name(驗證失敗)
        let bad = json!({ "url": "https://noname.example/x" });
        let file = file_json(vec![
            station_json(json!("A 別名"), json!("https://A.example:443/1/")),
            station_json(json!("B"), json!("https://b.example/2")),
            bad,
        ]);
        let s = import_from_string(&repo, &file, ImportStrategy::SkipDuplicates).unwrap();
        assert_eq!(s.added, 1);
        assert_eq!(s.skipped, 1);
        assert_eq!(s.overwritten, 0);
        assert_eq!(s.failed.len(), 1);
        assert_eq!(s.failed[0].index, 3); // 1-based
        assert!(!s.failed[0].reason.is_empty());
        // 既有 A 不受影響(最愛保留、名稱未改)
        let a2 = repo.get(a.id).unwrap().unwrap();
        assert!(a2.is_favorite);
        assert_eq!(a2.name, "A");
    }

    #[test]
    fn import_overwrite_updates_content_keeps_local() {
        let mut repo = StationRepo::open_in_memory();
        let mut a = NewStation {
            name: "A".into(),
            url: "https://a.example/1".into(),
            tags: Some("old".into()),
            codec: Some("MP3".into()),
            ..Default::default()
        };
        a.rb_uuid = Some("u1".into());
        let sa = repo.add(&a).unwrap();
        repo.set_favorite(sa.id, true).unwrap();
        repo.record_play_start(sa.id, "A").unwrap();

        // 檔:A 同鍵、內容更新(tags/codec/name);無本地欄位
        let file = file_json(vec![json!({
            "name": "A 新名稱",
            "url": "https://a.example:443/1/",
            "tags": "new",
            "codec": "AAC",
            "bitrate": 128,
            "rb_uuid": "u1",
        })]);
        let s = import_from_string(&repo, &file, ImportStrategy::Overwrite).unwrap();
        assert_eq!(s.overwritten, 1);
        assert_eq!(s.added, 0);
        let a2 = repo.get(sa.id).unwrap().unwrap();
        assert_eq!(a2.name, "A 新名稱");
        assert_eq!(a2.tags.as_deref(), Some("new"));
        assert_eq!(a2.codec.as_deref(), Some("AAC"));
        assert_eq!(a2.bitrate, Some(128));
        // 本地行為欄位保留
        assert!(a2.is_favorite);
        assert_eq!(a2.play_count, 1);
        assert!(a2.last_played_at.is_some());
    }

    #[test]
    fn import_overwrite_url_resolved_semantics() {
        let repo = StationRepo::open_in_memory();
        let mut a = NewStation {
            name: "A".into(),
            url: "https://a.example/1".into(),
            url_resolved: Some("https://cdn.example/1.mp3".into()),
            ..Default::default()
        };
        a.rb_uuid = Some("u1".into());
        repo.add(&a).unwrap();

        // URL 不變(正規化同鍵)→ url_resolved 保留
        let same = file_json(vec![json!({
            "name": "A2", "url": "https://a.example/1", "rb_uuid": "u1",
        })]);
        assert_eq!(import_from_string(&repo, &same, ImportStrategy::Overwrite).unwrap().overwritten, 1);
        let a2 = repo.list().unwrap().remove(0);
        assert_eq!(a2.url_resolved.as_deref(), Some("https://cdn.example/1.mp3"));

        // 經 rb_uuid 匹配但 URL _change → url_resolved 清除(避免 stale)
        let changed = file_json(vec![json!({
            "name": "A3", "url": "https://new.example/9", "rb_uuid": "u1",
        })]);
        assert_eq!(import_from_string(&repo, &changed, ImportStrategy::Overwrite).unwrap().overwritten, 1);
        let a3 = repo.list().unwrap().remove(0);
        assert_eq!(a3.url, "https://new.example/9");
        assert_eq!(a3.url_resolved, None);
    }

    #[test]
    fn import_overwrite_keeps_existing_uuid_when_file_lacks_it() {
        let repo = StationRepo::open_in_memory();
        let mut a = NewStation { name: "A".into(), url: "https://a.example/1".into(), ..Default::default() };
        a.rb_uuid = Some("u1".into());
        repo.add(&a).unwrap();
        // 檔內無 rb_uuid、URL 同鍵 → 覆蓋但保留既有 uuid(防禦性)
        let file = file_json(vec![json!({ "name": "A2", "url": "https://a.example/1" })]);
        assert_eq!(import_from_string(&repo, &file, ImportStrategy::Overwrite).unwrap().overwritten, 1);
        let a2 = repo.list().unwrap().remove(0);
        assert_eq!(a2.name, "A2");
        assert_eq!(a2.rb_uuid.as_deref(), Some("u1"));
    }

    #[test]
    fn import_new_station_restores_local_fields() {
        let repo = StationRepo::open_in_memory();
        let file = file_json(vec![json!({
            "name": "N", "url": "https://n.example/1",
            "is_favorite": true, "sort_order": 7,
            "play_count": 42, "last_played_at": "2026-12-01 10:00:00",
        })]);
        let s = import_from_string(&repo, &file, ImportStrategy::SkipDuplicates).unwrap();
        assert_eq!(s.added, 1);
        let n = repo.list().unwrap().remove(0);
        assert!(n.is_favorite);
        assert_eq!(n.sort_order, 7);
        assert_eq!(n.play_count, 42);
        assert_eq!(n.last_played_at.as_deref(), Some("2026-12-01 10:00:00"));
    }

    #[test]
    fn import_intra_file_duplicate() {
        let repo = StationRepo::open_in_memory();
        // 同檔兩筆正規化同鍵:第一筆入庫、第二筆跳過(Skip)
        let file = file_json(vec![
            station_json(json!("X"), json!("https://x.example/1")),
            station_json(json!("X2"), json!("https://x.example:443/1/")),
        ]);
        let s = import_from_string(&repo, &file, ImportStrategy::SkipDuplicates).unwrap();
        assert_eq!(s.added, 1);
        assert_eq!(s.skipped, 1);
        assert_eq!(repo.list().unwrap().len(), 1);
    }

    // spec: LI-003.N2(export→清空→import round-trip 等價)
    #[test]
    fn roundtrip_export_import_equivalence() {
        let mut repo = StationRepo::open_in_memory();
        let mut a = NewStation {
            name: "Round".into(),
            url: "https://round.example/live.mp3".into(),
            tags: Some("t1,t2".into()),
            codec: Some("MP3".into()),
            bitrate: Some(192),
            country: Some("XX".into()),
            ..Default::default()
        };
        a.rb_uuid = Some("rt-uuid".into());
        let sa = repo.add(&a).unwrap();
        repo.set_favorite(sa.id, true).unwrap();
        repo.record_play_start(sa.id, "Round").unwrap();
        repo.add(&NewStation {
            name: "Plain".into(),
            url: "https://plain.example/x".into(),
            ..Default::default()
        })
        .unwrap();
        let before = repo.list().unwrap();

        let json = export_to_string(&repo).unwrap();
        // 清空庫
        for s in &before {
            repo.delete(s.id).unwrap();
        }
        assert!(repo.list().unwrap().is_empty());

        let summary = import_from_string(&repo, &json, ImportStrategy::SkipDuplicates).unwrap();
        assert_eq!(summary.added, 2);
        assert_eq!(summary.failed.len(), 0);

        let after = repo.list().unwrap();
        assert_eq!(after.len(), 2);
        for (b, a) in before.iter().zip(after.iter()) {
            assert_eq!(b.name, a.name);
            assert_eq!(b.url, a.url);
            assert_eq!(b.is_favorite, a.is_favorite);
            assert_eq!(b.sort_order, a.sort_order);
            assert_eq!(b.play_count, a.play_count);
            assert_eq!(b.last_played_at.is_some(), a.last_played_at.is_some());
            assert_eq!(b.tags, a.tags);
            assert_eq!(b.rb_uuid, a.rb_uuid);
        }
    }

    #[test]
    fn import_rejects_bad_files() {
        let repo = StationRepo::open_in_memory();
        // 非 JSON
        assert!(import_from_string(&repo, "not json", ImportStrategy::SkipDuplicates).is_err());
        // 版本不符
        let v2 = serde_json::to_string(&json!({ "version": 999, "stations": [] })).unwrap();
        assert!(import_from_string(&repo, &v2, ImportStrategy::SkipDuplicates).is_err());
        // 缺 stations
        let no_st = serde_json::to_string(&json!({ "version": 1 })).unwrap();
        assert!(import_from_string(&repo, &no_st, ImportStrategy::SkipDuplicates).is_err());
        // 空 stations → 成功、零計數
        let empty = file_json(vec![]);
        let s = import_from_string(&repo, &empty, ImportStrategy::SkipDuplicates).unwrap();
        assert_eq!((s.added, s.skipped, s.overwritten, s.failed.len()), (0, 0, 0, 0));
    }

    #[test]
    fn import_validation_failure_does_not_block_rest() {
        let repo = StationRepo::open_in_memory();
        // 第一筆 url 型別錯(數字)、第二筆 name 空字串、第三筆正常
        let file = file_json(vec![
            json!({ "name": "Bad1", "url": 123 }),
            json!({ "name": "   ", "url": "https://blank.example/x" }),
            station_json(json!("Good"), json!("https://good.example/1")),
        ]);
        let s = import_from_string(&repo, &file, ImportStrategy::SkipDuplicates).unwrap();
        assert_eq!(s.added, 1);
        assert_eq!(s.failed.len(), 2);
        assert_eq!(s.failed[0].index, 1);
        assert_eq!(s.failed[1].index, 2);
        assert_eq!(repo.list().unwrap()[0].name, "Good");
    }

    // --- 近重複提示(LI-003.F4)---

    // spec: LI-003.F4(同 host+path、query 異 → 疑似重複清單,不阻擋入庫)
    #[test]
    fn import_near_dup_same_host_path_diff_query() {
        let repo = StationRepo::open_in_memory();
        repo.add(&NewStation {
            name: "既有台".into(),
            url: "https://x.example/live.mp3?token=abc".into(),
            ..Default::default()
        })
        .unwrap();
        // 檔內:同 host+path 但 query 不同 → 正規化鍵異 → 入庫 + 列疑似重複
        let file = file_json(vec![json!({
            "name": "新台",
            "url": "https://x.example/live.mp3?token=def",
        })]);
        let s = import_from_string(&repo, &file, ImportStrategy::SkipDuplicates).unwrap();
        assert_eq!(s.added, 1, "F4 不阻擋入庫");
        assert_eq!(s.near_dups.len(), 1);
        assert_eq!(s.near_dups[0].index, 1);
        assert_eq!(s.near_dups[0].name, "新台");
        assert_eq!(s.near_dups[0].existing_name, "既有台");
        assert!(!s.near_dups[0].reason.is_empty());
    }

    // spec: LI-003.F4(名稱相同、URL 完全不同 → 疑似重複清單)
    #[test]
    fn import_near_dup_same_name() {
        let repo = StationRepo::open_in_memory();
        repo.add(&NewStation {
            name: "同名台".into(),
            url: "https://one.example/1".into(),
            ..Default::default()
        })
        .unwrap();
        let file = file_json(vec![json!({
            "name": "同名台",
            "url": "https://two.example/2",
        })]);
        let s = import_from_string(&repo, &file, ImportStrategy::SkipDuplicates).unwrap();
        assert_eq!(s.added, 1);
        assert_eq!(s.near_dups.len(), 1);
        assert_eq!(s.near_dups[0].existing_name, "同名台");
    }

    // spec: LI-003.F4(正重複走跳過/覆蓋、不進疑似清單;無關筆不誤報)
    #[test]
    fn import_near_dup_not_flagged_for_exact_or_unrelated() {
        let repo = StationRepo::open_in_memory();
        repo.add(&NewStation {
            name: "A".into(),
            url: "https://a.example/1".into(),
            ..Default::default()
        })
        .unwrap();
        let file = file_json(vec![
            // 正規化同鍵 → 跳過(非疑似)
            station_json(json!("A2"), json!("https://A.example:443/1/")),
            // 無關筆 → 不進清單
            station_json(json!(" unrelated "), json!("https://unrelated.example/9")),
        ]);
        let s = import_from_string(&repo, &file, ImportStrategy::SkipDuplicates).unwrap();
        assert_eq!((s.added, s.skipped), (1, 1));
        assert_eq!(s.near_dups.len(), 0, "跳過與無關筆不應列疑似重複");
    }

    // --- 摘要格式化(UI 顯示用)— spec: LI-003.F2/F4 ---

    use super::format_import_summary;

    // spec: LI-003.F2(摘要:新增 N 筆、跳過重複 M 筆、驗證失敗 K 筆含原因)
    #[test]
    fn summary_format_basic_lines() {
        let s = ImportSummary {
            added: 2,
            skipped: 1,
            ..Default::default()
        };
        let out = format_import_summary(&s);
        assert!(out.contains("新增 2 筆"), "{out}");
        assert!(out.contains("跳過重複 1 筆"), "{out}");
        assert!(!out.contains("覆蓋"), "{out}");
        assert!(!out.contains("失敗"), "{out}");
    }

    #[test]
    fn summary_format_overwrite_wording() {
        let s = ImportSummary {
            added: 1,
            overwritten: 3,
            ..Default::default()
        };
        let out = format_import_summary(&s);
        assert!(out.contains("新增 1 筆"), "{out}");
        assert!(out.contains("覆蓋 3 筆"), "{out}");
        assert!(!out.contains("跳過"), "{out}");
    }

    #[test]
    fn summary_format_failures_with_reasons_and_truncation() {
        let s = ImportSummary {
            failed: (1..=5)
                .map(|i| ImportFailure {
                    index: i,
                    name: format!("bad{i}"),
                    reason: format!("原因{i}"),
                })
                .collect(),
            ..Default::default()
        };
        let out = format_import_summary(&s);
        assert!(out.contains("驗證失敗 5 筆"), "{out}");
        assert!(out.contains("第 1 筆"), "{out}");
        assert!(out.contains("原因1"), "{out}");
        // 明細最多 3 筆,其餘以「另有 N 筆」帶過
        assert!(!out.contains("第 4 筆"), "{out}");
        assert!(out.contains("另有 2 筆"), "{out}");
    }

    #[test]
    fn summary_format_near_dups() {
        let s = ImportSummary {
            added: 1,
            near_dups: vec![NearDup {
                index: 1,
                name: "新台".into(),
                existing_name: "既有台".into(),
                reason: "名稱相同".into(),
            }],
            ..Default::default()
        };
        let out = format_import_summary(&s);
        assert!(out.contains("疑似重複 1 筆"), "{out}");
        assert!(out.contains("新台"), "{out}");
        assert!(out.contains("既有台"), "{out}");
        assert!(out.contains("名稱相同"), "{out}");
    }

    #[test]
    fn summary_format_zero_counts() {
        let out = format_import_summary(&ImportSummary::default());
        assert!(out.contains("新增 0 筆"), "{out}");
    }
}
