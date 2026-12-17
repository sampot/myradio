//! Global hotkeys (FR-10 / T2.10): play/pause, volume ±, next/prev —
//! working while the window is hidden or other apps are in the foreground.
//!
//! Registration failures (key already taken by the OS or another app) are
//! logged and surfaced as a status message; the app never crashes (FR-10).

use std::str::FromStr;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::controls::AppControls;

/// Handles global hotkeys. Owns the manager (dropping unregisters).
pub struct HotkeyManager {
    _manager: GlobalHotKeyManager,
}

impl HotkeyManager {
    /// Register the default bindings. Returns None (with a warning) when the
    /// platform hotkey system is unavailable; partial registration keeps the
    /// keys that did register.
    pub fn new(controls: AppControls) -> Option<HotkeyManager> {
        let bindings: Vec<(String, HotKey)> = ACTIONS
            .iter()
            .map(|(a, _)| (a.to_string(), default_hotkey(a).expect("ACTIONS 皆有預設")))
            .collect();
        Self::new_with_bindings(controls, bindings).map(|(m, _)| m)
    }

    /// Register a custom binding set (SY-002.F4). Returns the manager plus
    /// the labels of actions whose registration failed (taken by OS/other
    /// app — F3 提示、F4 由呼叫端保留舊值). Empty bindings (capture mode
    /// temporarily unregisters everything) is fine. None only when the
    /// platform hotkey system itself is unavailable.
    pub fn new_with_bindings(
        controls: AppControls,
        bindings: Vec<(String, HotKey)>,
    ) -> Option<(HotkeyManager, Vec<String>)> {
        let manager = match GlobalHotKeyManager::new() {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!(error = %e, "global hotkeys unavailable");
                return None;
            }
        };

        enum Action { Toggle, VolUp, VolDown, Next, Prev }
        // (hotkey id, action) pairs — mapping by registration order would
        // shift actions when an earlier key fails to register.
        let mut registered_actions: Vec<(u32, Action)> = Vec::new();
        let mut failed: Vec<String> = Vec::new();
        for (action, hk) in &bindings {
            let act = match action.as_str() {
                "toggle" => Action::Toggle,
                "vol_up" => Action::VolUp,
                "vol_down" => Action::VolDown,
                "next" => Action::Next,
                "prev" => Action::Prev,
                _ => continue,
            };
            match manager.register(*hk) {
                Ok(()) => registered_actions.push((hk.id(), act)),
                Err(e) => {
                    let label = ACTIONS
                        .iter()
                        .find(|(a, _)| a == action)
                        .map_or_else(|| action.clone(), |(_, l)| l.to_string());
                    tracing::warn!(action, error = %e, "hotkey registration failed (taken?)");
                    failed.push(label);
                }
            }
        }
        if registered_actions.is_empty() && !bindings.is_empty() {
            tracing::warn!("no global hotkeys registered");
        }

        // Event handler runs on the hotkey library's thread.
        GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| {
            if ev.state != HotKeyState::Pressed {
                return;
            }
            let Some((_, action)) = registered_actions.iter().find(|(id, _)| *id == ev.id) else {
                return;
            };
            match action {
                Action::Toggle => controls.toggle_play(),
                Action::VolUp => controls.volume_step(5),
                Action::VolDown => controls.volume_step(-5),
                Action::Next => controls.next(),
                Action::Prev => controls.prev(),
            }
        }));

        Some((HotkeyManager { _manager: manager }, failed))
    }

    /// Human-readable summary for the status area (FR-10: 失敗僅提示).
    pub fn summary() -> &'static str {
        "全域快捷鍵已停用(可能被其他程式佔用)"
    }
}

// =====================================================================
// 自訂快捷鍵(SY-002.F4/F5)
// =====================================================================

