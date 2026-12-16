//! System tray (FR-09 / T2.8): three-state icon, menu, and a channel of
//! [`TrayAction`]s the UI polls each frame.
//!
//! The menu is rebuilt (and the icon recolored) only when the displayed
//! state actually changes. Menu clicks arrive via a global muda event
//! handler that wakes the egui loop, so actions are processed even while
//! the window is hidden.

use crossbeam_channel::{Receiver, bounded};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::audio::PlayerState;

/// Actions the UI must perform when a tray menu item is clicked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrayAction {
    TogglePlay,
    Next,
    Prev,
    ShowHideWindow,
    Quit,
}

// Stable menu-item ids.
const ID_NOW: &str = "now";
const ID_TOGGLE: &str = "toggle";
const ID_PREV: &str = "prev";
const ID_NEXT: &str = "next";
const ID_SHOW: &str = "show";
const ID_QUIT: &str = "quit";

pub struct TrayController {
    tray: TrayIcon,
    rx: Receiver<TrayAction>,
    /// Last (state-bucket, now-playing line) the tray was built for.
    last_bucket: u8,
    last_line: String,
}

impl TrayController {
    /// Create the tray icon (call on the main thread, e.g. from `App::new`).
    ///
    /// Returns None when the platform refuses (headless/CI): the app then
    /// runs window-only and logs the reason (FR-09 degradation).
    pub fn new(now_line: &str, ctx: &egui::Context) -> Option<TrayController> {
        let (tx, rx) = bounded::<TrayAction>(16);
        let menu = build_menu(now_line, false);
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon(icon_for(0))
            .with_tooltip("MyRadio")
            .build()
            .map_err(|e| {
                tracing::warn!(error = %e, "tray icon unavailable; running window-only");
                e
            })
            .ok()?;

        // Global handler: muda delivers menu clicks on its own thread;
        // forward to the UI channel and wake the egui loop.
        let ctx2 = ctx.clone();
        let handler: std::sync::Arc<dyn Fn(tray_icon::menu::MenuEvent) + Send + Sync + 'static> =
            std::sync::Arc::new(move |ev| {
                tracing::info!(id = %ev.id.0, "tray menu click");
                let action = match ev.id.0.as_str() {
                    ID_TOGGLE => Some(TrayAction::TogglePlay),
                    ID_PREV => Some(TrayAction::Prev),
                    ID_NEXT => Some(TrayAction::Next),
                    ID_SHOW => Some(TrayAction::ShowHideWindow),
                    ID_QUIT => Some(TrayAction::Quit),
                    _ => None, // ID_NOW is disabled; anything else is ignorable
                };
                if let Some(a) = action {
                    let _ = tx.send(a);
                    ctx2.request_repaint();
                }
            });
        let _ = MenuEvent::set_event_handler(Some(handler));

        let bucket = bucket_for_state(PlayerState::Stopped);
        Some(TrayController { tray, rx, last_bucket: bucket, last_line: now_line.to_string() })
    }

    /// Drain pending tray actions (call every frame / in `logic()`).
    pub fn poll(&self) -> Vec<TrayAction> {
        let mut out = Vec::new();
        while let Ok(a) = self.rx.try_recv() {
            out.push(a);
        }
        out
    }

    /// Rebuild menu + icon when the displayed content changed.
    pub fn update(&mut self, state: &PlayerState, now_line: &str) {
        let bucket = bucket_for_state(state.clone());
        if bucket == self.last_bucket && now_line == self.last_line {
            return;
        }
        self.last_bucket = bucket;
        self.last_line = now_line.to_string();
        if let Err(e) = self.tray.set_icon(Some(icon_for(bucket))) {
            tracing::debug!(error = %e, "tray icon update failed");
        }
        let _ = self.tray.set_tooltip(Some(format!("MyRadio — {now_line}")));
        self.tray.set_menu(Some(Box::new(build_menu(now_line, matches!(
            state,
            PlayerState::Playing | PlayerState::Buffering | PlayerState::Reconnecting { .. }
        )))));
    }
}

fn build_menu(now_line: &str, playing: bool) -> Menu {
    let menu = Menu::new();
    let display = if now_line.is_empty() { "未在播放" } else { now_line };
    // Truncate long titles for the menu (no marquee there).
    let display: String = display.chars().take(60).collect();
    let _ = menu.append_items(&[
        &MenuItem::with_id(MenuId::new(ID_NOW), format!("現在播放:{display}"), false, None),
        &MenuItem::with_id(
            ID_TOGGLE,
            if playing { "⏸ 暫停" } else { "▶ 播放" },
            true,
            None,
        ),
        &MenuItem::with_id(MenuId::new(ID_PREV), "⏮ 上一台", true, None),
        &MenuItem::with_id(MenuId::new(ID_NEXT), "⏭ 下一台", true, None),
        &PredefinedMenuItem::separator(),
        &MenuItem::with_id(MenuId::new(ID_SHOW), "顯示/隱藏視窗", true, None),
        &MenuItem::with_id(MenuId::new(ID_QUIT), "結束", true, None),
    ]);
    menu
}

/// Map a player state to one of three icon buckets (FR-09):
/// 0 = stopped/idle (gray), 1 = playing/active (green), 2 = paused (orange).
fn bucket_for_state(state: PlayerState) -> u8 {
    match state {
        PlayerState::Playing | PlayerState::Buffering | PlayerState::Reconnecting { .. } => 1,
        PlayerState::Paused => 2,
        PlayerState::Stopped | PlayerState::Error { .. } => 0,
    }
}

/// 22×22 RGBA icon: colored disc with a subtle white ring.
fn icon_for(bucket: u8) -> Icon {
    const N: u32 = 22;
    let (r, g, b) = match bucket {
        1 => (60, 180, 90),   // green — playing
        2 => (235, 150, 40),  // orange — paused
        _ => (150, 150, 155), // gray — stopped
    };
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    let c = (N as f32 - 1.0) / 2.0;
    for y in 0..N {
        for x in 0..N {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > c {
                rgba.extend_from_slice(&[0, 0, 0, 0]); // outside: transparent
            } else if dist > c - 1.6 {
                rgba.extend_from_slice(&[240u8, 240u8, 240u8, 255]); // ring
            } else {
                // Simple "radio wave" notch: two lighter arcs suggest sound.
                let inner = dist < c * 0.35;
                if inner {
                    rgba.extend_from_slice(&[240u8, 240u8, 240u8, 255]);
                } else {
                    rgba.extend_from_slice(&[r, g, b, 255]);
                }
            }
        }
    }
    Icon::from_rgba(rgba, N, N).expect("valid generated icon")
}