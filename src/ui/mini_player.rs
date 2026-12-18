//! 小型播放器面板(UI-009.F3):小型面板模式的整窗視圖 —
//! 狀態五態、電台/節目名稱、transport、音量/靜音與返回完整 UI 按鈕。
//! 文字規則沿用 UI-002.F6/AU-005.F6(`player_titles`),圖示沿用
//! UI-002.F5 向量庫;transport/狀態編碼與播放列共用 helper。

use crate::app::{MyRadioApp, PanelMode};
use crate::audio::{Command, PlayerState};
use crate::ui::{icons, player_bar, theme};
use egui::{Align2, Color32, Rect, RichText, Ui, WidgetText};

/// 左對齊子 ui(egui 0.38 的 `put` 為置中版面,不敷使用)。
fn left_align(rect: Rect) -> egui::UiBuilder {
    egui::UiBuilder::new()
        .max_rect(rect)
        .layout(egui::Layout::top_down(egui::Align::LEFT))
}

pub fn draw(app: &mut MyRadioApp, ui: &mut Ui) {
    let p = theme::palette(ui.visuals().dark_mode);
    let accent = theme::effective_accent(&app.cfg.accent_color);
    let ctx = ui.ctx().clone();

    let area = ui.available_rect_before_wrap();
    // 背景(與導航邊欄同色調)。
    ui.painter().rect_filled(area, 0.0, p.surface);

    let pad = 14.0;
    let left = area.min.x + pad;
    let text_w = area.width() - 2.0 * pad;
    let mut y = area.min.y + pad;

    // --- 第一列:狀態五態(UI-002.F3 triple 編碼)+ 右上返回按鈕 ---
    let status_y = y + 8.0;
    let (icon, text, color) = player_bar::status_triple(&app.state, &p);
    let icon_c = egui::pos2(left + 6.0, status_y);
    match icon {
        Some(ic) => icons::paint(ui.painter(), ic, icon_c, 12.0, color),
        None => {
            // 緩衝中轉弧:隨幀時間旋轉(UI-002.F3/F5)。
            let t = ctx.input(|i| i.time) as f32;
            icons::paint_spinner(ui.painter(), icon_c, 6.0, t * 4.0, color, 1.6);
        }
    }
    let status_galley = WidgetText::from(RichText::new(&text).strong().size(11.0).color(color))
        .into_galley(ui, None, text_w - 60.0, egui::FontSelection::default());
    ui.painter().galley(
        egui::pos2(left + 18.0, status_y - status_galley.size().y / 2.0),
        status_galley.clone(),
        color,
    );
    // 錯誤可重試 → [重試](UI-009.F3②)。
    if matches!(app.state, PlayerState::Error { retryable: true, .. }) {
        let rx = left + 18.0 + status_galley.size().x + 8.0;
        let btn = Rect::from_min_size(egui::pos2(rx, status_y - 9.0), egui::vec2(36.0, 18.0));
        let resp = ui.interact(btn, ui.auto_id_with("mini_retry"), egui::Sense::click());
        {
            let painter = ui.painter();
            if resp.hovered() {
                painter.rect_filled(btn, egui::CornerRadius::same(4), p.hover);
            }
            painter.rect_stroke(
                btn,
                egui::CornerRadius::same(4),
                egui::Stroke::new(1.0, p.text_weak),
                egui::StrokeKind::Outside,
            );
            painter.text(
                btn.center(),
                Align2::CENTER_CENTER,
                "重試",
                egui::FontId::proportional(10.0),
                p.text,
            );
        }
        if resp.clicked() {
            app.engine.send(Command::Retry);
        }
    }
    y += 24.0;

    // --- 第二列:電台名稱 + 節目名稱(UI-009.F3①;截斷,不 marquee)---
    // 注意:不用 `ui.put`(egui 0.38 的 put 為置中版面),改用
    // `scope_builder` + 顯式左對齊版面,保持文字靠左。
    let (name, track) = app.player_titles();
    let name_rect = Rect::from_min_size(egui::pos2(left, y), egui::vec2(text_w, 22.0));
    ui.scope_builder(left_align(name_rect), |ui| {
        ui.add(
            egui::Label::new(RichText::new(&name).strong().size(15.0).color(p.text)).truncate(),
        );
    });
    y += 24.0;
    if !track.is_empty() {
        let track_rect = Rect::from_min_size(egui::pos2(left, y), egui::vec2(text_w, 18.0));
        ui.scope_builder(left_align(track_rect), |ui| {
            ui.add(
                egui::Label::new(RichText::new(&track).size(12.0).color(p.text_weak)).truncate(),
            );
        });
    }

    // --- 第三列:transport + 音量/靜音(定底)---
    let cy = area.max.y - pad - 20.0;
    let cx = left + 16.0;
    player_bar::transport_button(
        ui,
        egui::pos2(cx, cy),
        icons::Icon::Prev,
        p,
        || app.engine.send(Command::Prev),
    );
    // 大圓形播放鍵:強調色圓底(同 UI-002.F6)。
    let play_rect = Rect::from_center_size(egui::pos2(cx + 48.0, cy), egui::vec2(40.0, 40.0));
    let play_resp = ui.interact(play_rect, ui.auto_id_with("mini_play"), egui::Sense::click());
    {
        let painter = ui.painter();
        if play_resp.hovered() {
            painter.circle_filled(play_rect.center(), 21.0, accent.gamma_multiply(1.15));
        } else {
            painter.circle_filled(play_rect.center(), 20.0, accent);
        }
        let play_icon = match &app.state {
            PlayerState::Playing | PlayerState::Buffering | PlayerState::Reconnecting { .. } => {
                icons::Icon::Pause
            }
            _ => icons::Icon::Play,
        };
        icons::paint(painter, play_icon, play_rect.center(), 16.0, Color32::BLACK);
    }
    if play_resp.clicked() {
        app.toggle_play();
    }
    play_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    player_bar::transport_button(
        ui,
        egui::pos2(cx + 96.0, cy),
        icons::Icon::Next,
        p,
        || app.engine.send(Command::Next),
    );

    // 右側:音量(AU-002)— 右對齊、不重疊:
    // 靜音鍵 28×28 恆見圓角底(確保音量圖示永遠可見);細款滑桿左側 80pt。
    let mute_rect = Rect::from_center_size(
        egui::pos2(area.max.x - pad - 14.0, cy),
        egui::vec2(28.0, 28.0),
    );
    let mute_resp = ui.interact(mute_rect, ui.auto_id_with("mini_mute"), egui::Sense::click());
    let mute_clicked = mute_resp.clicked();
    {
        let painter = ui.painter();
        let bg = if mute_resp.hovered() { p.hover } else { p.card };
        painter.rect_filled(mute_rect, egui::CornerRadius::same(7), bg);
        let mute_icon = if app.muted { icons::Icon::Muted } else { icons::Icon::Volume };
        icons::paint(painter, mute_icon, mute_rect.center(), 15.0, p.text);
    }
    mute_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    // 滑桿:`scope_builder`(非 `put` 置中版面)。注意 egui 0.38 的
    // Slider 一律按 `spacing().slider_width` 配置寬度(會超出配置矩形),
    // 故直接以該值為矩形寬,並與靜音鍵留 16pt 間隔。
    let slider_w = ui.spacing().slider_width;
    let slider_rect = Rect::from_center_size(
        egui::pos2(mute_rect.min.x - 16.0 - slider_w / 2.0, cy),
        egui::vec2(slider_w, 20.0),
    );
    let mut vol = app.volume as f32;
    let inner = ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(slider_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| ui.add(egui::Slider::new(&mut vol, 0.0..=100.0).show_value(false)),
    );
    if inner.response.changed() {
        let new_vol = vol.round() as u8;
        app.set_volume(new_vol);
        if app.muted && new_vol > 0 {
            app.set_muted(false); // 拖曳滑桿即解除靜音
        }
    }
    if mute_clicked {
        app.set_muted(!app.muted);
    }

    // --- 返回完整 UI(UI-009.F3⑤):右上角展開按鈕 ---
    let expand_rect = Rect::from_min_size(
        egui::pos2(area.max.x - pad - 26.0, status_y - 13.0),
        egui::vec2(26.0, 26.0),
    );
    let expand_resp = ui.interact(expand_rect, ui.auto_id_with("mini_expand"), egui::Sense::click());
    let expand_clicked = expand_resp.clicked();
    {
        let painter = ui.painter();
        if expand_resp.hovered() {
            painter.rect_filled(expand_rect, egui::CornerRadius::same(6), p.hover);
        }
        icons::paint(painter, icons::Icon::Expand, expand_rect.center(), 14.0, p.text);
    }
    expand_resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("返回完整 UI");
    if expand_clicked {
        app.set_panel_mode(PanelMode::Full);
    }

    // --- 動畫重繪節流(UI-006.N1):播放/緩衝中 ≤30fps ---
    if player_bar::animation_active(&app.state) {
        ctx.request_repaint_after(player_bar::REPAINT_INTERVAL);
    }
}