/// 可自訂的五個動作(key, label)。
pub const ACTIONS: [(&str, &str); 5] = [
    ("toggle", "播放/暫停"),
    ("vol_up", "音量+"),
    ("vol_down", "音量-"),
    ("next", "下一台"),
    ("prev", "上一台"),
];

/// 平台預設修飾鍵:macOS ⌘⌥、其他 Ctrl+Alt。
#[cfg(target_os = "macos")]
pub fn platform_mods() -> Modifiers {
    Modifiers::META | Modifiers::ALT
}
#[cfg(not(target_os = "macos"))]
pub fn platform_mods() -> Modifiers {
    Modifiers::CONTROL | Modifiers::ALT
}

/// 各動作的預設按鍵。`P` 而非 `Space`:Cmd+Alt+Space 與 macOS 系統/
/// 輸入法常用快捷衝突(2026-12 觀察,SPEC §6.6 註)。
fn default_code(action: &str) -> Option<Code> {
    Some(match action {
        "toggle" => Code::KeyP,
        "vol_up" => Code::ArrowUp,
        "vol_down" => Code::ArrowDown,
        "next" => Code::ArrowRight,
        "prev" => Code::ArrowLeft,
        _ => return None,
    })
}

/// 動作的預設綁定(平台修飾鍵 + 預設按鍵)。
pub fn default_hotkey(action: &str) -> Option<HotKey> {
    default_code(action).map(|k| HotKey::new(Some(platform_mods()), k))
}

/// 解析並驗證綁定字串:可解析且至少含一個修飾鍵(SY-002.F4);否則 None。
pub fn parse_binding(s: &str) -> Option<HotKey> {
    let hk = HotKey::from_str(s).ok()?;
    let base = Modifiers::SHIFT | Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
    (hk.mods & base != Modifiers::empty()).then_some(hk)
}

/// 解析有效綁定:custom 覆蓋預設,每動作一筆(action, label, hotkey)。
pub fn resolve_bindings(custom: &std::collections::BTreeMap<String, String>) -> Vec<(String, String, HotKey)> {
    ACTIONS
        .iter()
        .map(|(key, label)| {
            let hk = custom
                .get(*key)
                .and_then(|s| parse_binding(s))
                .or_else(|| default_hotkey(key))
                .expect("ACTIONS 皆有預設");
            ((*key).to_string(), (*label).to_string(), hk)
        })
        .collect()
}

/// egui::Key → global-hotkey Code(快捷鍵常用子集;未映射 → None)。
pub fn egui_key_to_code(key: egui::Key) -> Option<Code> {
    use egui::Key;
    Some(match key {
        Key::A => Code::KeyA,
        Key::B => Code::KeyB,
        Key::C => Code::KeyC,
        Key::D => Code::KeyD,
        Key::E => Code::KeyE,
        Key::F => Code::KeyF,
        Key::G => Code::KeyG,
        Key::H => Code::KeyH,
        Key::I => Code::KeyI,
        Key::J => Code::KeyJ,
        Key::K => Code::KeyK,
        Key::L => Code::KeyL,
        Key::M => Code::KeyM,
        Key::N => Code::KeyN,
        Key::O => Code::KeyO,
        Key::P => Code::KeyP,
        Key::Q => Code::KeyQ,
        Key::R => Code::KeyR,
        Key::S => Code::KeyS,
        Key::T => Code::KeyT,
        Key::U => Code::KeyU,
        Key::V => Code::KeyV,
        Key::W => Code::KeyW,
        Key::X => Code::KeyX,
        Key::Y => Code::KeyY,
        Key::Z => Code::KeyZ,
        Key::Num0 => Code::Digit0,
        Key::Num1 => Code::Digit1,
        Key::Num2 => Code::Digit2,
        Key::Num3 => Code::Digit3,
        Key::Num4 => Code::Digit4,
        Key::Num5 => Code::Digit5,
        Key::Num6 => Code::Digit6,
        Key::Num7 => Code::Digit7,
        Key::Num8 => Code::Digit8,
        Key::Num9 => Code::Digit9,
        Key::ArrowUp => Code::ArrowUp,
        Key::ArrowDown => Code::ArrowDown,
        Key::ArrowLeft => Code::ArrowLeft,
        Key::ArrowRight => Code::ArrowRight,
        Key::Space => Code::Space,
        Key::Enter => Code::Enter,
        // US 佈局 "+" 與 "=" 同鍵(keyboard_types 無 Plus 變體)。
        Key::Plus | Key::Equals => Code::Equal,
        Key::Minus => Code::Minus,
        Key::Comma => Code::Comma,
        Key::Period => Code::Period,
        Key::Slash => Code::Slash,
        Key::Backslash => Code::Backslash,
        Key::Semicolon => Code::Semicolon,
        Key::Quote => Code::Quote,
        Key::Backtick => Code::Backquote,
        Key::OpenBracket => Code::BracketLeft,
        Key::CloseBracket => Code::BracketRight,
        Key::F1 => Code::F1,
        Key::F2 => Code::F2,
        Key::F3 => Code::F3,
        Key::F4 => Code::F4,
        Key::F5 => Code::F5,
        Key::F6 => Code::F6,
        Key::F7 => Code::F7,
        Key::F8 => Code::F8,
        Key::F9 => Code::F9,
        Key::F10 => Code::F10,
        Key::F11 => Code::F11,
        Key::F12 => Code::F12,
        _ => return None,
    })
}

