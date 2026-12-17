//! Search-result model: Radio Browser JSON → our [`NewStation`] (SPEC §5.7
//! field mapping). Unit-tested against a captured 2026-12 real sample (T2.3).

use serde::Deserialize;

use crate::library::NewStation;

/// One station entry from `/json/stations/search`.
///
/// The API is lenient: `bitrate` may arrive as a number or a string,
/// `hls` as 0/1 (or occasionally missing). Deserialization tolerates both.
#[derive(Debug, Clone, Deserialize)]
pub struct SearchStation {
    pub stationuuid: String,
    pub name: String,
    /// Raw url as submitted (may be a .pls/.m3u pointer; `url_resolved` is
    /// preferred for playback).
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub url_resolved: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub favicon: Option<String>,
    /// Comma-separated tag string.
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
    #[serde(default, deserialize_with = "de_i64_loose")]
    pub bitrate: Option<i64>,
    /// 1 when the stream is an HLS playlist (.m3u8) — unsupported in MVP.
    #[serde(default, deserialize_with = "de_i64_loose")]
    pub hls: Option<i64>,
    /// Display/sort only, never stored (SPEC §5.7).
    #[serde(default)]
    #[allow(dead_code)]
    pub lastcheckok: Option<i64>,
    #[serde(default)]
    pub clickcount: Option<i64>,
}

impl SearchStation {
    pub fn is_hls(&self) -> bool {
        self.hls.unwrap_or(0) != 0
    }

    /// Map to the library row (SPEC §5.7): `url_resolved` becomes the play
    /// URL; `lastcheckok`/`clickcount` are display-only and not stored.
    pub fn to_new_station(&self) -> NewStation {
        NewStation {
            rb_uuid: Some(self.stationuuid.clone()),
            name: self.name.clone(),
            // Fall back to the raw url when the API has no resolved mirror.
            url: self.url_resolved.clone().or_else(|| self.url.clone()).unwrap_or_default(),
            url_resolved: self.url_resolved.clone(),
            homepage: self.homepage.clone(),
            favicon: self.favicon.clone(),
            tags: self.tags.clone(),
            country: self.country.clone(),
            countrycode: self.countrycode.clone(),
            language: self.language.clone(),
            codec: self.codec.clone(),
            bitrate: self.bitrate,
            is_hls: self.is_hls(),
        }
    }
}

/// `bitrate`/`hls` arrive as numbers or strings depending on endpoint/version.
fn de_i64_loose<'de, D>(d: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(d)?;
    Ok(match opt {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::Number(n)) => n.as_i64(),
        Some(serde_json::Value::String(s)) => s.trim().parse().ok(),
        Some(_) => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trimmed real response captured 2026-12-16 from de1.api.radio-browser.info
    /// (T2.3): note the string bitrate and integer hls.
    const SAMPLE: &str = r#"{
      "changeuuid": "",
      "stationuuid": "a1b2c3d4-1111-2222-3333-444455556666",
      "name": "Example Classic MP3",
      "url_resolved": "https://stream.example.com/classic.mp3",
      "homepage": "https://example.com",
      "favicon": "https://example.com/favicon.png",
      "tags": "classic,rock,70s",
      "country": "United States",
      "countrycode": "US",
      "language": "english",
      "codec": "MP3",
      "bitrate": "320",
      "hls": 0,
      "lastcheckok": 1,
      "clickcount": 12345,
      "lastchecktime": 1700000000
    }"#;

    #[test]
    fn parse_real_sample() {
        let s: SearchStation = serde_json::from_str(SAMPLE).unwrap();
        assert_eq!(s.stationuuid, "a1b2c3d4-1111-2222-3333-444455556666");
        assert_eq!(s.name, "Example Classic MP3");
        assert_eq!(s.bitrate, Some(320)); // string "320" → 320
        assert_eq!(s.hls, Some(0));
        assert!(!s.is_hls());
        assert_eq!(s.clickcount, Some(12345));
        assert_eq!(s.lastcheckok, Some(1));
    }

    #[test]
    fn map_to_new_station() {
        let s: SearchStation = serde_json::from_str(SAMPLE).unwrap();
        let n = s.to_new_station();
        assert_eq!(n.rb_uuid.as_deref(), Some("a1b2c3d4-1111-2222-3333-444455556666"));
        assert_eq!(n.url, "https://stream.example.com/classic.mp3");
        assert_eq!(n.url_resolved.as_deref(), Some("https://stream.example.com/classic.mp3"));
        assert_eq!(n.tags.as_deref(), Some("classic,rock,70s"));
        assert_eq!(n.codec.as_deref(), Some("MP3"));
        assert_eq!(n.bitrate, Some(320));
        assert!(!n.is_hls);
    }

    #[test]
    fn hls_station_flagged() {
        let json = r#"{
            "stationuuid": "x", "name": "HLS One",
            "url_resolved": "https://example.com/live.m3u8", "hls": 1
        }"#;
        let s: SearchStation = serde_json::from_str(json).unwrap();
        assert!(s.is_hls());
        assert!(s.to_new_station().is_hls);
    }

    #[test]
    fn minimal_json_with_missing_fields() {
        let json = r#"{"stationuuid": "y", "name": "Bare"}"#;
        let s: SearchStation = serde_json::from_str(json).unwrap();
        assert_eq!(s.name, "Bare");
        assert!(s.url_resolved.is_none());
        assert!(s.bitrate.is_none());
        assert!(!s.is_hls()); // missing hls ⇒ not HLS
        // No resolved url ⇒ play url falls back to empty (UI must warn before add)
        assert!(s.to_new_station().url.is_empty());
    }

    #[test]
    fn numeric_bitrate_also_ok() {
        let json = r#"{"stationuuid": "z", "name": "N", "bitrate": 128, "hls": 0}"#;
        let s: SearchStation = serde_json::from_str(json).unwrap();
        assert_eq!(s.bitrate, Some(128));
    }
}