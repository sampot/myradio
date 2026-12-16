//! Shared playback controls (T2.8/T2.10): a thread-safe handle the tray and
//! global-hotkey handlers can use to drive the audio engine from their own
//! threads, plus small state cells the UI keeps in sync.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use crossbeam_channel::Sender;

use crate::audio::{Command, PlayerState, StationRef};

/// Cloneable, Send+Sync handle to the player. Built once in `App::new`.
#[derive(Clone)]
pub struct AppControls {
    cmd_tx: Sender<Command>,
    /// `PlayerState::as_u8()` mirror, updated by the UI from engine events.
    pub state: Arc<AtomicU8>,
    /// 0–100 volume mirror (FR-03).
    pub volume: Arc<AtomicU8>,
    pub muted: Arc<AtomicBool>,
    /// Station to start when toggle is pressed while stopped (FR-09/TRAY).
    pub default_station: Arc<Mutex<Option<StationRef>>>,
    /// egui context used only to wake the UI after a background action.
    ctx: egui::Context,
}

impl AppControls {
    pub fn new(cmd_tx: Sender<Command>, ctx: egui::Context) -> Self {
        Self {
            cmd_tx,
            state: Arc::new(AtomicU8::new(PlayerState::Stopped.as_u8())),
            volume: Arc::new(AtomicU8::new(80)),
            muted: Arc::new(AtomicBool::new(false)),
            default_station: Arc::new(Mutex::new(None)),
            ctx,
        }
    }

    fn send(&self, cmd: Command) {
        let _ = self.cmd_tx.send(cmd);
        self.ctx.request_repaint();
    }

    /// ▶/⏸ toggle with the same semantics as the UI button (FR-02).
    pub fn toggle_play(&self) {
        match PlayerState::from_u8(self.state.load(Relaxed)) {
            PlayerState::Playing | PlayerState::Buffering | PlayerState::Reconnecting { .. } => {
                self.send(Command::Pause)
            }
            PlayerState::Paused => self.send(Command::Resume),
            PlayerState::Stopped | PlayerState::Error { .. } => {
                if let Some(s) = self.default_station.lock().ok().and_then(|g| g.clone()) {
                    self.send(Command::Play(s));
                }
            }
        }
    }

    /// Volume ± step (FR-03 / hotkeys). Raising from mute unmutes.
    pub fn volume_step(&self, delta: i8) {
        let cur = self.volume.load(Relaxed);
        let next = (cur as i64 + i64::from(delta)).clamp(0, 100) as u8;
        if next != cur {
            self.volume.store(next, Relaxed);
            self.send(Command::SetVolume(next));
            if delta > 0 && self.muted.load(Relaxed) {
                self.muted.store(false, Relaxed);
                self.send(Command::SetMuted(false));
            }
        }
    }

    pub fn next(&self) {
        self.send(Command::Next)
    }

    pub fn prev(&self) {
        self.send(Command::Prev)
    }
}