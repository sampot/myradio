//! UI state machine (SPEC §5.3): owns app state, applies engine [`Event`]s,
//! dispatches [`Command`]s, and hosts the pure views in [`crate::ui`].

use std::path::PathBuf;

use eframe::App;
use egui::Ui;

use crossbeam_channel::{unbounded, Receiver, bounded};

use crate::audio::{AudioEngine, Command, Event, PlayerState, StationRef};
use crate::config::Config;
use crate::controls::AppControls;
use crate::autostart::{self, Backend as _};
use crate::hotkeys::HotkeyManager;
use crate::library::{portable, NewStation, Station, StationRepo};
use crate::search::{localdb, seed, sync as rbsync, SearchStation, SearchParams, client as rb};
use crate::tray::{TrayAction, TrayController};
use crate::ui::theme;

/// Search results page size (FR-07: 單頁 50 筆).
pub const SEARCH_PAGE: u32 = 50;
/// Auto-search debounce (FR-07).
const SEARCH_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(300);

/// Search panel state (T2.4).
#[derive(Debug, Default)]
pub struct SearchState {
    pub open: bool,
    pub query: String,
    pub country: String,
    pub language: String,
    pub tag: String,
    /// 國家/語言選單選項快取(SR-001.F7):面板開啟與同步/匯入完成時自本地
    /// 鏡像庫載入;空 = 本地庫未就緒 → UI 降級自由輸入。
    pub country_options: Vec<String>,
    pub language_options: Vec<String>,
    pub results: Vec<SearchStation>,
    /// Offset of the next "load more" page.
    pub offset: u32,
    pub status: SearchStatus,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum SearchStatus {
    #[default]
    Idle,
    Searching,
    Done(usize),
    Err(String),
}

/// Settings dialog visibility (FR-12 / T3.1). Values themselves live in
/// `Config` and are applied + persisted on each edit.
#[derive(Debug, Default)]
pub struct SettingsState {
    pub open: bool,
}

/// 開機啟動的 login item 名稱(SY-011;macOS 顯示於「登入項」)。
pub const AUTOSTART_APP_NAME: &str = "MyRadio";

/// Outcome of a worker-thread search.
enum SearchOutcome {
    Page { results: Vec<SearchStation>, offset: u32 },
    Err(String),
}

/// 本地電台資料庫同步狀態(v0.2.0)。
#[derive(Debug, Default)]
pub struct RbSyncState {
    pub status: RbSyncStatus,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum RbSyncStatus {
    #[default]
    Idle,
    /// 完整同步進行中;`rows` = 已下載筆數。
    Syncing { rows: usize },
    /// 首次啟動匯入內建初始資料庫;`rows` = 已匯入筆數。
    Seeding { rows: usize },
    Err(String),
}

impl RbSyncStatus {
    /// 是否有背景寫入工作進行中(同步或初始匯入)。其間不得再啟動第二個:
    /// 兩者共用同一個 staging 檔。
    pub fn is_busy(&self) -> bool {
        matches!(self, RbSyncStatus::Syncing { .. } | RbSyncStatus::Seeding { .. })
    }
}

/// 同步/匯入 worker 的回傳(v0.2.0)。
enum SyncOutcome {
    Progress(usize),
    Done { synced_at: i64, row_count: i64 },
    /// 本地資料庫已存在,初始匯入未執行。
    Skipped,
    Err(String),
}

/// 替代來源搜尋 worker 的結果:(station_id, 候選列表或錯誤)。
type HealOutcome = (i64, Result<Vec<SearchStation>, String>);

/// Library tabs (FR-08 / T1.19).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    All,
    Favorites,
    Recent,
}

/// 面板模式(UI-009.F1):完整 UI ↔ 小型播放器面板,互斥切換。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelMode {
    #[default]
    Full,
    Mini,
}

impl PanelMode {
    /// 解析 config 字串(UI-009.F4;未知值回落完整 UI)。
    pub fn parse(s: &str) -> Self {
        match s {
            "mini" => PanelMode::Mini,
            _ => PanelMode::Full,
        }
    }

    /// Config 字串(與 `Config::panel_mode` 互通)。
    pub fn as_str(self) -> &'static str {
        match self {
            PanelMode::Full => "full",
            PanelMode::Mini => "mini",
        }
    }

    /// 切換模式。
    pub fn toggle(self) -> Self {
        match self {
            PanelMode::Full => PanelMode::Mini,
            PanelMode::Mini => PanelMode::Full,
        }
    }
}

/// 小型面板視窗尺寸(UI-009.F1;固定、不可縮放)。
pub const MINI_SIZE: [f32; 2] = [360.0, 170.0];
/// 完整 UI 最小視窗尺寸(UI-001.F1;SPEC §6.1)。
pub const FULL_MIN_SIZE: [f32; 2] = [720.0, 480.0];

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
    /// 面板模式(UI-009;完整 UI ↔ 小型播放器面板)。
    pub panel_mode: PanelMode,
    pub editor: EditorState,
    /// Station id whose context menu is open (right-click).
    pub context_menu: Option<i64>,

    // --- search (FR-07 / T2.4) ---
    pub search: SearchState,
    search_rx: Receiver<SearchOutcome>,
    /// Wall time of the last filter edit (debounce anchor).
    search_last_edit: Option<std::time::Instant>,
    /// Params of the in-flight/last sent search (dedupe re-fires).
    search_inflight: Option<crate::search::SearchParams>,

    // --- 電台資料庫本地鏡像(v0.2.0)---
    /// `<app_dir>/radio-browser.db`;None when the user data dir is missing.
    rb_db: Option<PathBuf>,
    /// Cached mirror info(None = 尚未同步 → 搜尋降級遠端)。
    pub rb_info: Option<localdb::RbInfo>,
    pub rb_sync: RbSyncState,
    rb_sync_rx: Receiver<SyncOutcome>,

    // --- 串流自愈(v0.1.1:循環片段偵測 → 替代來源)---
    heal_tx: crossbeam_channel::Sender<HealOutcome>,
    heal_rx: Receiver<HealOutcome>,
    /// 本次執行已做過自癒切換的 station_id(每電台最多自動切換一次,
    /// 防止在「全部來源都壞」之間抖動)。
    heal_tried: std::collections::HashSet<i64>,

    // --- 電台封面(UI-007)---
    /// 行程內 texture LRU + 請求狀態。
    pub cover_store: crate::ui::covers::CoverStore,
    /// 常駐背景下載 worker(UI-007.F4)。
    cover_worker: crate::ui::covers::CoverWorker,

    // --- history bookkeeping (FR-02) ---
    /// (station_id, history_row_id) of the currently open play_history row.
    open_history: Option<(i64, i64)>,

    // --- volume (FR-03; persisted via config) ---
    pub volume: u8,
    pub muted: bool,

    // --- window persistence (T1.20) ---
    last_rect: Option<egui::Rect>,
    last_maximized: bool,

    // --- settings dialog (FR-12 / T3.1) ---
    pub settings: SettingsState,

    // --- 清單匯出/匯入(LI-003)---
    /// 匯入衝突策略(UI 選擇;預設跳過重複)。
    pub import_strategy: portable::ImportStrategy,
    /// 最近一次匯出/匯入的結果訊息(設定頁顯示)。
    pub portable_msg: Option<String>,

    // --- marquee (T2.6) ---
    marquee_offset: f32,
    marquee_text: String,

    // --- tray / hotkeys (FR-09 / FR-10) ---
    controls: AppControls,
    /// Shared egui context (for waking the loop from logic(); same one the
    /// tray/hotkey handlers hold).
    ctx: egui::Context,
    /// Public for the settings dialog hint (FR-12): tray availability.
    pub tray: Option<TrayController>,
    /// Held for its Drop (unregisters hotkeys); None when unavailable.
    /// 可重建:快捷鍵重綁(SY-002.F4)時Drop舊 manager 即解除登記。
    hotkeys: Option<HotkeyManager>,
    /// 正在擷取重綁的動作 key(SY-002.F4;Some 時全域快捷鍵暫停登記)。
    pub hotkey_capture: Option<String>,
    /// 快捷鍵動作的結果/錯誤訊息(設定頁顯示)。
    pub hotkey_msg: Option<String>,
    /// 開機啟動的狀態/錯誤訊息(SY-011.F3;設定頁顯示)。
    pub autostart_msg: Option<String>,
    window_visible: bool,
    /// Set when the user explicitly quits (bypasses close→tray).
    quitting: bool,
}

