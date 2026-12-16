//! UI state machine (SPEC §5.3): owns app state, applies engine [`Event`]s,
//! dispatches [`Command`]s, and hosts the pure views in [`crate::ui`].

use eframe::App;
use egui::Ui;

use crate::audio::{AudioEngine, Command, Event, PlayerState, StationRef};
use crate::config::Config;
use crate::library::{NewStation, Station, StationRepo};

/// Library tabs (FR-08 / T1.19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    All,
    Favorites,
    Recent,
}

/// Add/edit station dialog state (T1.18).
#[derive(Debug, Default)]
pub struct EditorState {
    pub open: bool,
    /// None = adding a new station; Some(id) = editing.
    pub editing: Option<i64>,
    pub name: String,
    pub url: String,
    pub error: Option<String>,
}

pub struct MyRadioApp {
    pub repo: StationRepo,
    pub repo_warning: Option<String>,
    pub cfg: Config,
    pub engine: AudioEngine,

    // --- state mirrored from engine events ---
    pub state: PlayerState,
    pub now_playing: Option<StationRef>,
    pub metadata: Option<String>,

    // --- library view ---
    pub stations: Vec<Station>,
    pub selected: Option<i64>,
    pub tab: Tab,
    pub editor: EditorState,
    /// Station id whose context menu is open (right-click).
    pub context_menu: Option<i64>,

    // --- history bookkeeping (FR-02) ---
    /// (station_id, history_row_id) of the currently open play_history row.
    open_history: Option<(i64, i64)>,

    // --- volume (FR-03; persisted via config) ---
    pub volume: u8,
    pub muted: bool,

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
            tab: Tab::All,
            editor: EditorState::default(),
            context_menu: None,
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

    pub fn sync_playlist(&mut self) {
        let list: Vec<StationRef> = self
            .stations
            .iter()
            .map(|s| StationRef::new(s.id, s.name.clone(), s.play_url().to_string()))
            .collect();
        self.engine.send(Command::SetPlaylist(list));
    }

    pub fn reload_stations(&mut self) {
        match self.repo.list() {
            Ok(list) => {
                self.stations = list;
                self.sync_playlist();
            }
            Err(e) => tracing::error!(error = %e, "station reload failed"),
        }
    }

    /// Stations shown by the active tab (T1.19).
    pub fn visible_stations(&self) -> Vec<Station> {
        match self.tab {
            Tab::All => self.stations.clone(),
            Tab::Favorites => self.stations.iter().filter(|s| s.is_favorite).cloned().collect(),
            Tab::Recent => self.repo.recent(100).unwrap_or_default(),
        }
    }

    pub fn station_by_id(&self, id: i64) -> Option<Station> {
        self.stations.iter().find(|s| s.id == id).cloned()
    }

    pub fn play_station(&mut self, s: &Station) {
        if s.is_hls {
            // MVP: HLS is not supported (SPEC §7) — tell the user, don't try.
            self.repo_warning = Some(format!("「{}」是 HLS 串流,目前版本不支援", s.name));
            return;
        }
        self.selected = Some(s.id);
        self.engine
            .send(Command::Play(StationRef::new(s.id, s.name.clone(), s.play_url().to_string())));
    }

    pub fn toggle_play(&mut self) {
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

    pub fn set_volume(&mut self, v: u8) {
        self.volume = v.min(100);
        self.cfg.volume = self.volume;
        self.engine.send(Command::SetVolume(self.volume));
    }

    pub fn set_muted(&mut self, m: bool) {
        self.muted = m;
        self.cfg.muted = m;
        self.engine.send(Command::SetMuted(m));
    }

    pub fn toggle_favorite(&mut self, id: i64, fav: bool) {
        match self.repo.set_favorite(id, fav) {
            Ok(()) => self.reload_stations(),
            Err(e) => tracing::error!(error = %e, "set_favorite failed"),
        }
    }

    pub fn delete_station(&mut self, id: i64) {
        match self.repo.delete(id) {
            Ok(()) => {
                if self.selected == Some(id) {
                    self.selected = None;
                }
                self.reload_stations();
            }
            Err(e) => tracing::error!(error = %e, "delete failed"),
        }
    }

    // --- station editor (T1.18) ---

    pub fn open_editor_add(&mut self) {
        self.editor = EditorState {
            open: true,
            editing: None,
            name: String::new(),
            url: String::new(),
            error: None,
        };
    }

    pub fn open_editor_edit(&mut self, id: i64) {
        if let Some(s) = self.station_by_id(id) {
            self.editor = EditorState {
                open: true,
                editing: Some(id),
                name: s.name.clone(),
                url: s.url.clone(),
                error: None,
            };
        }
    }

    /// Validate + persist the editor form. Ok(true) = saved (and can close).
    pub fn save_editor(&mut self) -> bool {
        let name = self.editor.name.trim().to_string();
        let url = self.editor.url.trim().to_string();

        // Validation (T1.18): name, URL scheme, duplicates via repo (FR-01/FR-13).
        if name.is_empty() {
            self.editor.error = Some("請輸入電台名稱".into());
            return false;
        }
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            self.editor.error = Some("URL 必須以 http:// 或 https:// 開頭".into());
            return false;
        }
        let is_hls = url.contains(".m3u8");

        let new = NewStation {
            name: name.clone(),
            url: url.clone(),
            is_hls,
            ..Default::default()
        };
        let result = match self.editor.editing {
            None => self.repo.add(&new).map(|_| ()),
            Some(id) => self.repo.update(id, &new).map(|_| ()),
        };
        match result {
            Ok(()) => {
                self.reload_stations();
                true
            }
            Err(e) => {
                self.editor.error = Some(e.to_string());
                false
            }
        }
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

    // --- drawing helpers shared by ui/* ---

    pub fn draw_now_playing(&self, ui: &mut Ui) {
        use egui::{Color32, RichText};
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
        ui.separator();
        let line = match (&self.now_playing, &self.metadata) {
            (Some(s), Some(t)) => format!("{} — {}", s.name, t),
            (Some(s), None) => s.name.clone(),
            (None, _) => "未在播放".into(),
        };
        ui.label(RichText::new(line).strong());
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
            use egui::{Color32, RichText};
            egui::Panel::top("warning").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(Color32::from_rgb(230, 128, 26), RichText::new(format!("⚠ {w}")));
                    if ui.small_button("關閉").clicked() {
                        self.repo_warning = None;
                    }
                });
            });
        }

        // Menu bar (T1.15)
        egui::Panel::top("menubar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("文件(|F)", |ui| {
                    if ui.button("新增電台…").clicked() {
                        self.open_editor_add();
                    }
                    ui.add_space(4.0);
                    if ui.button("離開").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button("檢視(|V)", |ui| {
                    for (tab, label) in [(Tab::All, "全部電台"), (Tab::Favorites, "我的最愛"), (Tab::Recent, "最近收聽")] {
                        if ui.selectable_label(self.tab == tab, label).clicked() {
                            self.tab = tab;
                        }
                    }
                });
                ui.menu_button("說明(|H)", |ui| {
                    ui.label("MyRadio — 極簡網路電台播放程式");
                    ui.label(format!("版本 {}", env!("CARGO_PKG_VERSION")));
                });
            });
        });

        egui::Panel::bottom("player").show(ui, |ui| {
            crate::ui::player_bar::draw(self, ui);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            crate::ui::station_list::draw(self, ui);
        });

        // Overlays
        crate::ui::station_list::draw_context_menu(self, &ctx);
        crate::ui::station_editor::draw(self, &ctx);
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