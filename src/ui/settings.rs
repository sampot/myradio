//! Settings dialog (FR-12 P0 / T3.1): close behavior, buffer target,
//! about section. Changes apply immediately and persist on each edit.

use crate::app::MyRadioApp;
use egui::RichText;

pub fn draw(app: &mut MyRadioApp, ctx: &egui::Context) {
    if !app.settings.open {
        return;
    }

    let mut close = false;

    // 重綁擷取(SY-002.F4):全域登記已暫停,視窗按鍵即為新綁定。
    let was_capturing = app.hotkey_capture.is_some();
    if let Some(action) = app.hotkey_capture.clone() {
        let events: Vec<egui::Event> = ctx.input(|i| i.events.clone());
        if let Some((key, mods)) = crate::hotkeys::extract_key_press(&events) {
            if key == egui::Key::Escape {
                app.cancel_hotkey_capture();
            } else {
                match crate::hotkeys::binding_from_capture(key, mods) {
                    Ok(hk) => app.commit_hotkey_capture(&action, hk),
                    Err(crate::hotkeys::CaptureError::UnsupportedKey) => {
                        app.hotkey_msg = Some("此按鍵不支援,請按其他鍵(Esc 取消)".into());
                    }
                    Err(crate::hotkeys::CaptureError::NoModifiers) => {
                        app.hotkey_msg = Some("至少需要一個修飾鍵(⌘/Ctrl/Alt/Shift)".into());
                    }
                }
            }
        }
    }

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
            // 開機啟動(SY-011.F1)
            let mut as_on = app.cfg.autostart;
            if ui.checkbox(&mut as_on, "開機啟動(登入時執行)").changed() {
                app.set_autostart(as_on);
            }
            if let Some(msg) = app.autostart_msg.clone() {
                ui.label(RichText::new(msg).small().weak());
            }
            ui.add_space(8.0);

            // --- 外觀 (UI-004.F3/F4) ---
            ui.strong("外觀");
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                for (key, label) in [("system", "跟隨系統"), ("dark", "深色"), ("light", "淺色")] {
                    if ui.radio(app.cfg.theme == key, label).clicked() {
                        app.set_theme(key);
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("強調色:");
                if ui.small_button("預設").clicked() {
                    app.set_accent("");
                }
                for (key, label, rgb) in crate::ui::theme::ACCENT_PRESETS {
                    let selected = app.cfg.accent_color == key;
                    let mut btn = egui::Button::new("")
                        .fill(egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
                        .min_size(egui::vec2(18.0, 18.0));
                    if selected {
                        btn = btn.stroke(egui::Stroke::new(2.0, egui::Color32::GRAY));
                    }
                    if ui.add(btn).clicked() {
                        app.set_accent(key);
                    }
                    ui.label(RichText::new(label).small());
                }
            });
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

            // --- 電台資料庫 (v0.2.0) ---
            ui.strong("電台資料庫");
            ui.add_space(2.0);
            let mut auto = app.cfg.rb_auto_sync;
            if ui.checkbox(&mut auto, format!("自動更新(啟動時檢查,超過 {} 天重新同步)", app.cfg.rb_sync_days)).changed() {
                app.set_rb_auto_sync(auto);
            }
            ui.horizontal(|ui| {
                match &app.rb_sync.status {
                    crate::app::RbSyncStatus::Syncing { rows } => {
                        ui.colored_label(
                            egui::Color32::from_rgb(89, 140, 242),
                            format!("⏳ 同步中…已下載 {rows} 筆"),
                        );
                    }
                    crate::app::RbSyncStatus::Seeding { rows } => {
                        ui.colored_label(
                            egui::Color32::from_rgb(89, 140, 242),
                            format!("⏳ 匯入初始資料…已匯入 {rows} 筆"),
                        );
                    }
                    crate::app::RbSyncStatus::Err(e) => {
                        ui.colored_label(
                            egui::Color32::from_rgb(230, 77, 64),
                            egui::RichText::new(format!("⚠ 同步失敗:{e}")).small(),
                        );
                    }
                    crate::app::RbSyncStatus::Idle => {
                        match app.rb_info {
                            Some(i) => {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "已同步:{} · {} 筆",
                                        crate::search::localdb::format_date(i.synced_at),
                                        i.row_count
                                    ))
                                    .small()
                                    .weak(),
                                );
                            }
                            None => {
                                ui.label(egui::RichText::new("尚未同步(搜尋暫時使用遠端)").small().weak());
                            }
                        }
                    }
                }
                if !app.rb_sync.status.is_busy() && ui.small_button("立即更新").clicked() {
                    app.start_rb_sync();
                }
            });
            ui.label(
                RichText::new("搜尋使用本地資料庫,僅同步時連線 radio-browser.info")
                    .small()
                    .weak(),
            );
            ui.add_space(8.0);

            // --- 電台清單 (LI-003) ---
            ui.strong("電台清單");
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if ui.button("匯出清單…").clicked() {
                    app.export_stations();
                }
                if ui.button("匯入清單…").clicked() {
                    app.import_stations();
                }
            });
            ui.horizontal(|ui| {
                ui.label("衝突時:");
                use crate::library::portable::ImportStrategy;
                let skip = app.import_strategy == ImportStrategy::SkipDuplicates;
                if ui.radio(skip, "跳過重複").clicked() && !skip {
                    app.set_import_strategy(ImportStrategy::SkipDuplicates);
                }
                if ui.radio(!skip, "覆蓋既有").clicked() && skip {
                    app.set_import_strategy(ImportStrategy::Overwrite);
                }
            });
            if let Some(msg) = app.portable_msg.clone() {
                ui.add_space(4.0);
                ui.label(RichText::new(msg).small());
            }
            ui.add_space(8.0);

            // --- 快捷鍵 (SY-002.F4/F5) ---
            ui.strong("快捷鍵");
            ui.add_space(2.0);
            for (action, label, display) in app.hotkey_bindings_display() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&label).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let capturing = app.hotkey_capture.as_deref() == Some(action.as_str());
                        if ui
                            .small_button(if capturing { "擷取中…" } else { "重新綁定" })
                            .clicked()
                            && !capturing
                        {
                            app.start_hotkey_capture(&action);
                        }
                        ui.label(RichText::new(if capturing {
                            "按下新快捷鍵…(Esc 取消)".to_string()
                        } else {
                            display
                        })
                        .monospace());
                    });
                });
            }
            if ui.small_button("恢復預設").clicked() {
                app.reset_hotkeys();
            }
            if let Some(msg) = app.hotkey_msg.clone() {
                ui.label(RichText::new(msg).small().weak());
            }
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
            ui.label(RichText::new("電台資料:radio-browser.info(社群維護)").small().weak());
            ui.add_space(8.0);
            if ui.add(egui::Button::new("關閉").min_size(egui::vec2(80.0, 24.0))).clicked() {
                close = true;
            }
        });

    if close {
        app.settings.open = false;
    }
    // 擷取中的 Esc 用於取消重綁,不關閉視窗。
    if !was_capturing && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.settings.open = false;
    }
}