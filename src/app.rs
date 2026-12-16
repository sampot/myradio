//! UI state machine (SPEC §5.3): owns app state, applies engine [`Event`]s,
//! dispatches [`Command`]s, and draws the window.
//!
//! M1 initial version: station list + player bar + state indicator.
//! Phase-4 additions (tabs, editor dialog, context menu, drag reorder, menu
//! bar, window persistence) build on this skeleton.

use eframe::App;
use egui::{Color32, RichText, Ui};

use crate::audio::{AudioEngine, Command, Event, PlayerState, StationRef};
use crate::config::Config;
use crate::library::{Station, StationRepo};

pub struct MyRadioApp {
    repo: StationRepo,
    repo_warning: Option<String>,
    cfg: Config,
    engine: AudioEngine,

    // --- state mirrored from engine events ---
    state: PlayerState,
    now_playing: Option<StationRef>,
    metadata: Option<String>,

    // --- library view ---
    stations: Vec<Station>,
    selected: Option<i64>,

    // --- history bookkeeping (FR-02) ---
    /// (station_id, history_row_id) of the currently open play_history row.
    open_history: Option<(i64, i64)>,

    // --- volume (FR-03; persisted via config) ---
    volume: u8,
    muted: bool,

    // --- window persistence (T1.20) ---
    last_rect: Option<egui::Rect>,
    last_maximized: bool,
}

impl MyRadioApp {
    pub fn new(
        _cc: &eframe::CreationContext<'_>,
        cfg: Config,
        repo: StationRepo,
        engine: AudioEngine,
        repo_warning: Option<String>,
    ) -> Self {
        let stations = repo.list().unwrap_or_else(|e| {
            tracing::error!(error = %e, "station list load failed");
            Vec::new()
        });
        let (volume, muted) = (cfg.volume, cfg.muted);
        let mut app = Self {
            repo,
            repo_warning,
            cfg,
            engine,
            state: PlayerState::Stopped,
            now_playing: None,
            metadata: None,
            stations,
            selected: None,
            open_history: None,
            volume,
            muted,
            last_rect: None,
            last_maximized: false,
        };
        app.sync_playlist();
        // Engine starts at defaults; push the persisted volume state (FR-03).
        app.engine.send(Command::SetVolume(app.volume));
        app.engine.send(Command::SetMuted(app.muted));
        app
    }

    fn sync_playlist(&mut self) {
        let list: Vec<StationRef> = self
            .stations
            .iter()
            .map(|s| StationRef::new(s.id, s.name.clone(), s.play_url().to_string()))
            .collect();
        self.engine.send(Command::SetPlaylist(list));
    }

    fn reload_stations(&mut self) {
        match self.repo.list() {
            Ok(list) => {
                self.stations = list;
                self.sync_playlist();
            }
            Err(e) => tracing::error!(error = %e, "station reload failed"),
        }
    }

    fn play_station(&mut self, s: &Station) {
        if s.is_hls {
            // MVP: HLS is not supported (SPEC §7) — tell the user, don't try.
            self.repo_warning = Some(format!("「{}」是 HLS 串流,目前版本不支援", s.name));
            return;
        }
        self.selected = Some(s.id);
        self.engine
            .send(Command::Play(StationRef::new(s.id, s.name.clone(), s.play_url().to_string())));
    }

    fn toggle_play(&mut self) {
        match &self.state {
            PlayerState::Playing | PlayerState::Buffering | PlayerState::Reconnecting { .. } => {
                self.engine.send(Command::Pause);
            }
            PlayerState::Paused => self.engine.send(Command::Resume),
            PlayerState::Stopped | PlayerState::Error { .. } => {
                // Start the selected station, or the first in the list.
                let target = self
                    .selected
                    .and_then(|id| self.stations.iter().find(|s| s.id == id))
                    .or(self.stations.first());
                if let Some(s) = target.cloned() {
                    self.play_station(&s);
                }
            }
        }
    }

