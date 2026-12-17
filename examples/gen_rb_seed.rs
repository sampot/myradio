//! Generate the built-in seed database snapshot (v0.2.0).
//!
//! Run: `cargo run --example gen_rb_seed [count]`  (default: 20000)
//!
//! Fetches the top stations by clickcount from the Radio Browser API
//! (`hidebroken=true`), drops HLS entries (the app cannot play them; they
//! arrive with the first full sync) and entries without a resolved URL, and
//! writes `assets/rb_seed.json` — compiled into the binary via
//! `include_str!` and imported on first launch when no local mirror exists.
//!
//! Regenerate before each release so the seed stays reasonably fresh; the
//! app replaces it with the full database via background sync once the
//! snapshot ages past `rb_sync_days`.

use std::collections::HashSet;
use std::time::Duration;

use myradio::search::SearchStation;

const MIRROR: &str = "https://de1.api.radio-browser.info";
const PAGE: u32 = 5_000;
const DEFAULT_COUNT: usize = 20_000;

fn main() {
    let limit: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(DEFAULT_COUNT);

    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("MyRadio/", env!("CARGO_PKG_VERSION"), " (seed generator)"))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .expect("http client");

    let mut picked: Vec<SearchStation> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut offset: u32 = 0;
    while picked.len() < limit {
        let limit_s = PAGE.to_string();
        let offset_s = offset.to_string();
        let page: Vec<SearchStation> = client
            .get(format!("{MIRROR}/json/stations"))
            .query(&[
                ("hidebroken", "true"),
                ("order", "clickcount"),
                ("reverse", "true"),
                ("limit", limit_s.as_str()),
                ("offset", offset_s.as_str()),
            ])
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.json())
            .unwrap_or_else(|e| panic!("fetch offset={offset} from {MIRROR}: {e}"));
        if page.is_empty() {
            break;
        }
        for s in &page {
            if s.is_hls() {
                continue; // 不支援的格式不進初始資料(完整同步後仍會出現)
            }
            if !s.url_resolved.as_deref().is_some_and(|u| !u.trim().is_empty()) {
                continue; // 沒有可播 URL 的條目不進 seed
            }
            if !seen.insert(s.stationuuid.clone()) {
                continue;
            }
            picked.push(s.clone());
            if picked.len() >= limit {
                break;
            }
        }
        println!("offset={offset} → 已收錄 {} / {limit}", picked.len());
        offset += PAGE;
        if page.len() < PAGE as usize {
            break; // 資料庫到底了
        }
    }
    assert!(!picked.is_empty(), "API returned no usable stations");

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/rb_seed.json");
    let json = render(&picked);
    std::fs::write(&path, &json).expect("write assets/rb_seed.json");
    println!(
        "wrote {} — {} stations, {:.1} MB",
        path.display(),
        picked.len(),
        json.len() as f64 / 1e6
    );
}

/// Seed file shape (parsed by `search::seed`): metadata header + one
/// compact station object per line. Slim fields only — `homepage`/`favicon`
/// are never displayed, `url` is redundant next to `url_resolved`, and
/// `hls`/`lastcheckok` are written explicitly so the snapshot is
/// self-describing.
fn render(stations: &[SearchStation]) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let mut out = String::with_capacity(stations.len() * 360 + 1024);
    out.push_str("{\n");
    out.push_str(&format!("  \"generated_at\": {now},\n"));
    out.push_str("  \"source\": \"https://www.radio-browser.info — top stations by clickcount (non-HLS, hidebroken)\",\n");
    out.push_str(&format!("  \"count\": {},\n", stations.len()));
    out.push_str("  \"stations\": [\n");
    for (i, s) in stations.iter().enumerate() {
        out.push_str(&serde_json::to_string(&slim_row(s)).expect("serialize station"));
        if i + 1 < stations.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    out
}

fn slim_row(s: &SearchStation) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    m.insert("stationuuid".into(), s.stationuuid.clone().into());
    m.insert("name".into(), s.name.clone().into());
    if let Some(u) = &s.url_resolved {
        m.insert("url_resolved".into(), u.clone().into());
    }
    if let Some(t) = &s.tags {
        if !t.is_empty() {
            m.insert("tags".into(), t.clone().into());
        }
    }
    for (key, val) in [
        ("country", &s.country),
        ("countrycode", &s.countrycode),
        ("language", &s.language),
        ("codec", &s.codec),
    ] {
        if let Some(v) = val {
            if !v.is_empty() {
                m.insert(key.into(), v.clone().into());
            }
        }
    }
    if let Some(b) = s.bitrate {
        m.insert("bitrate".into(), b.into());
    }
    m.insert("hls".into(), s.hls.unwrap_or(0).into());
    m.insert("lastcheckok".into(), s.lastcheckok.unwrap_or(1).into());
    m.insert("clickcount".into(), s.clickcount.unwrap_or(0).into());
    serde_json::Value::Object(m)
}
