//! Audio engine (T1.8–T1.13): productization of the M0 spike pipeline.
//!
//! ```text
//! UI thread ──Command──▶ Engine thread ──▶ per-session: net thread + decode thread
//! UI thread ◀──Event────             └──▶ cpal output ← bounded buffer ← f32 PCM
//! ```
//!
//! The engine thread owns the full session lifecycle: connect → probe →
//! buffer-gate → output → monitor (watermarks/stall) → reconnect-or-error.

pub mod buffer;
pub mod codec_registry;
pub mod decode;
pub mod engine;
pub mod hls;
pub mod icy;
pub mod loopcheck;
pub mod output;
pub mod reconnect;
pub mod stream;
pub mod stream_err;

pub use engine::AudioEngine;

use std::sync::Arc;

/// Minimal station info the engine needs (the UI owns full DB records).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StationRef {
    pub id: i64,
    pub name: String,
    pub url: String,
}

impl StationRef {
    pub fn new(id: i64, name: impl Into<String>, url: impl Into<String>) -> Self {
        Self { id, name: name.into(), url: url.into() }
    }
}

/// UI → engine.
#[derive(Debug, Clone)]
pub enum Command {
    /// Play or switch to this station (cancels any pending reconnect).
    Play(StationRef),
    /// Pause = disconnect stream + drop buffer (MVP semantics, FR-02).
    Pause,
    /// Resume = reconnect the paused station at the live edge.
    Resume,
    /// Full stop; forgets the current station.
    Stop,
    /// Next/previous within the playlist last sent via `SetPlaylist`.
    Next,
    Prev,
    /// UI syncs the visible list order (for Next/Prev).
    SetPlaylist(Vec<StationRef>),
    /// 0–100 (FR-03); applied as PCM gain, persisted by the UI.
    SetVolume(u8),
    SetMuted(bool),
    /// Manual retry after a non-retryable error (FR-13).
    Retry,
    /// Live-tunable buffer target (FR-12 settings; clamped 2–60).
    SetBufferTarget(u32),
}

/// Engine player states (SPEC §6.4 five states + Paused).
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerState {
    Stopped,
    Buffering,
    Playing,
    /// User-initiated pause; station remembered for Resume.
    Paused,
    Reconnecting { attempt: u32 },
    Error { message: String, retryable: bool },
}

impl PlayerState {
    pub fn is_active(&self) -> bool {
        matches!(self, PlayerState::Buffering | PlayerState::Playing | PlayerState::Reconnecting { .. })
    }

    /// Stable discriminant for the shared state cell (controls.rs).
    pub fn as_u8(&self) -> u8 {
        match self {
            PlayerState::Stopped => 0,
            PlayerState::Buffering => 1,
            PlayerState::Playing => 2,
            PlayerState::Paused => 3,
            PlayerState::Reconnecting { .. } => 4,
            PlayerState::Error { .. } => 5,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => PlayerState::Buffering,
            2 => PlayerState::Playing,
            3 => PlayerState::Paused,
            4 => PlayerState::Reconnecting { attempt: 1 },
            5 => PlayerState::Error { message: String::new(), retryable: false },
            _ => PlayerState::Stopped,
        }
    }
}

/// Engine → UI.
#[derive(Debug, Clone)]
pub enum Event {
    /// State transition (only emitted when the state actually changes).
    State(PlayerState),
    /// ICY track title for `station_id`; None = none seen yet. The UI should
    /// ignore titles whose station_id is no longer the current one (an old
    /// session's network thread can emit one late during teardown).
    Metadata { station_id: i64, title: Option<String> },
    /// The station now loaded in the player (None when stopped).
    NowPlaying(Option<StationRef>),
    /// Audio actually started for this station → UI opens a history row.
    PlaybackStarted { station_id: i64, station_name: String },
    /// Audio session ended (pause/stop/switch) → UI closes the history row.
    PlaybackStopped { station_id: i64 },
    /// Volume/mute changed (echo of `SetVolume`/`SetMuted`, including
    /// changes made from tray/hotkeys) → UI syncs its sliders.
    Volume { volume: u8, muted: bool },
    /// 目前串流重複播放相同訊框(疑似上游來源的循環宣傳片段)。
    /// 非終止性:播放繼續,UI 可據此尋找並切換替代來源(v0.1.1)。
    StreamSuspectLoop { station_id: i64 },
    /// 探測結果的 codec 顯示名(AU-009.F4;如 Opus、AAC+)。UI 以此優先於
    /// 函式庫 metadata 顯示。
    Codec { station_id: i64, codec: String },
}

/// Shared playback gain (f32 bits): 0.0 when muted, vol/100 otherwise.
pub type GainRef = Arc<std::sync::atomic::AtomicU32>;

pub fn gain_from(volume: u8, muted: bool) -> GainRef {
    let g: f32 = if muted { 0.0 } else { (volume.min(100) as f32) / 100.0 };
    Arc::new(std::sync::atomic::AtomicU32::new(g.to_bits()))
}

pub fn read_gain(gain: &GainRef) -> f32 {
    f32::from_bits(gain.load(std::sync::atomic::Ordering::Relaxed))
}