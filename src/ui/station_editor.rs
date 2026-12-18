//! Add/edit station dialog (UI-003): name + stream URL with validation
//! (scheme check, duplicates via the repo → UI-003.F2/LI-001.F3).
//! 標籤與提示用日常語言、無格式注意事項(UI-008.F1/F3)。

use crate::app::MyRadioApp;
use egui::RichText;

pub fn draw(app: &mut MyRadioApp, ctx: &egui::Context) {
    if !app.editor.open {
        return;
    }

    let mut close = false;
    let mut save = false;

    egui::Window::new(match app.editor.editing {
        None => "新增電台",
        Some(_) => "編輯電台",
    })
    .collapsible(false)
    .resizable(false)
    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
    .default_width(420.0)
    .show(ctx, |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("名稱");
            ui.add(egui::TextEdit::singleline(&mut app.editor.name).desired_width(300.0).hint_text("電台名稱"));
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("串流網址");
            ui.add(
                egui::TextEdit::singleline(&mut app.editor.url)
                    .desired_width(300.0)
                    .hint_text("https://…(電台串流網址)"),
            );
        });
        // UI-008.F3:不顯示格式支援注意事項(格式屬程式內部事項;
        // 舊「MVP 支援 ICY MP3/AAC…」文字與 AU-008.F6/AU-009 現況矛盾,移除)。
        if let Some(err) = &app.editor.error {
            ui.add_space(4.0);
            ui.colored_label(crate::ui::theme::semantic::ERROR, RichText::new(format!("⚠ {err}")));
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new("儲存").min_size(egui::vec2(80.0, 24.0))).clicked() {
                save = true;
            }
            if ui.add(egui::Button::new("取消").min_size(egui::vec2(80.0, 24.0))).clicked() {
                close = true;
            }
        });
    });

    // UI-005.F1:ESC 關閉(與「取消」同語義:丟棄未儲存輸入)。
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }

    if save && app.save_editor() {
        close = true; // save_editor() reloaded the list and cleared errors on success
    }
    if close {
        app.editor.open = false;
    }
}
