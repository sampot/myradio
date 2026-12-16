//! MyRadio — lightweight cross-platform desktop internet-radio player.
//!
//! Entry point: logging → config → library → audio engine → eframe window.

mod app;
mod audio;
mod config;
mod controls;
mod hotkeys;
mod library;
mod logging;
mod search;
mod tray;
mod ui;

use config::Config;
use library::StationRepo;

fn main() -> eframe::Result {
    logging::init();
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
    let gain = audio::gain_from(cfg.volume, cfg.muted);
    let engine = audio::AudioEngine::spawn(gain, cfg.buffer_target_secs);

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([cfg.window.width as f32, cfg.window.height as f32])
        .with_maximized(cfg.window.maximized)
        .with_min_inner_size([720.0, 480.0]); // SPEC §6.1
    if let (Some(x), Some(y)) = (cfg.window.x, cfg.window.y) {
        viewport = viewport.with_position([x as f32, y as f32]);
    }
    let native = eframe::NativeOptions { viewport, ..Default::default() };

    let repo_warning_for_app = repo_warning.take();
    eframe::run_native(
        "MyRadio",
        native,
        Box::new(move |cc| {
            let app = app::MyRadioApp::new(cc, cfg, repo, engine, repo_warning_for_app);
            Ok(Box::new(app))
        }),
    )
}