    fn set_volume(&mut self, v: u8) {
        self.volume = v.min(100);
        self.cfg.volume = self.volume;
        self.engine.send(Command::SetVolume(self.volume));
    }

    fn set_muted(&mut self, m: bool) {
        self.muted = m;
        self.cfg.muted = m;
        self.engine.send(Command::SetMuted(m));
    }

    // --- events ---

    fn poll_engine_events(&mut self) {
        for ev in self.engine.poll_events() {
            match ev {
                Event::State(s) => self.state = s,
                Event::Metadata { station_id, title } => {
                    // Ignore late titles from an older session's network thread.
                    if self.now_playing.as_ref().map(|s| s.id) == Some(station_id) {
                        self.metadata = title;
                    }
                }
                Event::NowPlaying(opt) => {
                    self.now_playing = opt;
                    self.metadata = None;
                }
                Event::PlaybackStarted { station_id, station_name } => {
                    self.close_history();
                    match self.repo.record_play_start(station_id, &station_name) {
                        Ok(hid) => self.open_history = Some((station_id, hid)),
                        Err(e) => tracing::error!(error = %e, "record_play_start failed"),
                    }
                }
                Event::PlaybackStopped { station_id } => {
                    if self.open_history.map(|(sid, _)| sid) == Some(station_id) {
                        self.close_history();
                    }
                }
            }
        }
    }

    fn close_history(&mut self) {
        if let Some((_, hid)) = self.open_history.take() {
            if let Err(e) = self.repo.record_play_end(hid) {
                tracing::error!(error = %e, "record_play_end failed");
            }
        }
    }

    fn track_window(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let vi = i.viewport();
            if let Some(rect) = vi.inner_rect {
                self.last_rect = Some(rect);
            }
            if let Some(max) = vi.maximized {
                self.last_maximized = max;
            }
        });
    }

    // --- drawing ---

    fn draw_state(&mut self, ui: &mut Ui) {
        let (icon, text, color): (&str, String, Color32) = match &self.state {
            PlayerState::Stopped => ("⏹", "停止".into(), Color32::GRAY),
            PlayerState::Buffering => ("◌", "緩衝中…".into(), Color32::from_rgb(89, 140, 242)),
            PlayerState::Playing => ("▶", "播放中".into(), Color32::from_rgb(77, 191, 89)),
            PlayerState::Paused => ("⏸", "暫停".into(), Color32::GRAY),
            PlayerState::Reconnecting { attempt } => (
                "↻",
                format!("重連中(第 {attempt} 次)"),
                Color32::from_rgb(242, 153, 38),
            ),
            PlayerState::Error { message, .. } => ("⚠", message.clone(), Color32::from_rgb(230, 77, 64)),
        };
        ui.horizontal(|ui| {
            // Triple encoding (SPEC §6.4): icon + text + color.
            ui.colored_label(color, RichText::new(format!("{icon} {text}")).strong());
            if matches!(self.state, PlayerState::Error { retryable: true, .. })
                && ui.small_button("重試").clicked()
            {
                self.engine.send(Command::Retry);
            }
        });
    }

    fn draw_now_playing(&self, ui: &mut Ui) {
        let line = match (&self.now_playing, &self.metadata) {
            (Some(s), Some(t)) => format!("{} — {}", s.name, t),
            (Some(s), None) => s.name.clone(),
            (None, _) => "未在播放".into(),
        };
        ui.label(RichText::new(line).monospace());
    }

    fn draw_station_list(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            // Snapshot to avoid borrow conflicts while mutating on click.
            let snapshot: Vec<Station> = self.stations.clone();
            for s in snapshot.into_iter() {
                let is_selected = self.selected == Some(s.id);
                let is_playing = self.now_playing.as_ref().map(|n| n.id) == Some(s.id);

                ui.horizontal(|ui| {
                    let tag = match (&s.codec, s.bitrate) {
                        (Some(c), Some(b)) => format!("[{c}·{b}]"),
                        (Some(c), None) => format!("[{c}]"),
                        _ => String::new(),
                    };
                    let label = if is_playing {
                        RichText::new(format!("▶ {} {tag}", s.name)).strong()
                    } else {
                        RichText::new(format!("♪ {} {tag}", s.name))
                    };
                    let resp = ui.selectable_label(is_selected, label);
                    if resp.clicked() {
                        self.selected = Some(s.id);
                    }
                    if resp.double_clicked() {
                        self.play_station(&s);
                    }

                    // ★ favorite toggle (FR-08)
                    let star = if s.is_favorite { "★".to_string() } else { "☆".to_string() };
                    if ui.small_button(star).clicked() {
                        match self.repo.set_favorite(s.id, !s.is_favorite) {
                            Ok(()) => self.reload_stations(),
                            Err(e) => tracing::error!(error = %e, "set_favorite failed"),
                        }
                    }
                });
            }
            if self.stations.is_empty() {
                ui.label(RichText::new("電台庫是空的—新增電台功能見下方(Phase 4)").weak());
            }
        });
    }

    fn draw_player_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            // Transport (FR-02)
            if ui.add(egui::Button::new("⏮").min_size(egui::vec2(36.0, 28.0))).clicked() {
                self.engine.send(Command::Prev);
            }
            let play_icon = match &self.state {
                PlayerState::Playing | PlayerState::Buffering | PlayerState::Reconnecting { .. } => "⏸",
                _ => "▶",
            };
            if ui.add(egui::Button::new(play_icon).min_size(egui::vec2(44.0, 28.0))).clicked() {
                self.toggle_play();
            }
            if ui.add(egui::Button::new("⏭").min_size(egui::vec2(36.0, 28.0))).clicked() {
                self.engine.send(Command::Next);
            }

            ui.separator();

            // Volume (FR-03)
            let mute_icon = if self.muted { "🔇" } else { "🔊" };
            if ui.small_button(mute_icon).clicked() {
                self.set_muted(!self.muted);
            }
            let mut vol = self.volume as f32;
            ui.add(egui::Slider::new(&mut vol, 0.0..=100.0).text("音量"));
            let new_vol = vol.round() as u8;
            if new_vol != self.volume {
                self.set_volume(new_vol);
                if self.muted && new_vol > 0 {
                    self.set_muted(false); // dragging the slider unmutes
                }
            }
        });
    }
}