impl MyRadioApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        mut cfg: Config,
        repo: StationRepo,
        engine: AudioEngine,
        mut repo_warning: Option<String>,
    ) -> Self {
        let stations = repo.list().unwrap_or_else(|e| {
            tracing::error!(error = %e, "station list load failed");
            Vec::new()
        });
        let (volume, muted) = (cfg.volume, cfg.muted);

        // Shared controls for tray/hotkeys (T2.8/T2.10).
        let ctx = cc.egui_ctx.clone();
        // Theme (T3.2): "system" (default) is handled automatically by
        // eframe; a manual cfg.theme overrides it.
        match cfg.theme.as_str() {
            "dark" => ctx.set_theme(egui::ThemePreference::Dark),
            "light" => ctx.set_theme(egui::ThemePreference::Light),
            _ => {}
        }
        // 設計令牌+強調色(UI-006.F1、UI-004.F4):施加於深淺兩套 visuals。
        for (theme, dark) in [(egui::Theme::Dark, true), (egui::Theme::Light, false)] {
            ctx.style_mut_of(theme, |style| {
                crate::ui::theme::apply_tokens(style, dark, &cfg.accent_color);
            });
        }
        let controls = AppControls::new(engine.sender(), ctx.clone());
        controls.volume.store(volume, std::sync::atomic::Ordering::Relaxed);
        controls.muted.store(muted, std::sync::atomic::Ordering::Relaxed);

        let tray = TrayController::new("未在播放", &ctx);
        // 快捷鍵(FR-10/SY-002.F4):config 自訂映射覆蓋預設。
        let hk_bindings: Vec<(String, global_hotkey::hotkey::HotKey)> =
            crate::hotkeys::resolve_bindings(&cfg.hotkeys)
                .into_iter()
                .map(|(a, _, hk)| (a, hk))
                .collect();
        let (hotkeys, hk_failed) = match HotkeyManager::new_with_bindings(controls.clone(), hk_bindings) {
            Some((m, f)) => (Some(m), f),
            None => (None, Vec::new()),
        };
        if hotkeys.is_none() {
            repo_warning = Some(
                match repo_warning {
                    Some(w) => format!("{w};{}", crate::hotkeys::HotkeyManager::summary()),
                    None => crate::hotkeys::HotkeyManager::summary().into(),
                },
            );
        } else if !hk_failed.is_empty() {
            // 部分登記失敗(F3:僅提示,不崩潰)。
            let msg = format!("部分快捷鍵登記失敗:{}", hk_failed.join("、"));
            repo_warning = Some(match repo_warning {
                Some(w) => format!("{w};{msg}"),
                None => msg,
            });
        }

        // 開機啟動(SY-011):開關狀態以系統實際登記為準(重啟後一致);
        // 機制不可用 → 回落關閉 + 提示(F3)。
        let autostart_msg = match autostart::SystemBackend::new(AUTOSTART_APP_NAME) {
            Ok(mut backend) => match backend.is_enabled() {
                Ok(actual) => {
                    if cfg.autostart != actual {
                        cfg.autostart = actual;
                        if let Err(e) = cfg.save() {
                            tracing::error!(error = %e, "config save failed (autostart sync)");
                        }
                    }
                    None
                }
                Err(e) => {
                    tracing::warn!(error = %e, "autostart state unreadable");
                    cfg.autostart = false;
                    Some(format!("開機啟動狀態無法讀取:{e}"))
                }
            },
            Err(e) => {
                tracing::warn!(error = %e, "autostart unavailable");
                cfg.autostart = false;
                Some(format!("開機啟動不可用:{e}"))
            }
        };

        let (heal_tx, heal_rx) = bounded::<HealOutcome>(8);
        let rb_db = localdb::default_path();
        let rb_info = rb_db.as_deref().and_then(localdb::info);
        if rb_db.is_some() && rb_info.is_none() {
            tracing::info!("本地電台資料庫尚未同步");
        }
        let rb_sync_rx = {
            let (_tx, rx) = unbounded::<SyncOutcome>();
            rx
        };
        let panel_mode = PanelMode::parse(&cfg.panel_mode);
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
            panel_mode,
            editor: EditorState::default(),
            context_menu: None,
            search: SearchState::default(),
            search_rx: {
                let (_tx, rx) = bounded::<SearchOutcome>(4);
                rx
            },
            search_last_edit: None,
            search_inflight: None,
            rb_db,
            rb_info,
            rb_sync: RbSyncState::default(),
            rb_sync_rx,
            heal_tx,
            heal_rx,
            heal_tried: std::collections::HashSet::new(),
            cover_store: Default::default(),
            cover_worker: crate::ui::covers::CoverWorker::spawn(),
            settings: SettingsState::default(),
            import_strategy: portable::ImportStrategy::default(),
            portable_msg: None,
            open_history: None,
            volume,
            muted,
            last_rect: None,
            last_maximized: false,
            marquee_offset: 0.0,
            marquee_text: String::new(),
            controls,
            ctx: ctx.clone(),
            tray,
            hotkeys,
            hotkey_capture: None,
            hotkey_msg: None,
            autostart_msg,
            window_visible: true,
            quitting: false,
        };
        app.sync_playlist();
        // Engine starts at defaults; push the persisted volume state (FR-03).
        app.engine.send(Command::SetVolume(app.volume));
        app.engine.send(Command::SetMuted(app.muted));
        // v0.2.0: 本地電台資料庫 —
        // - 本地庫不存在 → 匯入內建初始資料(純本地、免等待下載);
        //   快照過期時由 poll 端接續背景同步完整資料庫。
        // - 已有資料庫且過期(自動同步開啟)→ 直接背景同步。
        // 離線/失敗時搜尋降級走遠端(見 spawn_search)。
        let db_missing = app.rb_db.as_deref().is_some_and(|p| !p.exists());
        if db_missing {
            app.start_rb_seed_import();
        } else if app.cfg.rb_auto_sync && app.rb_needs_sync() {
            app.start_rb_sync();
        }
        app
    }

    pub fn sync_playlist(&mut self) {
        let list: Vec<StationRef> = self
            .stations
            .iter()
            .map(|s| StationRef::new(s.id, s.name.clone(), s.play_url().to_string()))
            .collect();
        // Tray/hotkey "play" while stopped starts the first station (FR-09).
        if let Some(first) = list.first() {
            if let Ok(mut g) = self.controls.default_station.lock() {
                *g = Some(first.clone());
            }
        }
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
        self.controls.volume.store(self.volume, std::sync::atomic::Ordering::Relaxed);
        self.engine.send(Command::SetVolume(self.volume));
    }

    pub fn set_muted(&mut self, m: bool) {
        self.muted = m;
        self.cfg.muted = m;
        self.controls.muted.store(m, std::sync::atomic::Ordering::Relaxed);
        self.engine.send(Command::SetMuted(m));
    }

    /// 面板模式切換(UI-009.F1/F4):發送 viewport 指令(縮放/鎖定尺寸)
    /// 並持久化。切回完整 UI 時恢復進入小型面板前記錄的幾何;小型尺寸
    /// 不寫入持久化視窗幾何(`track_window` 僅在完整 UI 模式記錄)。
    pub fn set_panel_mode(&mut self, mode: PanelMode) {
        if self.panel_mode == mode {
            return;
        }
        self.panel_mode = mode;
        self.cfg.panel_mode = mode.as_str().into();
        self.save_cfg();
        let ctx = self.ctx.clone();
        match mode {
            PanelMode::Mini => {
                let mini = egui::vec2(MINI_SIZE[0], MINI_SIZE[1]);
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::MaxInnerSize(mini));
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(mini));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(mini));
            }
            PanelMode::Full => {
                // 恢復幾何:優先用完整 UI 模式記錄的值,尚無記錄(啟動後
                // 未經完整 UI)則回落 config 記錄的視窗大小。
                let size = self
                    .last_rect
                    .map(|r| r.size())
                    .unwrap_or_else(|| {
                        egui::vec2(self.cfg.window.width as f32, self.cfg.window.height as f32)
                    })
                    .max(egui::vec2(FULL_MIN_SIZE[0], FULL_MIN_SIZE[1]));
                ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(true));
                // 先解除小型鎖定,再設定最小尺寸與恢復幾何。
                ctx.send_viewport_cmd(egui::ViewportCommand::MaxInnerSize(egui::vec2(16384.0, 16384.0)));
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(
                    FULL_MIN_SIZE[0],
                    FULL_MIN_SIZE[1],
                )));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                if self.last_maximized {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                }
            }
        }
        ctx.request_repaint();
    }

    // --- settings (FR-12 / T3.1: 立即生效並持久化) ---

    pub fn open_settings(&mut self) {
        self.settings.open = true;
    }

    pub fn set_close_behavior(&mut self, v: &str) {
        if matches!(v, "tray" | "quit") {
            self.cfg.close_behavior = v.into();
            self.save_cfg();
        }
    }

    pub fn set_buffer_target(&mut self, secs: u32) {
        self.cfg.buffer_target_secs = secs.clamp(2, 60);
        self.engine.send(Command::SetBufferTarget(self.cfg.buffer_target_secs));
        self.save_cfg();
    }

    /// 電台資料庫自動同步開關(v0.2.0);開啟時若已過期順手觸發同步。
    pub fn set_rb_auto_sync(&mut self, v: bool) {
        self.cfg.rb_auto_sync = v;
        self.save_cfg();
        if v && self.rb_needs_sync() {
            self.start_rb_sync();
        }
    }

    /// 匯出清單(LI-003.F1):保存對話框 → 全部電台寫入 JSON。
    pub fn export_stations(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .set_file_name("myradio-stations.json")
            .add_filter("JSON", &["json"])
            .save_file()
        else {
            return; // 使用者取消
        };
        let result: Result<(), Box<dyn std::error::Error>> = (|| {
            let json = portable::export_to_string(&self.repo)?;
            std::fs::write(&path, json)?;
            Ok(())
        })();
        match result {
            Ok(()) => {
                tracing::info!(path = %path.display(), "station list exported");
                self.portable_msg = Some(format!("已匯出至 {}", path.display()));
            }
            Err(e) => {
                tracing::error!(error = %e, "station list export failed");
                self.portable_msg = Some(format!("匯出失敗:{e}"));
            }
        }
    }

    /// 匯入清單(LI-003.F2):開啟對話框 → 依策略匯入 → 摘要顯示。
    pub fn import_stations(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() else {
            return; // 使用者取消
        };
        let json = match std::fs::read_to_string(&path) {
            Ok(j) => j,
            Err(e) => {
                tracing::error!(error = %e, "station list read failed");
                self.portable_msg = Some(format!("讀檔失敗:{e}"));
                return;
            }
        };
        match portable::import_from_string(&self.repo, &json, self.import_strategy) {
            Ok(summary) => {
                tracing::info!(
                    added = summary.added,
                    skipped = summary.skipped,
                    overwritten = summary.overwritten,
                    failed = summary.failed.len(),
                    near_dups = summary.near_dups.len(),
                    "station list imported"
                );
                self.portable_msg = Some(portable::format_import_summary(&summary));
                self.reload_stations();
            }
            Err(e) => {
                tracing::error!(error = %e, "station list import failed");
                self.portable_msg = Some(format!("匯入失敗:{e}"));
            }
        }
    }

    /// 匯入衝突策略切換(LI-003.F2)。
    pub fn set_import_strategy(&mut self, s: portable::ImportStrategy) {
        self.import_strategy = s;
    }

    /// 主題三態切換(UI-004.F3):立即生效並持久化。
    pub fn set_theme(&mut self, v: &str) {
        if !matches!(v, "system" | "dark" | "light") || self.cfg.theme == v {
            return;
        }
        self.cfg.theme = v.into();
        self.save_cfg();
        match v {
            "dark" => self.ctx.set_theme(egui::ThemePreference::Dark),
            "light" => self.ctx.set_theme(egui::ThemePreference::Light),
            // eframe 於 system 下自動跟隨 OS。
            _ => self.ctx.set_theme(egui::ThemePreference::System),
        }
        // 主題切換會重建 visuals → 強調色立即補回。
        self.refresh_accent_now();
    }

    /// 強調色切換(UI-004.F4):""=預設;立即生效並持久化。
    pub fn set_accent(&mut self, key: &str) {
        if self.cfg.accent_color == key {
            return;
        }
        self.cfg.accent_color = key.into();
        self.save_cfg();
        self.refresh_accent_now();
    }

    /// 每幀 cheap check:tokens/強調色被 egui/eframe 重建 visuals 沖掉時補回。
    fn refresh_accent(&self, ctx: &egui::Context) {
        let expected = crate::ui::theme::effective_accent(&self.cfg.accent_color);
        let current = ctx.style_of(ctx.theme()).visuals.selection.bg_fill;
        if current != expected {
            self.refresh_accent_now();
        }
    }

    /// 立即把設計令牌+強調色施加到深淺兩套 visuals。
    fn refresh_accent_now(&self) {
        for (theme, dark) in [(egui::Theme::Dark, true), (egui::Theme::Light, false)] {
            self.ctx.style_mut_of(theme, |style| {
                crate::ui::theme::apply_tokens(style, dark, &self.cfg.accent_color);
            });
        }
    }

    /// 目前生效的快捷鍵綁定(action, label, 顯示字串)— 設定頁用(SY-002.F4)。
    pub fn hotkey_bindings_display(&self) -> Vec<(String, String, String)> {
        crate::hotkeys::resolve_bindings(&self.cfg.hotkeys)
            .into_iter()
            .map(|(a, l, hk)| (a, l, hk.to_string()))
            .collect()
    }

    /// 開始重綁(SY-002.F4):暫時解除全部全域登記,讓視窗收得到按鍵。
    pub fn start_hotkey_capture(&mut self, action: &str) {
        self.hotkey_capture = Some(action.to_string());
        self.hotkey_msg = None;
        self.rebuild_hotkeys(vec![]);
    }

    /// 取消重綁(Esc):恢復原登記。
    pub fn cancel_hotkey_capture(&mut self) {
        self.hotkey_capture = None;
        let bindings = self.resolved_bindings_vec();
        self.rebuild_hotkeys(bindings);
    }

    /// 提交擷取結果:寫入 config + 重登記;登記失敗 → 保留舊值(SY-002.F4)。
    pub fn commit_hotkey_capture(&mut self, action: &str, hk: global_hotkey::hotkey::HotKey) {
        let Some(action) = crate::hotkeys::ACTIONS.iter().find(|(a, _)| *a == action) else {
            return;
        };
        let label = action.1;
        let old = self.cfg.hotkeys.insert(action.0.to_string(), hk.to_string());
        self.save_cfg();
        let failed = self.rebuild_hotkeys(self.resolved_bindings_vec());
        if failed.iter().any(|l| l == label) {
            // F4:登記失敗(被佔用)→ 還原舊值再登記一次。
            match old {
                Some(s) => {
                    self.cfg.hotkeys.insert(action.0.to_string(), s);
                }
                None => {
                    self.cfg.hotkeys.remove(action.0);
                }
            }
            self.save_cfg();
            self.rebuild_hotkeys(self.resolved_bindings_vec());
            self.hotkey_msg = Some(format!("「{label}」登記失敗(可能被其他程式佔用),已保留原設定"));
        } else {
            self.hotkey_msg = Some(format!("「{label}」快捷鍵已更新"));
        }
        self.hotkey_capture = None;
    }

    /// 恢復預設快捷鍵(SY-002.F5)。
    pub fn reset_hotkeys(&mut self) {
        self.cfg.hotkeys.clear();
        self.save_cfg();
        self.rebuild_hotkeys(self.resolved_bindings_vec());
        self.hotkey_msg = Some("已恢復預設快捷鍵".into());
    }

    /// 開機啟動開關(SY-011.F1/F3):立即套用系統並持久化;
    /// 機制失敗 → 開關回落關閉 + 提示,不崩潰。
    pub fn set_autostart(&mut self, v: bool) {
        let result = autostart::SystemBackend::new(AUTOSTART_APP_NAME)
            .and_then(|mut b| autostart::sync_desired(v, &mut b));
        match result {
            Ok(actual) => {
                tracing::info!(autostart = actual, "autostart applied");
                self.cfg.autostart = actual;
                self.save_cfg();
                self.autostart_msg = None;
            }
            Err(e) => {
                tracing::warn!(error = %e, "autostart apply failed");
                self.cfg.autostart = false; // F3:回落為關閉
                self.save_cfg();
                self.autostart_msg = Some(format!("開機啟動設定失敗,已回落為關閉:{e}"));
            }
        }
    }

    fn resolved_bindings_vec(&self) -> Vec<(String, global_hotkey::hotkey::HotKey)> {
        crate::hotkeys::resolve_bindings(&self.cfg.hotkeys)
            .into_iter()
            .map(|(a, _, hk)| (a, hk))
            .collect()
    }

    /// 以給定綁定重建 manager(舊 manager Drop 即解除舊登記)。
    /// 回傳登記失敗的動作 label 清單。
    fn rebuild_hotkeys(&mut self, bindings: Vec<(String, global_hotkey::hotkey::HotKey)>) -> Vec<String> {
        match HotkeyManager::new_with_bindings(self.controls.clone(), bindings) {
            Some((mgr, failed)) => {
                self.hotkeys = Some(mgr);
                failed
            }
            None => {
                self.hotkeys = None;
                Vec::new()
            }
        }
    }

    /// Persist immediately (settings edits should not depend on a clean quit).
    fn save_cfg(&mut self) {
        if let Err(e) = self.cfg.save() {
            tracing::error!(error = %e, "config save failed");
        }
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
            self.editor.error = Some("網址必須以 http:// 或 https:// 開頭".into());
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

    // --- search actions (FR-07 / T2.4–T2.5) ---

    pub fn open_search(&mut self) {
        self.search.open = true;
        // SR-001.F7:每次開啟面板重新載入選單選項(資料庫可能已換檔)。
        self.refresh_search_filter_options();
        // Fire the first search immediately if a query is already typed.
        if !self.search.query.trim().is_empty() && self.search.results.is_empty() {
            self.search_now();
        }
    }

    /// 載入國家/語言選單選項(SR-001.F7):搜尋面板開啟時與同步/匯入完成後
    /// 呼叫。本地庫未就緒時選項保持空 → UI 降級為自由輸入。目前選值不在
    /// 新選項內(如同步換檔後)時重置為「全部」。
    pub fn refresh_search_filter_options(&mut self) {
        let Some(path) = self.rb_db.as_ref() else { return };
        let Ok(conn) = localdb::open_read(path) else { return };
        self.search.country_options = localdb::distinct_countries(&conn).unwrap_or_default();
        self.search.language_options = localdb::distinct_languages(&conn).unwrap_or_default();
        if !self.search.country.is_empty()
            && !self.search.country_options.iter().any(|c| c == &self.search.country)
        {
            self.search.country.clear();
        }
        if !self.search.language.is_empty()
            && !self.search.language_options.iter().any(|l| l == &self.search.language)
        {
            self.search.language.clear();
        }
    }

    /// Called when a filter field changes: arms the 300 ms debounce.
    pub fn search_touched(&mut self) {
        self.search_last_edit = Some(std::time::Instant::now());
    }

    /// True when the debounce window elapsed and params differ from the
    /// in-flight search.
    pub fn search_due(&self) -> bool {
        let Some(t) = self.search_last_edit else { return false };
        if t.elapsed() < SEARCH_DEBOUNCE {
            return false;
        }
        let params = crate::ui::search_panel::params_of(self, 0);
        self.search_inflight.as_ref() != Some(&params)
    }

    /// Launch a search (page 0, replaces results).
    pub fn search_now(&mut self) {
        self.search.offset = 0;
        self.spawn_search(0);
    }

    /// Append the next page of results (T2.4 分頁).
    pub fn search_load_more(&mut self) {
        let offset = self.search.offset;
        self.spawn_search(offset);
    }

    fn spawn_search(&mut self, offset: u32) {
        let params = crate::ui::search_panel::params_of(self, offset);
        self.search_inflight = Some(params.clone());
        self.search_last_edit = None;

        // v0.2.0: 本地鏡像優先 — 不連網;資料庫未就緒才降級遠端搜尋。
        if self.rb_info.is_some() {
            if let Some(outcome) = self.search_local(&params) {
                self.apply_search_outcome(outcome);
                return;
            }
        }

        self.search.status = SearchStatus::Searching;
        let (tx, rx) = bounded::<SearchOutcome>(4);
        // Replace the receiver so an older in-flight result is dropped.
        self.search_rx = rx;
        std::thread::spawn(move || {
            let outcome = match rb::search(&params) {
                Ok(results) => SearchOutcome::Page { results, offset },
                Err(e) => SearchOutcome::Err(e.to_string()),
            };
            let _ = tx.send(outcome);
        });
    }

    /// Query the local mirror. `Some(outcome)` when the db answered (local
    /// queries take ~ms, so the result is applied synchronously); `None`
    /// when it couldn't — caller falls back to the remote search.
    fn search_local(&mut self, params: &SearchParams) -> Option<SearchOutcome> {
        let path = self.rb_db.as_deref()?;
        let conn = match localdb::open_read(path) {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(error = %e, "本地電台資料庫開啟失敗");
                return None;
            }
        };
        match localdb::search(&conn, params) {
            Ok(results) => Some(SearchOutcome::Page { results, offset: params.offset }),
            Err(e) => {
                tracing::warn!(error = %e, "本地電台資料庫查詢失敗");
                None
            }
        }
    }

    /// Poll the worker channel (call every frame).
    fn poll_search(&mut self) {
        while let Ok(outcome) = self.search_rx.try_recv() {
            self.apply_search_outcome(outcome);
        }
    }

    fn apply_search_outcome(&mut self, outcome: SearchOutcome) {
        match outcome {
            SearchOutcome::Page { results, offset } => {
                if offset == 0 {
                    self.search.results = results;
                } else {
                    self.search.results.extend(results);
                }
                self.search.offset = offset + SEARCH_PAGE;
                let n = self.search.results.len();
                self.search.status = SearchStatus::Done(n);
            }
            SearchOutcome::Err(e) => self.search.status = SearchStatus::Err(e),
        }
    }

    // --- 電台資料庫本地鏡像(v0.2.0)---

    /// 是否該(重新)同步:從來沒同步過,或上次同步已超過 `rb_sync_days` 天。
    pub fn rb_needs_sync(&self) -> bool {
        match self.rb_db.as_deref() {
            None => false,
            Some(p) => localdb::needs_sync(p, localdb::now_unix(), i64::from(self.cfg.rb_sync_days) * 86_400),
        }
    }

    /// 首次啟動:匯入內建初始資料庫(純本地、不連網)。完成後若快照已
    /// 過期且自動同步開啟,由 `poll_rb_sync` 接續背景同步完整資料庫。
    pub fn start_rb_seed_import(&mut self) {
        if self.rb_sync.status.is_busy() {
            return;
        }
        let Some(path) = self.rb_db.clone() else {
            self.rb_sync.status = RbSyncStatus::Err("找不到使用者資料目錄".into());
            return;
        };
        if path.exists() {
            return; // 呼叫端已檢查;雙重防護(避免與同步互踩 staging 檔)
        }
        self.rb_sync.status = RbSyncStatus::Seeding { rows: 0 };
        let (tx, rx) = unbounded::<SyncOutcome>();
        // Replace the receiver so an older run's messages are dropped.
        self.rb_sync_rx = rx;
        std::thread::spawn(move || {
            let outcome = match seed::import_if_missing(&path, |p| {
                let _ = tx.send(SyncOutcome::Progress(p.rows));
            }) {
                Ok(Some(s)) => SyncOutcome::Done { synced_at: s.synced_at, row_count: s.rows },
                Ok(None) => SyncOutcome::Skipped,
                Err(e) => SyncOutcome::Err(e),
            };
            let _ = tx.send(outcome);
        });
    }

    /// 背景同步本地資料庫(worker thread;進度經 `rb_sync_rx` 回 UI)。
    pub fn start_rb_sync(&mut self) {
        if self.rb_sync.status.is_busy() {
            return; // 已有一個同步/匯入在跑(共用 staging 檔,不可並行)
        }
        let Some(path) = self.rb_db.clone() else {
            self.rb_sync.status = RbSyncStatus::Err("找不到使用者資料目錄".into());
            return;
        };
        self.rb_sync.status = RbSyncStatus::Syncing { rows: 0 };
        let (tx, rx) = unbounded::<SyncOutcome>();
        // Replace the receiver so an older run's messages are dropped.
        self.rb_sync_rx = rx;
        std::thread::spawn(move || {
            let outcome = match rbsync::sync_default(&path, |p| {
                let _ = tx.send(SyncOutcome::Progress(p.rows));
            }) {
                Ok(s) => SyncOutcome::Done { synced_at: s.synced_at, row_count: s.rows },
                Err(e) => SyncOutcome::Err(e),
            };
            let _ = tx.send(outcome);
        });
    }

    /// 輪詢同步/匯入 worker(每幀由 `poll_engine_events` 呼叫)。
    fn poll_rb_sync(&mut self) {
        while let Ok(outcome) = self.rb_sync_rx.try_recv() {
            match outcome {
                SyncOutcome::Progress(rows) => {
                    // 保持目前的工作種類(同步 vs 初始匯入),只更新筆數。
                    self.rb_sync.status = if matches!(self.rb_sync.status, RbSyncStatus::Seeding { .. }) {
                        RbSyncStatus::Seeding { rows }
                    } else {
                        RbSyncStatus::Syncing { rows }
                    };
                }
                SyncOutcome::Done { synced_at, row_count } => {
                    tracing::info!(row_count, "電台資料庫已就緒,搜尋改用本地資料庫");
                    self.rb_info = Some(localdb::RbInfo { synced_at, row_count });
                    self.rb_sync.status = RbSyncStatus::Idle;
                    // SR-001.F7:資料庫換檔後選單選項隨之更新。
                    self.refresh_search_filter_options();
                    // 搜尋面板開著就立即改用本地結果(首次下載完成時)。
                    if self.search.open {
                        self.search_now();
                    }
                    // 初始資料庫可能已過期(內建快照有自己的日期)→
                    // 自動同步開啟時接續背景同步完整資料庫。
                    if self.cfg.rb_auto_sync && self.rb_needs_sync() {
                        self.start_rb_sync();
                    }
                }
                SyncOutcome::Skipped => {
                    self.rb_sync.status = RbSyncStatus::Idle;
                }
                SyncOutcome::Err(e) => {
                    tracing::warn!(error = %e, "電台資料庫同步/匯入失敗");
                    self.rb_sync.status = RbSyncStatus::Err(e);
                }
            }
        }
    }

    /// Import search result `i` into the library, then jump to the 全部 tab
    /// and highlight it (T2.5).
    pub fn import_search_result(&mut self, i: usize) {
        let Some(s) = self.search.results.get(i).cloned() else { return };
        if self.repo.exists_uuid(&s.stationuuid).unwrap_or(false) {
            return; // dedupe (FR-07)
        }
        let new = s.to_new_station();
        match self.repo.add(&new) {
            Ok(station) => {
                self.reload_stations();
                self.tab = Tab::All;
                self.selected = Some(station.id);
                self.search.open = false; // jump to the library (T2.5)
                self.repo_warning = None;
            }
            Err(e) => {
                tracing::warn!(error = %e, "search import failed");
                self.repo_warning = Some(format!("入庫失敗:{e}"));
            }
        }
    }

    // --- events ---

    fn poll_engine_events(&mut self) {
        self.poll_search();
        self.poll_heal();
        self.poll_rb_sync();
        self.poll_covers();
        for ev in self.engine.poll_events() {
            match ev {
                Event::State(s) => {
                    self.controls.state.store(s.as_u8(), std::sync::atomic::Ordering::Relaxed);
                    self.state = s;
                }
                Event::Volume { volume, muted } => {
                    // Echo of a tray/hotkey volume change (FR-03 sync).
                    self.volume = volume;
                    self.muted = muted;
                    self.cfg.volume = volume;
                    self.cfg.muted = muted;
                }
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
                Event::StreamSuspectLoop { station_id } => self.handle_suspect_loop(station_id),
            }
        }
    }

    // --- 串流自愈(v0.1.1)---
    //
    // 引擎偵測到串流重複播放相同訊框(循環宣傳片段 — 常見於 Radio
    // Browser 的失效條目:HTTP 層一切正常,內容卻是十幾秒的 loop)。
    // 對 RB 電台:背景搜尋同名條目,自動切換到收聽次數最高的替代
    // 來源並更新 DB;其它電台只提示。每電台每次執行最多自動切換
    // 一次,避免在「全部來源都壞」之間抖動。
    //
    // v0.2.0:替代來源改先查本地鏡像資料庫(離線可用);本地找不到
    // 候選時才降級走遠端搜尋。

    /// 引擎回報疑似循環片段。啟動(或忽略)自癒流程。
    fn handle_suspect_loop(&mut self, station_id: i64) {
        let Some(s) = self.station_by_id(station_id) else { return };
        tracing::warn!(station_id, name = %s.name, url = %s.play_url(), "串流疑似循環片段");
        if !self.heal_tried.insert(station_id) {
            self.repo_warning = Some(format!(
                "「{}」仍疑似循環片段 — 已嘗試切換替代來源但問題持續,請手動確認電台網址",
                s.name
            ));
            return;
        }
        let Some(uuid) = s.rb_uuid.clone() else {
            self.repo_warning = Some(format!(
                "「{}」串流疑似循環片段(非 Radio Browser 電台,無法自動尋找替代來源)",
                s.name
            ));
            return;
        };
        let name = s.name.clone();
        let current = s.play_url().to_string();

        // 本地鏡像優先:離線也能找到替代來源。
        if let Some(path) = self.rb_db.as_deref() {
            if self.rb_info.is_some() {
                if let Ok(conn) = localdb::open_read(path) {
                    let params = SearchParams { name: name.clone(), limit: 20, ..Default::default() };
                    if let Ok(list) = localdb::search(&conn, &params) {
                        if let Some(best) = heal_candidates(list, &uuid, &current).into_iter().next() {
                            tracing::info!(station_id, candidate = %best.name, "本地資料庫找到替代來源");
                            self.apply_heal(station_id, &best);
                            return;
                        }
                    }
                }
            }
        }

        // 本地沒有候選:降級走遠端搜尋(罕見)。
        self.repo_warning = Some(format!("「{}」串流疑似循環片段,正在 Radio Browser 尋找替代來源…", s.name));
        let tx = self.heal_tx.clone();
        std::thread::spawn(move || {
            let params = crate::search::SearchParams { name, limit: 20, ..Default::default() };
            let outcome = match rb::search(&params) {
                Ok(list) => Ok(heal_candidates(list, &uuid, &current)),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send((station_id, outcome));
        });
    }

    /// 輪詢替代來源搜尋 worker(每幀由 `poll_engine_events` 呼叫)。
    fn poll_heal(&mut self) {
        while let Ok((station_id, outcome)) = self.heal_rx.try_recv() {
            match outcome {
                Err(e) => {
                    tracing::warn!(error = %e, "替代來源搜尋失敗");
                    self.repo_warning = Some(format!("替代來源搜尋失敗:{e}"));
                }
                Ok(cands) => {
                    let Some(best) = cands.first().cloned() else {
                        self.repo_warning = Some("找不到替代來源 — 請手動確認電台網址".to_string());
                        continue;
                    };
                    self.apply_heal(station_id, &best);
                }
            }
        }
    }

    /// 輪詢封面背景下載結果(UI-007.F4):解碼入 texture 快取並請求重繪。
    fn poll_covers(&mut self) {
        use crate::ui::covers;
        let mut got = false;
        for outcome in self.cover_worker.poll() {
            match outcome.bytes.and_then(|b| covers::decode_cover(&b, covers::COVER_PX)) {
                Some(mut img) => {
                    covers::round_corners(&mut img, 8.0);
                    let handle = self.ctx.load_texture(
                        format!("cover_{}", outcome.id),
                        img,
                        egui::TextureOptions::default(),
                    );
                    self.cover_store.insert(outcome.id, handle);
                    got = true;
                }
                None => self.cover_store.finish_failed(outcome.id),
            }
        }
        if got {
            self.ctx.request_repaint();
        }
    }

    /// 確保電台有封面(UI-007.F1–F3):磁碟快取命中直接解碼;無 favicon
    /// 或已失敗 → 標記不再重試;否則排入背景下載(不阻塞 UI,F4)。
    pub fn ensure_cover(&mut self, s: &Station) {
        use crate::ui::covers;
        if !self.cover_store.needs_fetch(s.id) {
            return;
        }
        let Some(url) = s.favicon.as_deref().map(str::trim).filter(|u| !u.is_empty()) else {
            self.cover_store.mark_none(s.id);
            return;
        };
        // 磁碟快取命中:本地小檔讀取,同步解碼可接受(UI-007.F2)。
        if let Some(dir) = covers::cache_dir() {
            if let Some(bytes) = covers::load_cached(&dir, &covers::cache_key(url)) {
                match covers::decode_cover(&bytes, covers::COVER_PX) {
                    Some(mut img) => {
                        covers::round_corners(&mut img, 8.0);
                        let handle = self
                            .ctx
                            .load_texture(format!("cover_{}", s.id), img, egui::TextureOptions::default());
                        self.cover_store.insert(s.id, handle);
                    }
                    None => self.cover_store.mark_none(s.id),
                }
                return;
            }
        }
        self.cover_store.mark_inflight(s.id);
        self.cover_worker.request(covers::CoverRequest { id: s.id, url: url.to_string() });
    }

    /// 套用自癒:更新 DB 的播放 URL(候選 uuid 未被佔用一併更新),
    /// 然後以新 URL 重播。
    fn apply_heal(&mut self, station_id: i64, best: &SearchStation) {
        let Some(s) = self.station_by_id(station_id) else { return };
        let Some(new_url) = best.url_resolved.clone().filter(|u| !u.trim().is_empty()) else { return };
        // 候選的 uuid 若已被其他電台持有,保留本電台原 uuid(UNIQUE 約束)。
        let take_uuid = !self.repo.exists_uuid(&best.stationuuid).unwrap_or(true);
        let mut new = s.to_new_station();
        new.url = new_url.clone();
        new.url_resolved = Some(new_url.clone());
        if take_uuid {
            new.rb_uuid = Some(best.stationuuid.clone());
        }
        match self.repo.update(station_id, &new) {
            Ok(_) => {
                tracing::info!(
                    station_id,
                    url = %new_url,
                    candidate = %best.name,
                    clicks = best.clickcount.unwrap_or(-1),
                    "循環片段自癒:已切換至替代來源"
                );
                self.repo_warning = Some(format!(
                    "「{}」原串流疑似循環片段,已切換至替代來源「{}」(Radio Browser)",
                    s.name, best.name
                ));
                self.reload_stations();
                if let Some(s2) = self.station_by_id(station_id) {
                    self.play_station(&s2);
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "切換替代來源失敗");
                self.repo_warning = Some(format!("切換替代來源失敗:{e}"));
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
            // 僅完整 UI 模式記錄幾何(UI-009.F1:小型尺寸不得污染持久化
            // 的視窗幾何)。
            if self.panel_mode == PanelMode::Full {
                if let Some(rect) = vi.inner_rect {
                    self.last_rect = Some(rect);
                }
                if let Some(max) = vi.maximized {
                    self.last_maximized = max;
                }
            }
            if let Some(vis) = vi.visible() {
                self.window_visible = vis;
            }
        });
    }

    /// Process tray menu actions (FR-09 / T2.9).
    fn poll_tray(&mut self, ctx: &egui::Context) {
        // Keep icon + menu in sync with the player (only rebuilds on change).
        let line = if self.state.is_active() || self.state == PlayerState::Paused {
            self.now_playing_line()
        } else {
            String::new()
        };
        let Some(tray) = self.tray.as_mut() else { return };
        for action in tray.poll() {
            tracing::info!(?action, "tray action");
            match action {
                TrayAction::TogglePlay => self.controls.toggle_play(),
                TrayAction::Next => self.controls.next(),
                TrayAction::Prev => self.controls.prev(),
                TrayAction::ShowHideWindow => {
                    if self.window_visible {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }
                TrayAction::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        tray.update(&self.state, &line);
    }

    /// Close = hide to tray when configured (FR-09 / T2.9); an explicit
    /// quit (tray menu / 文件→離開) bypasses this.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if !close_requested || self.quitting {
            return;
        }
        let to_tray = self.cfg.close_behavior == "tray" && self.tray.is_some();
        if to_tray {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        // else: let the window close (app exits; Drop persists state).
    }

    // --- drawing helpers shared by ui/* ---

    /// 播放列兩行文字(UI-002.F6):(電台名稱, 曲目)。無曲目時僅名稱
    /// (AU-005.F6;不顯示 codec/位元率 — UI-008.F1)。停止時「未在播放」。
    pub fn player_titles(&self) -> (String, String) {
        player_titles_of(self.now_playing.as_ref(), self.metadata.as_deref())
    }

    /// Marquee 水平偏移(UI-002.F2):更新捲動偏移並請求重繪,回傳相对
    /// 裁切區左緣的 x。`line` 變更時重置。
    pub fn marquee_x(&mut self, line: &str, text_w: f32, avail: f32) -> f32 {
        const SPEED: f32 = 40.0; // points/second
        const GAP: f32 = 60.0; // pause between passes
        if self.marquee_text != line {
            self.marquee_text = line.to_string();
            self.marquee_offset = 0.0;
        }
        let dt = self.ctx.input(|i| i.unstable_dt).min(0.1);
        let cycle = text_w + avail + GAP;
        self.marquee_offset = (self.marquee_offset + dt * SPEED) % cycle;
        self.ctx.request_repaint();
        avail - self.marquee_offset
    }

    /// "Station — Track" when metadata is known; otherwise the station name
    /// only (AU-005.F6 — no codec/bitrate, UI-008.F1).
    fn now_playing_line(&self) -> String {
        now_playing_text_of(self.now_playing.as_ref(), self.metadata.as_deref())
    }
}

impl App for MyRadioApp {
    /// Runs every frame — **including while the window is hidden**. Tray
    /// menu clicks and engine events must be processed here, not in `ui()`
    /// (which eframe skips when hidden), or tray actions silently pile up
    /// in the channel with no effect.
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let ctx = self.ctx.clone();
        self.refresh_accent(&ctx);
        self.poll_engine_events();
        self.track_window(&ctx);
        self.poll_tray(&ctx);
        self.handle_close_request(&ctx);

        // Keep repainting while the engine may push events (live states), a
        // search worker may deliver results, or the mirror db is syncing.
        // 節流 ≤30fps(UI-006.N1):播放中等化器動畫的重繪上限;互動事件
        // (滑鼠/鍵盤)仍即時觸發重繪,不受此影響。
        if self.state.is_active()
            || self.search.status == SearchStatus::Searching
            || self.rb_sync.status.is_busy()
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // 小型面板模式(UI-009):只繪製小型播放器面板。
        if self.panel_mode == PanelMode::Mini {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    crate::ui::mini_player::draw(self, ui);
                });
            return;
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
                    if ui.button("搜尋電台…").clicked() {
                        self.open_search();
                    }
                    if ui.button("新增電台…").clicked() {
                        self.open_editor_add();
                    }
                    ui.add_space(4.0);
                    if ui.button("設定…").clicked() {
                        self.open_settings();
                    }
                    ui.add_space(4.0);
                    if ui.button("離開").clicked() {
                        self.quitting = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button("檢視(|V)", |ui| {
                    for (tab, label) in [(Tab::All, "全部電台"), (Tab::Favorites, "我的最愛"), (Tab::Recent, "最近收聽")] {
                        if ui.selectable_label(self.tab == tab, label).clicked() {
                            self.tab = tab;
                        }
                    }
                    ui.separator();
                    // 小型面板切換(UI-009.F2)。
                    if ui.selectable_label(self.panel_mode == PanelMode::Mini, "小型面板").clicked() {
                        self.set_panel_mode(self.panel_mode.toggle());
                    }
                });
                ui.menu_button("說明(|H)", |ui| {
                    ui.label("MyRadio — 極簡網路電台播放程式");
                    ui.label(format!("版本 {}", env!("CARGO_PKG_VERSION")));
                    ui.label(egui::RichText::new("電台資料:radio-browser.info(社群維護)").small().weak());
                });
            });
        });

        // 左側導航邊欄(UI-001.F7);底部播放列橫跨全寬。
        egui::Panel::left("nav")
            .exact_size(200.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE.fill(theme::palette(ctx.theme() == egui::Theme::Dark).surface),
            )
            .show(ui, |ui| {
                crate::ui::nav::draw(self, ui);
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
        crate::ui::search_panel::draw(self, &ctx);
        crate::ui::settings::draw(self, &ctx);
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

/// 替代來源候選篩選:排除本電台自身的 uuid、目前播放中的 URL與沒有
/// resolved URL 的條目(HLS 亦為合法候選 — AU-008.F6)。輸入已由 RB
/// client 按 clickcount 遞減排序,取第一個即為「最多數人在聽的正常來源」。
fn heal_candidates(list: Vec<SearchStation>, exclude_uuid: &str, current_url: &str) -> Vec<SearchStation> {
    list.into_iter()
        .filter(|c| c.stationuuid != exclude_uuid)
        .filter(|c| {
            c.url_resolved
                .as_deref()
                .is_some_and(|u| !u.trim().is_empty() && u != current_url)
        })
        .collect()
}

/// 播放列兩行文字(UI-002.F6;AU-005.F6):(電台名稱, 曲目摘要)。無曲目
/// 時僅名稱 — 不顯示 codec/位元率(UI-008.F1)。停止時「未在播放」。
fn player_titles_of(now: Option<&StationRef>, track: Option<&str>) -> (String, String) {
    let Some(s) = now else { return ("未在播放".into(), String::new()) };
    match track {
        Some(t) => (s.name.clone(), t.to_string()),
        None => (s.name.clone(), String::new()),
    }
}

/// 系統匣 tooltip/現在播放文字(SY-001.F2;AU-005.F6):有曲目「Station —
/// Track」,無曲目僅電台名(UI-008.F1)。
fn now_playing_text_of(now: Option<&StationRef>, track: Option<&str>) -> String {
    let Some(s) = now else { return "未在播放".into() };
    match track {
        Some(t) => format!("{} — {}", s.name, t),
        None => s.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ss(uuid: &str, url: Option<&str>, clicks: i64, hls: i64) -> SearchStation {
        serde_json::from_value(serde_json::json!({
            "stationuuid": uuid,
            "name": "Test FM",
            "url_resolved": url,
            "clickcount": clicks,
            "hls": hls,
        }))
        .unwrap()
    }

    // spec: UI-009.F1(模式切換:PanelMode parse/toggle/as_str 與 config 字串互通)
    #[test]
    fn ui_009_f1_panel_mode_parse_toggle_as_str() {
        assert_eq!(PanelMode::default(), PanelMode::Full);
        assert_eq!(PanelMode::parse("mini"), PanelMode::Mini);
        assert_eq!(PanelMode::parse("full"), PanelMode::Full);
        assert_eq!(PanelMode::parse("bogus"), PanelMode::Full, "未知值回落完整 UI");
        assert_eq!(PanelMode::Full.as_str(), "full");
        assert_eq!(PanelMode::Mini.as_str(), "mini");
        assert_eq!(PanelMode::Full.toggle(), PanelMode::Mini);
        assert_eq!(PanelMode::Mini.toggle(), PanelMode::Full);
        // 與 config 字串互通(UI-009.F4)
        let cfg = Config {
            panel_mode: PanelMode::Mini.as_str().into(),
            ..Default::default()
        };
        assert_eq!(PanelMode::parse(&cfg.panel_mode), PanelMode::Mini);
    }

    // spec: UI-009.F1(小型面板固定小尺寸:明顯小於完整 UI 最小尺寸 720×480)
    #[test]
    fn ui_009_f1_mini_size_is_fixed_small() {
        const { assert!(MINI_SIZE[0] < FULL_MIN_SIZE[0] && MINI_SIZE[1] < FULL_MIN_SIZE[1]) };
        const { assert!(MINI_SIZE[0] >= 320.0, "足以容納 transport + 音量列") };
    }

    #[test]
    fn heal_candidates_filters_self_and_current() {
        let current = "http://teaser.example/live";
        let list = vec![
            ss("self-uuid", Some(current), 100, 0),          // 本電台自己
            ss("same-url", Some(current), 90, 0),             // 相同 URL(換湯不藥)
            // AU-008.F6:HLS 不再排除 — 自癒候選可含 HLS 電台
            ss("hls-one", Some("http://x/playlist.m3u8"), 80, 1),
            ss("good", Some("http://good.example/live"), 70, 0),
            ss("no-url", None, 60, 0),                        // 沒有 resolved URL
            ss("blank-url", Some("  "), 50, 0),               // 空白 URL
        ];
        let out = heal_candidates(list, "self-uuid", current);
        let ids: Vec<&str> = out.iter().map(|s| s.stationuuid.as_str()).collect();
        assert_eq!(ids, vec!["hls-one", "good"], "HLS 候選應保留(AU-008.F6)");
    }

    #[test]
    fn heal_candidates_preserves_order() {
        // client 已按 clickcount 遞減排序 → 候選順序保持,取第一個即最佳。
        let list = vec![
            ss("a", Some("http://a/"), 100, 0),
            ss("b", Some("http://b/"), 50, 0),
        ];
        let out = heal_candidates(list, "other", "http://current/");
        let ids: Vec<&str> = out.iter().map(|s| s.stationuuid.as_str()).collect();
        assert_eq!(ids, vec!["a", "b"]);
    }

    // spec: AU-005.F6(無曲目時僅顯示電台名 — 不顯示 codec/bitrate)
    // spec: UI-002.F6(播放列不顯示 codec/位元率)
    #[test]
    fn au_005_f6_player_titles_no_track_name_only() {
        let now = StationRef::new(1, "Test FM", "http://x/");
        // 無曲目:僅名稱、第二行為空(不再降級為 codec/位元率)。
        assert_eq!(
            player_titles_of(Some(&now), None),
            ("Test FM".to_string(), String::new())
        );
        // 有曲目:名稱 + 曲目。
        assert_eq!(
            player_titles_of(Some(&now), Some("Song A")),
            ("Test FM".to_string(), "Song A".to_string())
        );
        // 停止時:「未在播放」。
        assert_eq!(player_titles_of(None, None), ("未在播放".to_string(), String::new()));
    }

    // spec: AU-005.F6(系統匣/現在播放文字:無曲目時僅電台名)
    #[test]
    fn au_005_f6_now_playing_text_no_track_name_only() {
        let now = StationRef::new(1, "Test FM", "http://x/");
        assert_eq!(now_playing_text_of(Some(&now), None), "Test FM");
        assert_eq!(now_playing_text_of(Some(&now), Some("Song A")), "Test FM — Song A");
        assert_eq!(now_playing_text_of(None, None), "未在播放");
    }
}