/// egui::Modifiers → global-hotkey Modifiers(mac_cmd 僅 macOS 計 META)。
pub fn egui_mods_to_modifiers(m: egui::Modifiers) -> Modifiers {
    let mut mods = Modifiers::empty();
    if m.shift {
        mods |= Modifiers::SHIFT;
    }
    if m.ctrl {
        mods |= Modifiers::CONTROL;
    }
    if m.alt {
        mods |= Modifiers::ALT;
    }
    #[cfg(target_os = "macos")]
    if m.mac_cmd {
        mods |= Modifiers::META;
    }
    mods
}

/// 擷取重綁用:取第一個有效按鍵事件(pressed 且非 repeat)。
pub fn extract_key_press(events: &[egui::Event]) -> Option<(egui::Key, egui::Modifiers)> {
    for ev in events {
        if let egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } = ev
        {
            return Some((*key, *modifiers));
        }
    }
    None
}

/// 擷取結果的錯誤。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureError {
    /// 按鍵不在支援子集。
    UnsupportedKey,
    /// 缺少修飾鍵(SY-002.F4)。
    NoModifiers,
}

/// 按鍵+修飾鍵 → HotKey(映射 + 至少一個修飾鍵驗證)。
pub fn binding_from_capture(key: egui::Key, mods: egui::Modifiers) -> Result<HotKey, CaptureError> {
    let Some(code) = egui_key_to_code(key) else {
        return Err(CaptureError::UnsupportedKey);
    };
    let gmods = egui_mods_to_modifiers(mods);
    if gmods == Modifiers::empty() {
        return Err(CaptureError::NoModifiers);
    }
    Ok(HotKey::new(Some(gmods), code))
}

// spec: SY-002.F4/F5(綁定解析/預設解析/按鍵映射/擷取)
#[cfg(test)]
mod tests {
    use super::*;

    // spec: SY-002.F4(綁定解析:可解析 + 至少一個修飾鍵)
    #[test]
    fn parse_binding_requires_modifier() {
        assert!(parse_binding("ctrl+alt+j").is_some());
        assert!(parse_binding("Meta+Alt+P").is_some(), "修飾鍵大小寫皆可");
        assert!(parse_binding("up").is_none(), "無修飾鍵 → 無效");
        assert!(parse_binding("ctrl+boguskey").is_none());
        assert!(parse_binding("").is_none());
    }

