//! JSON configuration file (SPEC §5.6).
//!
//! Location: `<config_dir>/myradio/config.json`. On a corrupt/unreadable file
//! the old file is renamed to `config.json.bak` and defaults are used (FR-11:
//! rebuild, don't crash).

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Top-level configuration. All fields have defaults (serde `default`), so
/// older/partial files load cleanly as new fields appear.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// 0–100 (FR-03)
    pub volume: u8,
    pub muted: bool,
    /// "system" | "dark" | "light" (P1: manual switch)
    pub theme: String,
    /// 強調色 preset key(UI-004.F4;""=預設,不覆寫)
    pub accent_color: String,
    /// 自訂快捷鍵映射(SY-002.F5):action key → HotKey 字串;未設定 = 預設
    pub hotkeys: std::collections::BTreeMap<String, String>,
    /// e.g. "zh-Hant" (P1: i18n)
    pub language: String,
    /// "tray" | "quit" — what closing the window does (FR-09)
    pub close_behavior: String,
    /// Target buffer seconds for the audio engine (FR-05; clamped 2–60 on load)
    pub buffer_target_secs: u32,
    /// Station to offer as "last played" on startup (informational in M1)
    pub last_station_id: Option<i64>,
    /// 電台資料庫自動同步(v0.2.0):啟動時若尚未同步或已過期,背景更新本地鏡像
    pub rb_auto_sync: bool,
    /// 自動同步間隔(天;1–90,載入時 clamp)
    pub rb_sync_days: u32,
    /// 開機啟動(SY-011.F1;預設關。啟動時以系統實際登記為準對齊)
    pub autostart: bool,
    /// 面板模式(UI-009.F4):"full" | "mini"(小型播放器面板);預設 "full"
    pub panel_mode: String,
    pub window: WindowConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    pub width: u32,
    pub height: u32,
    /// Physical-position hints; None = let the WM place it.
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub maximized: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            volume: 80,
            muted: false,
            theme: "system".into(),
            accent_color: String::new(),
            hotkeys: std::collections::BTreeMap::new(),
            language: "zh-Hant".into(),
            close_behavior: "tray".into(),
            buffer_target_secs: 8,
            last_station_id: None,
            rb_auto_sync: true,
            rb_sync_days: 7,
            autostart: false,
            panel_mode: "full".into(),
            window: WindowConfig::default(),
        }
    }
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self { width: 900, height: 600, x: None, y: None, maximized: false }
    }
}

impl Config {
    /// `<config_dir>/myradio/config.json`
    pub fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("myradio").join("config.json"))
    }

    /// Load config; returns (config, was_rebuilt). Rebuild happens when the
    /// file exists but cannot be parsed (original kept as `.bak`).
    pub fn load() -> (Self, bool) {
        let defaults = Self::default();
        let Some(path) = Self::path() else {
            tracing::warn!("config: no config dir; using defaults");
            return (defaults, false);
        };
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (defaults, false),
            Err(e) => {
                tracing::warn!(error = %e, path = %path.display(), "config: unreadable; using defaults");
                return (defaults, false);
            }
        };
        match serde_json::from_str::<Config>(&text) {
            Ok(mut cfg) => {
                cfg.sanitize();
                (cfg, false)
            }
            Err(e) => {
                tracing::error!(error = %e, path = %path.display(), "config: corrupt; backing up and using defaults");
                let bak = with_suffix(&path, "bak");
                let _ = fs::rename(&path, &bak);
                (defaults, true)
            }
        }
    }

    /// Persist; returns Err on IO failure (logged by caller, non-fatal).
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::path() else {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no config dir"));
        };
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        // Write-then-rename so a crash mid-write can't corrupt the file.
        let tmp = with_suffix(&path, "tmp");
        let json = serde_json::to_string_pretty(self).expect("config always serializable");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    /// Clamp values that could have been tampered with in the file.
    fn sanitize(&mut self) {
        self.volume = self.volume.min(100);
        self.buffer_target_secs = self.buffer_target_secs.clamp(2, 60);
        self.rb_sync_days = self.rb_sync_days.clamp(1, 90);
        self.window.width = self.window.width.clamp(320, 8192);
        self.window.height = self.window.height.clamp(240, 8192);
        if !matches!(self.close_behavior.as_str(), "tray" | "quit") {
            self.close_behavior = "tray".into();
        }
        if !matches!(self.theme.as_str(), "system" | "dark" | "light") {
            self.theme = "system".into();
        }
        // 面板模式(UI-009.F4):未知值回落完整 UI。
        if !matches!(self.panel_mode.as_str(), "full" | "mini") {
            self.panel_mode = "full".into();
        }
        // 未知 accent 清空(回落預設;UI-004.F4)。
        if !crate::ui::theme::is_known_accent(&self.accent_color) {
            self.accent_color = String::new();
        }
        // 快捷鍵映射 sanitize(SY-002.F4/F5):未知動作與無效綁定移除。
        self.hotkeys.retain(|k, v| {
            crate::hotkeys::ACTIONS.iter().any(|(a, _)| a == k)
                && crate::hotkeys::parse_binding(v).is_some()
        });
    }
}