impl App for MyRadioApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_engine_events();
        self.track_window(&ctx);

        // Keep repainting while the engine may push events (live states).
        if self.state.is_active() {
            ctx.request_repaint();
        }

        if let Some(w) = self.repo_warning.clone() {
            egui::Panel::top("warning").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(Color32::from_rgb(230, 128, 26), RichText::new(format!("⚠ {w}")));
                    if ui.small_button("關閉").clicked() {
                        self.repo_warning = None;
                    }
                });
            });
        }

        egui::Panel::top("header").show(ui, |ui| {
            ui.horizontal(|ui| {
                self.draw_state(ui);
                ui.separator();
                self.draw_now_playing(ui);
            });
        });

        egui::Panel::bottom("player").show(ui, |ui| {
            self.draw_player_bar(ui);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            self.draw_station_list(ui);
        });
    }
}

impl Drop for MyRadioApp {
    fn drop(&mut self) {
        // Persist window geometry + playback state (T1.20 / FR-11).
        if let Some(rect) = self.last_rect {
            self.cfg.window.width = rect.width().round() as u32;
            self.cfg.window.height = rect.height().round() as u32;
            self.cfg.window.x = Some(rect.min.x.round() as i32);
            self.cfg.window.y = Some(rect.min.y.round() as i32);
            self.cfg.window.maximized = self.last_maximized;
        }
        self.cfg.volume = self.volume;
        self.cfg.muted = self.muted;
        self.cfg.last_station_id = self.now_playing.as_ref().map(|s| s.id);
        if let Err(e) = self.cfg.save() {
            tracing::error!(error = %e, "config save failed");
        }
        // Close any dangling history row (app killed mid-play).
        let _ = self.repo.close_open_history();
        self.engine.shutdown();
    }
}