    // spec: SY-002.F5(未設定 = 預設;自訂覆蓋對應動作)
    #[test]
    fn resolve_bindings_custom_overrides_default() {
        let defaults = resolve_bindings(&std::collections::BTreeMap::new());
        assert_eq!(defaults.len(), 5);
        assert_eq!(defaults[0].0, "toggle");
        assert_eq!(defaults[0].1, "播放/暫停");
        assert_eq!(defaults[0].2.key, Code::KeyP);
        assert_eq!(defaults[0].2.mods, platform_mods());

        let mut custom = std::collections::BTreeMap::new();
        custom.insert("toggle".to_string(), "control+alt+j".to_string());
        custom.insert("next".to_string(), "up".to_string()); // 無效 → 回落預設
        let r = resolve_bindings(&custom);
        assert_eq!(r[0].2.key, Code::KeyJ);
        assert_eq!(r[3].2.key, Code::ArrowRight, "無效自訂回落預設");
    }

    // spec: SY-002.F4(egui 按鍵/修飾鍵映射)
    #[test]
    fn egui_key_mapping() {
        assert_eq!(egui_key_to_code(egui::Key::P), Some(Code::KeyP));
        assert_eq!(egui_key_to_code(egui::Key::ArrowUp), Some(Code::ArrowUp));
        assert_eq!(egui_key_to_code(egui::Key::Num3), Some(Code::Digit3));
        assert_eq!(egui_key_to_code(egui::Key::Space), Some(Code::Space));
        assert_eq!(egui_key_to_code(egui::Key::Copy), None, "未映射 → None");
    }

    #[test]
    fn egui_mods_mapping() {
        let m = egui::Modifiers {
            ctrl: true,
            alt: true,
            ..Default::default()
        };
        let mods = egui_mods_to_modifiers(m);
        assert!(mods.contains(Modifiers::CONTROL | Modifiers::ALT));
        let m2 = egui::Modifiers {
            mac_cmd: true,
            ..Default::default()
        };
        #[cfg(target_os = "macos")]
        assert!(egui_mods_to_modifiers(m2).contains(Modifiers::META));
        #[cfg(not(target_os = "macos"))]
        assert_eq!(egui_mods_to_modifiers(m2), Modifiers::empty());
    }

    // spec: SY-002.F4(擷取:取第一個有效按鍵事件)
    #[test]
    fn extract_key_press_picks_first_valid() {
        use egui::{Event, Key, Modifiers};
        let ctrl = Modifiers {
            ctrl: true,
            ..Default::default()
        };
        let evs = vec![
            Event::Key {
                key: Key::Escape,
                pressed: false,
                repeat: false,
                modifiers: Modifiers::default(),
                physical_key: None,
            }, // release 忽略
            Event::Key {
                key: Key::J,
                pressed: true,
                repeat: true,
                modifiers: ctrl,
                physical_key: None,
            }, // repeat 忽略
            Event::Key {
                key: Key::J,
                pressed: true,
                repeat: false,
                modifiers: ctrl,
                physical_key: None,
            },
        ];
        let (k, m) = extract_key_press(&evs).expect("應找到按鍵");
        assert_eq!(k, Key::J);
        assert!(m.ctrl);
        assert!(extract_key_press(&[Event::Text("x".into())]).is_none());
    }

    // spec: SY-002.F4(擷取驗證:未映射鍵/無修飾鍵 → 錯誤)
    #[test]
    fn binding_from_capture_validation() {
        let mods = egui::Modifiers {
            ctrl: true,
            ..Default::default()
        };
        assert!(binding_from_capture(egui::Key::J, mods).is_ok());
        assert_eq!(
            binding_from_capture(egui::Key::Copy, mods),
            Err(CaptureError::UnsupportedKey)
        );
        assert_eq!(
            binding_from_capture(egui::Key::J, egui::Modifiers::default()),
            Err(CaptureError::NoModifiers)
        );
    }
}