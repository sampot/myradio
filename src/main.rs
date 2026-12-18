//! MyRadio — lightweight cross-platform desktop internet-radio player.
//!
//! Entry point: logging → config → library → audio engine → eframe window.

use myradio::app::{FULL_MIN_SIZE, MINI_SIZE};
use myradio::config::Config;
use myradio::library::StationRepo;

fn main() -> eframe::Result {
    myradio::logging::init();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "MyRadio starting");

    let (cfg, cfg_rebuilt) = Config::load();
    if cfg_rebuilt {
        tracing::warn!("config file was corrupt; defaults applied (backup kept as config.json.bak)");
    }

    let (repo, mut repo_warning) = match StationRepo::open_default() {
        Ok(r) => {
            let w = if r.rebuilt { Some("資料庫損壞,已重建(舊檔保留為 .corrupt-*)".to_string()) } else { None };
            (r, w)
        }
        Err(e) => {
            // FR-11: never crash on a bad database — run with an in-memory
            // library for this session and tell the user.
            tracing::error!(error = %e, "database open failed; using in-memory library");
            (
                StationRepo::open_in_memory(),
                Some(format!("資料庫無法開啟:{e}(本次執行期間的變更不會儲存)")),
            )
        }
    };

    // Audio engine + initial volume state (FR-03).
    let gain = myradio::audio::gain_from(cfg.volume, cfg.muted);
    let engine = myradio::audio::AudioEngine::spawn(gain, cfg.buffer_target_secs);

    // App icon (T3.4): procedural artwork shared with the exported assets.
    let (icon_rgba, icon_w, icon_h) = myradio::icons::app_icon_rgba(64);
    let icon = std::sync::Arc::new(egui::IconData {
        rgba: icon_rgba,
        width: icon_w,
        height: icon_h,
    });
    let mut viewport = egui::ViewportBuilder::default().with_icon(icon);
    if cfg.panel_mode == "mini" {
        // UI-009.F4:小型面板模式 — 視窗直接以小型尺寸開啟,不可縮放。
        let mini = [MINI_SIZE[0], MINI_SIZE[1]];
        viewport = viewport
            .with_inner_size(mini)
            .with_min_inner_size(mini)
            .with_max_inner_size(mini)
            .with_resizable(false);
    } else {
        viewport = viewport
            .with_inner_size([cfg.window.width as f32, cfg.window.height as f32])
            .with_maximized(cfg.window.maximized)
            .with_min_inner_size([FULL_MIN_SIZE[0], FULL_MIN_SIZE[1]]); // UI-001.F1
    }
    if let (Some(x), Some(y)) = (cfg.window.x, cfg.window.y) {
        viewport = viewport.with_position([x as f32, y as f32]);
    }
    let native = eframe::NativeOptions { viewport, ..Default::default() };

    let repo_warning_for_app = repo_warning.take();
    eframe::run_native(
        "MyRadio",
        native,
        Box::new(move |cc| {
            let app = myradio::app::MyRadioApp::new(cc, cfg, repo, engine, repo_warning_for_app);
            Ok(Box::new(app))
        }),
    )
}