fn with_suffix(path: &std::path::Path, suffix: &str) -> PathBuf {
    let mut p = path.as_os_str().to_os_string();
    p.push(".");
    p.push(suffix);
    PathBuf::from(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let c = Config::default();
        assert_eq!(c.volume, 80);
        assert_eq!(c.buffer_target_secs, 8);
        assert_eq!(c.window.width, 900);
        assert_eq!(c.close_behavior, "tray");
    }

    #[test]
    fn partial_json_fills_defaults() {
        let c: Config = serde_json::from_str(r#"{"volume": 42}"#).unwrap();
        assert_eq!(c.volume, 42);
        assert!(!c.muted);
        assert_eq!(c.window.height, 600);
    }

    #[test]
    #[allow(clippy::field_reassign_with_default)]
    fn roundtrip() {
        let mut c = Config::default();
        c.volume = 33;
        c.muted = true;
        c.last_station_id = Some(7);
        c.window.x = Some(100);
        let json = serde_json::to_string(&c).unwrap();
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn sanitize_clamps() {
        let mut c: Config = serde_json::from_str(
            r#"{"volume": 255, "buffer_target_secs": 0, "close_behavior": "explode", "rb_sync_days": 9999, "window": {"width": 10}}"#,
        )
        .unwrap();
        c.sanitize();
        assert_eq!(c.volume, 100);
        assert_eq!(c.buffer_target_secs, 2);
        assert_eq!(c.rb_sync_days, 90);
        assert_eq!(c.close_behavior, "tray");
        assert_eq!(c.window.width, 320);
    }

    // spec: UI-004.F4(accent_color:預設空;未知 key 清空;已知保留)
    #[test]
    fn accent_color_default_and_sanitize() {
        assert_eq!(Config::default().accent_color, "");
        let mut unknown: Config = serde_json::from_str(r#"{"accent_color": "chartreuse"}"#).unwrap();
        unknown.sanitize();
        assert_eq!(unknown.accent_color, "", "未知 accent 應清空(回落預設)");
        let mut known: Config = serde_json::from_str(r#"{"accent_color": "blue"}"#).unwrap();
        known.sanitize();
        assert_eq!(known.accent_color, "blue");
    }

    // spec: SY-002.F4/F5(hotkeys 映射 sanitize:未知動作與無效綁定移除)
    #[test]
    fn hotkeys_sanitize_drops_invalid() {
        let mut c: Config = serde_json::from_str(
            r#"{"hotkeys": {
                "toggle": "ctrl+alt+j",
                "next": "up",
                "bogus_action": "ctrl+alt+k",
                "vol_up": "garbage!!"
            }}"#,
        )
        .unwrap();
        c.sanitize();
        assert_eq!(c.hotkeys.get("toggle").map(String::as_str), Some("ctrl+alt+j"));
        assert!(!c.hotkeys.contains_key("next"), "無修飾鍵 → 移除");
        assert!(!c.hotkeys.contains_key("bogus_action"), "未知動作 → 移除");
        assert!(!c.hotkeys.contains_key("vol_up"), "無法解析 → 移除");
    }

    // spec: UI-009.F4(面板模式持久化:預設 "full";非法值回落 "full";roundtrip 保留)
    #[test]
    fn ui_009_f4_panel_mode_defaults_and_sanitize() {
        assert_eq!(Config::default().panel_mode, "full");
        // 合法值保留 + roundtrip
        let mini: Config = serde_json::from_str(r#"{"panel_mode": "mini"}"#).unwrap();
        assert_eq!(mini.panel_mode, "mini");
        let json = serde_json::to_string(&mini).unwrap();
        let back: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(back.panel_mode, "mini");
        // 非法值 → sanitize 回落 "full"
        let mut bogus: Config = serde_json::from_str(r#"{"panel_mode": "huge"}"#).unwrap();
        bogus.sanitize();
        assert_eq!(bogus.panel_mode, "full");
    }

    #[test]
    fn corrupt_json_is_rejected_by_parser() {
        assert!(serde_json::from_str::<Config>("{{{not json").is_err());
    }
}