//! 開發工具(不進主線):啟動真實 app,執行數幀後把視窗截圖存檔,
//! 供 UI 版面目視檢查(讀回視窗自身 framebuffer,無需系統截圖權限)。
//!
//! 用法:
//! ```text
//! cargo run --example ui_shot            # 依 config 的模式截圖
//! cargo run --example ui_shot -- mini    # 強制小型面板模式
//! cargo run --example ui_shot -- full    # 強制完整 UI 模式
//! ```
//! 輸出:`target/ui_shot_<mode>.png`(可用 MYRADIO_SHOT 指定路徑)。

use std::sync::atomic::{AtomicU32, Ordering};

use myradio::app::MyRadioApp;
use myradio::config::Config;
use myradio::library::StationRepo;

/// 包裝 app:累計幀數,到第 N 幀請求截圖,存檔後關閉視窗結束。
struct ShotApp {
    inner: MyRadioApp,
    frames: AtomicU32,
    /// 第幾幀截圖(强制重繪下 ≈ 1–2 秒)。
    shot_after: u32,
    out: std::path::PathBuf,
    shot_requested: bool,
    close_after: u32,
}

impl eframe::App for ShotApp {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        eframe::App::logic(&mut self.inner, ctx, frame);
        let n = self.frames.fetch_add(1, Ordering::Relaxed) + 1;
        if n == self.shot_after && !self.shot_requested {
            self.shot_requested = true;
            let out = self.out.clone();
            ctx.request_screenshot(move |img| save_png(&img, &out));
            // 强制持續重繪,確保截圖時版面已完成。
        }
        if !self.shot_requested {
            ctx.request_repaint();
        }
        if self.shot_requested && n >= self.close_after {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        eframe::App::ui(&mut self.inner, ui, frame);
    }
}

fn save_png(img: &egui::ColorImage, path: &std::path::Path) {
    let buf = img.as_raw().to_vec();
    let [w, h] = img.resolution();
    match image::RgbaImage::from_raw(w as u32, h as u32, buf) {
        Some(rgba) => match rgba.save(path) {
            Ok(()) => {
                tracing::info!(path = %path.display(), "screenshot saved");
                // 直接結束:真實 app 把 close 攔成「最小化到系統匣」
                // (SY-001.F3),送 Close 不會退出事件迴圈。
                std::process::exit(0);
            }
            Err(e) => tracing::error!(error = %e, "screenshot save failed"),
        },
        None => tracing::error!("screenshot: bad image size"),
    }
}

fn main() -> eframe::Result {
    myradio::logging::init();
    let (mut cfg, _) = Config::load();

    // 模式覆寫(argv[1] = mini|full)。
    let mode = std::env::args().nth(1).unwrap_or_default();
    if matches!(mode.as_str(), "mini" | "full") {
        cfg.panel_mode = mode.clone();
    }
    let mode_tag = if cfg.panel_mode == "mini" { "mini" } else { "full" };
    let out = std::env::var_os("MYRADIO_SHOT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_dir()
                .unwrap_or_else(|_| ".".into())
                .join(format!("ui_shot_{mode_tag}.png"))
        });

    // 開發截圖:用記憶體庫 — 不寫使用者真實資料庫、無歷史列殘留。
    let repo = StationRepo::open_in_memory();
    let repo_warning: Option<String> = None;
    let gain = myradio::audio::gain_from(cfg.volume, cfg.muted);
    let engine = myradio::audio::AudioEngine::spawn(gain, cfg.buffer_target_secs);

    let (icon_rgba, icon_w, icon_h) = myradio::icons::app_icon_rgba(64);
    let icon = std::sync::Arc::new(egui::IconData {
        rgba: icon_rgba,
        width: icon_w,
        height: icon_h,
    });
    let mini = cfg.panel_mode == "mini";
    let mut viewport = egui::ViewportBuilder::default().with_icon(icon);
    if mini {
        let m = [myradio::app::MINI_SIZE[0], myradio::app::MINI_SIZE[1]];
        viewport = viewport
            .with_inner_size(m)
            .with_min_inner_size(m)
            .with_max_inner_size(m)
            .with_resizable(false);
    } else {
        viewport = viewport
            .with_inner_size([cfg.window.width as f32, cfg.window.height as f32])
            .with_min_inner_size([myradio::app::FULL_MIN_SIZE[0], myradio::app::FULL_MIN_SIZE[1]]);
    }
    if let (Some(x), Some(y)) = (cfg.window.x, cfg.window.y) {
        viewport = viewport.with_position([x as f32, y as f32]);
    }
    let native = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "MyRadio (ui_shot)",
        native,
        Box::new(move |cc| {
            let app = MyRadioApp::new(cc, cfg, repo, engine, repo_warning);
            Ok(Box::new(ShotApp {
                inner: app,
                frames: AtomicU32::new(0),
                shot_after: 90,
                out,
                shot_requested: false,
                close_after: 120,
            }))
        }),
    )
}