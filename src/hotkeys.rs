//! Global hotkeys (FR-10 / T2.10): play/pause, volume ±, next/prev —
//! working while the window is hidden or other apps are in the foreground.
//!
//! Registration failures (key already taken by the OS or another app) are
//! logged and surfaced as a status message; the app never crashes (FR-10).

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::controls::AppControls;

/// The five default bindings (SPEC §6.6). Platform modifier: ⌘ on macOS,
/// Ctrl elsewhere; Alt is common to all.
fn bindings() -> [(&'static str, HotKey); 5] {
    #[cfg(target_os = "macos")]
    let mods = Modifiers::META | Modifiers::ALT;
    #[cfg(not(target_os = "macos"))]
    let mods = Modifiers::CONTROL | Modifiers::ALT;

    [
        // `P` not `Space`: Cmd+Alt+Space collides with common macOS
        // system/input-method shortcuts (observed 2026-12, SPEC §6.6 note).
        ("播放/暫停", HotKey::new(Some(mods), Code::KeyP)),
        ("音量+", HotKey::new(Some(mods), Code::ArrowUp)),
        ("音量-", HotKey::new(Some(mods), Code::ArrowDown)),
        ("下一台", HotKey::new(Some(mods), Code::ArrowRight)),
        ("上一台", HotKey::new(Some(mods), Code::ArrowLeft)),
    ]
}

/// Handles global hotkeys. Owns the manager (dropping unregisters).
pub struct HotkeyManager {
    _manager: GlobalHotKeyManager,
}

impl HotkeyManager {
    /// Register the default bindings. Returns None (with a warning) when the
    /// platform hotkey system is unavailable; partial registration keeps the
    /// keys that did register.
    pub fn new(controls: AppControls) -> Option<HotkeyManager> {
        let manager = match GlobalHotKeyManager::new() {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!(error = %e, "global hotkeys unavailable");
                return None;
            }
        };

        let bindings = bindings();
        enum Action { Toggle, VolUp, VolDown, Next, Prev }
        // (hotkey id, action) pairs — mapping by registration order would
        // shift actions when an earlier key fails to register.
        let mut registered_actions: Vec<(u32, Action)> = Vec::new();
        for (i, (label, hk)) in bindings.iter().enumerate() {
            let action = match i {
                0 => Action::Toggle,
                1 => Action::VolUp,
                2 => Action::VolDown,
                3 => Action::Next,
                _ => Action::Prev,
            };
            match manager.register(*hk) {
                Ok(()) => registered_actions.push((hk.id(), action)),
                Err(e) => tracing::warn!(label, error = %e, "hotkey registration failed (taken?)"),
            }
        }
        if registered_actions.is_empty() {
            tracing::warn!("no global hotkeys registered");
            return None;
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

        Some(HotkeyManager { _manager: manager })
    }

    /// Human-readable summary for the status area (FR-10: 失敗僅提示).
    pub fn summary() -> &'static str {
        "全域快捷鍵已停用(可能被其他程式佔用)"
    }
}