//! Settings dialog (FR-12 P0 / T3.1): close behavior, buffer target,
//! about section. Changes apply immediately and persist on each edit.

use crate::app::MyRadioApp;
use egui::RichText;

pub fn draw(app: &mut MyRadioApp, ctx: &egui::Context) {
    if !app.settings.open {
        return;
    }

    let mut close = false;

    egui::Window::new("設定")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(420.0)
        .show(ctx, |ui| {
            // --- 一般 ---
            ui.strong("一般");
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.add_space(2.0);
                let cur = app.cfg.close_behavior.clone();
                if ui.radio(cur == "tray", "關閉視窗:最小化到系統匣").clicked() && cur != "tray" {
                    app.set_close_behavior("tray");
                }
                if ui.radio(cur == "quit", "直接結束程式").clicked() && cur != "quit" {
                    app.set_close_behavior("quit");
                }
            });
            if app.tray.is_none() {
                ui.label(
                    RichText::new("(系統匣目前不可用,關閉一律直接結束)")
                        .small()
                        .weak(),
                );
            }
            ui.add_space(8.0);

            // --- 播放 ---
            ui.strong("播放");
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label("緩衝目標:");
                let mut v = app.cfg.buffer_target_secs as f32;
                if ui
                    .add(egui::Slider::new(&mut v, 2.0..=60.0).suffix(" 秒"))
                    .changed()
                {
                    app.set_buffer_target(v.round() as u32);
                }
            });
            ui.label(
                RichText::new("較低值啟動較快、較高值較不易斷流(2–60 秒,立即生效)")
                    .small()
                    .weak(),
            );
            ui.add_space(8.0);

            // --- 關於 ---
            ui.strong("關於");
            ui.add_space(2.0);
            ui.label(format!("MyRadio {}", env!("CARGO_PKG_VERSION")));
            ui.label(
                RichText::new("極簡跨平台網路電台播放程式 — 純 Rust(egui/eframe + symphonia + cpal)")
                    .small()
                    .weak(),
            );
            ui.label(RichText::new("授權:MIT").small().weak());
            ui.add_space(8.0);
            if ui.add(egui::Button::new("關閉").min_size(egui::vec2(80.0, 24.0))).clicked() {
                close = true;
            }
        });

    if close {
        app.settings.open = false;
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.settings.open = false;
    }
}