//! Player bar (UI-002.F6):三段式版面 — 左:封面+電台名/狀態五態;
//! 中:上一台/大圓形播放鍵/下一台(向量圖示,UI-002.F5);右:音量。
//! 播放中:LIVE 徽章+等化器動畫(UI-006.F5,僅播放/緩衝中運行,UI-006.N1)。

use crate::app::MyRadioApp;
use crate::audio::{Command, PlayerState};
use crate::ui::{icons, theme};
use egui::{Align2, Color32, Rect, RichText, Ui, WidgetText};

/// 動畫是否運行(UI-006.N1):僅播放/緩衝中;停止/暫停/重連/錯誤不跑。
pub fn animation_active(state: &PlayerState) -> bool {
    matches!(state, PlayerState::Playing | PlayerState::Buffering)
}

/// 播放列重繪節流(UI-006.N1):動畫 ≤30fps。
pub(crate) const REPAINT_INTERVAL: std::time::Duration = std::time::Duration::from_millis(33);

/// 狀態五態 triple 編碼(UI-002.F3):(圖示, 文字, 顏色);緩衝中圖示
/// 為 None(轉弧 spinner,隨幀時間旋轉)。播放列與小型面板共用。
pub(crate) fn status_triple(
    state: &PlayerState,
    p: &theme::Palette,
) -> (Option<icons::Icon>, String, Color32) {
    match state {
        PlayerState::Stopped => (Some(icons::Icon::Stop), "停止".into(), p.text_weak),
        // 緩衝中:轉弧(None = spinner),隨幀時間旋轉(UI-002.F3/F5)。
        PlayerState::Buffering => (None, "緩衝中…".into(), theme::semantic::INFO),
        PlayerState::Playing => (Some(icons::Icon::Play), "播放中".into(), theme::semantic::PLAYING),
        PlayerState::Paused => (Some(icons::Icon::Pause), "暫停".into(), p.text_weak),
        PlayerState::Reconnecting { attempt } => (
            Some(icons::Icon::Reconnect),
            format!("重連中(第 {attempt} 次)"),
            theme::semantic::WARN,
        ),
        PlayerState::Error { message, .. } => (
            Some(icons::Icon::Error),
            message.clone(),
            theme::semantic::ERROR,
        ),
    }
}

pub fn draw(app: &mut MyRadioApp, ui: &mut Ui) {
    let p = theme::palette(ui.visuals().dark_mode);
    let accent = theme::effective_accent(&app.cfg.accent_color);
    let ctx = ui.ctx().clone();

    let w = ui.available_width();
    let (bar, _) = ui.allocate_exact_size(egui::vec2(w, 68.0), egui::Sense::hover());
    {
        // 頂端分隔線。
        let painter = ui.painter();
        painter.rect_filled(Rect::from_min_size(bar.min, egui::vec2(w, 1.0)), 0.0, p.card);
    }

    // --- 左段:封面(UI-007.F1)---
    let cover_size = 46.0;
    let cover_center = egui::pos2(bar.min.x + 14.0 + cover_size / 2.0, bar.center().y);
    let cover_rect = Rect::from_center_size(cover_center, egui::vec2(cover_size, cover_size));
    let station = app
        .now_playing
        .as_ref()
        .and_then(|n| app.stations.iter().find(|s| s.id == n.id).cloned());
    if let Some(s) = &station {
        app.ensure_cover(s);
    }
    let cover = station.as_ref().and_then(|s| app.cover_store.get(s.id));
    match (&station, cover.as_ref()) {
        (Some(s), c) => crate::ui::covers::paint_cover(ui, cover_rect, c, &s.name),
        (None, _) => {
            let painter = ui.painter();
            painter.circle_filled(cover_center, cover_size / 2.0, p.card);
            icons::paint(painter, icons::Icon::Note, cover_center, 20.0, p.text_weak);
        }
    }

    // --- 左段文字:兩行(名稱+meta / 狀態五態)---
    let text_x = cover_rect.max.x + 12.0;
    let text_avail = 300.0f32.clamp(120.0, (bar.max.x - 340.0 - text_x).max(120.0));
    let (name, meta) = app.player_titles();
    let name_area = Rect::from_min_size(
        egui::pos2(text_x, bar.center().y - 22.0),
        egui::vec2(text_avail, 20.0),
    );
    draw_name_line(app, ui, name_area, &name, &meta, &p);
    draw_status_line(app, ui, bar.center().y + 12.0, text_x, &p, accent, &ctx);

    // --- 中段:transport(UI-002.F5 向量圖示)---
    let cx = bar.center().x;
    let cy = bar.center().y;
    transport_button(ui, egui::pos2(cx - 52.0, cy), icons::Icon::Prev, p, || app.engine.send(Command::Prev));
    // 大圓形播放鍵:強調色圓底(UI-002.F4)。
    let play_rect = Rect::from_center_size(egui::pos2(cx, cy), egui::vec2(44.0, 44.0));
    let play_id = ui.auto_id_with("play");
    let play_resp = ui.interact(play_rect, play_id, egui::Sense::click());
    let play_hovered = play_resp.hovered();
    {
        let painter = ui.painter();
        if play_hovered {
            painter.circle_filled(play_rect.center(), 23.0, accent.gamma_multiply(1.15));
        } else {
            painter.circle_filled(play_rect.center(), 22.0, accent);
        }
        let play_icon = match &app.state {
            PlayerState::Playing | PlayerState::Buffering | PlayerState::Reconnecting { .. } => {
                icons::Icon::Pause
            }
            _ => icons::Icon::Play,
        };
        icons::paint(painter, play_icon, play_rect.center(), 18.0, Color32::BLACK);
    }
    if play_resp.clicked() {
        app.toggle_play();
    }
    play_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    transport_button(ui, egui::pos2(cx + 52.0, cy), icons::Icon::Next, p, || app.engine.send(Command::Next));

    // --- 右段:小型面板切換 + 靜音 + 音量(細款)---
    // 小型面板切換按鈕(UI-009.F2):切到小型播放器面板。
    let compact_rect = Rect::from_center_size(
        egui::pos2(bar.max.x - 28.0, cy),
        egui::vec2(28.0, 28.0),
    );
    let compact_resp =
        ui.interact(compact_rect, ui.auto_id_with("compact_panel"), egui::Sense::click());
    let compact_clicked = compact_resp.clicked();
    {
        let painter = ui.painter();
        if compact_resp.hovered() {
            painter.rect_filled(compact_rect, egui::CornerRadius::same(6), p.hover);
        }
        icons::paint(painter, icons::Icon::Compact, compact_rect.center(), 15.0, p.text);
    }
    compact_resp
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("小型面板");

    let mute_rect = Rect::from_center_size(
        egui::pos2(bar.max.x - 62.0, cy),
        egui::vec2(28.0, 28.0),
    );
    let mute_id = ui.auto_id_with("mute");
    let mute_resp = ui.interact(mute_rect, mute_id, egui::Sense::click());
    let mute_hovered = mute_resp.hovered();
    let mute_clicked = mute_resp.clicked();
    {
        let painter = ui.painter();
        if mute_hovered {
            painter.rect_filled(mute_rect, egui::CornerRadius::same(6), p.hover);
        }
        let mute_icon = if app.muted { icons::Icon::Muted } else { icons::Icon::Volume };
        icons::paint(painter, mute_icon, mute_rect.center(), 15.0, p.text);
    }
    if mute_clicked {
        app.set_muted(!app.muted);
    }
    mute_resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let slider_w = 120.0;
    let slider_rect = Rect::from_center_size(
        egui::pos2(mute_rect.min.x - 10.0 - slider_w / 2.0, cy),
        egui::vec2(slider_w, 20.0),
    );
    let mut vol = app.volume as f32;
    let slider_resp = ui.put(
        slider_rect,
        egui::Slider::new(&mut vol, 0.0..=100.0).show_value(false),
    );
    if slider_resp.changed() {
        let new_vol = vol.round() as u8;
        app.set_volume(new_vol);
        if app.muted && new_vol > 0 {
            app.set_muted(false); // dragging the slider unmutes
        }
    }
    if compact_clicked {
        app.set_panel_mode(crate::app::PanelMode::Mini);
    }

    // --- 動畫重繪節流(UI-006.N1):播放中 ≤30fps ---
    if animation_active(&app.state) {
        ctx.request_repaint_after(REPAINT_INTERVAL);
    }
    ui.add_space(8.0);
}

/// 第一行:電台名稱(粗體)+ 曲目(超寬時 marquee,UI-002.F2/F6;
/// 無曲目時僅名稱 — AU-005.F6,不顯示 codec/位元率)。
fn draw_name_line(
    app: &mut MyRadioApp,
    ui: &mut Ui,
    area: Rect,
    name: &str,
    meta: &str,
    p: &theme::Palette,
) {
    let x = area.min.x;
    let y = area.center().y;
    let avail = area.width();
    let name_galley = WidgetText::from(RichText::new(name).strong().color(p.text))
        .into_galley(ui, None, avail, egui::FontSelection::default());
    if meta.is_empty() {
        ui.painter().galley(egui::pos2(x, y - name_galley.size().y / 2.0), name_galley, p.text);
        return;
    }
    let full = format!("{name} — {meta}");
    let meta_galley = WidgetText::from(RichText::new(&full).color(p.text_weak))
        .into_galley(ui, None, avail * 3.0, egui::FontSelection::default());
    if meta_galley.size().x <= avail - name_galley.size().x {
        // 放得下:名稱粗體 + meta 弱色。
        let name_w = name_galley.size().x;
        let painter = ui.painter();
        painter.galley(egui::pos2(x, y - name_galley.size().y / 2.0), name_galley, p.text);
        painter.text(
            egui::pos2(x + name_w + 8.0, y),
            Align2::LEFT_CENTER,
            &full,
            egui::FontId::proportional(12.0),
            p.text_weak,
        );
    } else {
        // Marquee(UI-002.F2):整行由右向左捲動,裁切於文字區。
        let rect = Rect::from_min_size(egui::pos2(x, y - 9.0), egui::vec2(avail, 18.0));
        ui.allocate_rect(rect, egui::Sense::hover());
        let offset = app.marquee_x(&full, meta_galley.size().x, avail);
        let painter = ui.painter().with_clip_rect(rect);
        painter.galley(rect.min + egui::vec2(offset, -1.0), meta_galley, p.text_weak);
    }
}

/// 第二行:狀態五態 triple 編碼(UI-002.F3)+ LIVE 徽章 + 等化器(UI-006.F5)。
fn draw_status_line(
    app: &mut MyRadioApp,
    ui: &mut Ui,
    y: f32,
    x: f32,
    p: &theme::Palette,
    accent: Color32,
    ctx: &egui::Context,
) {
    let (icon, text, color) = status_triple(&app.state, p);
    // 向量圖示(UI-002.F5)+ 文字(triple 編碼維持,F3)。
    let painter = ui.painter();
    let icon_w = 12.0;
    let icon_center = egui::pos2(x + icon_w / 2.0, y);
    match icon {
        Some(ic) => icons::paint(painter, ic, icon_center, icon_w, color),
        None => {
            let t = ctx.input(|i| i.time) as f32;
            icons::paint_spinner(painter, icon_center, icon_w / 2.0, t * 4.0, color, 1.6);
        }
    }
    let text_x = x + icon_w + 6.0;
    let galley = WidgetText::from(RichText::new(&text).strong().color(color))
        .into_galley(ui, None, 260.0, egui::FontSelection::default());
    painter.galley(egui::pos2(text_x, y - galley.size().y / 2.0), galley.clone(), color);
    let mut cursor_x = text_x + galley.size().x + 10.0;

    // 錯誤可重試 → [重試] 按鈕。
    if matches!(app.state, PlayerState::Error { retryable: true, .. }) {
        let btn_rect = Rect::from_min_size(egui::pos2(cursor_x, y - 10.0), egui::vec2(40.0, 20.0));
        let resp = ui.interact(btn_rect, ui.auto_id_with("retry"), egui::Sense::click());
        {
            let painter = ui.painter();
            if resp.hovered() {
                painter.rect_filled(btn_rect, egui::CornerRadius::same(4), p.hover);
            }
            painter.rect_stroke(btn_rect, egui::CornerRadius::same(4), egui::Stroke::new(1.0, p.text_weak), egui::StrokeKind::Outside);
            painter.text(btn_rect.center(), Align2::CENTER_CENTER, "重試", egui::FontId::proportional(11.0), p.text);
        }
        if resp.clicked() {
            app.engine.send(Command::Retry);
        }
        cursor_x = btn_rect.max.x + 10.0;
    }

    // LIVE 徽章 + 等化器(UI-006.F5):僅播放中。
    if matches!(app.state, PlayerState::Playing) {
        let badge_rect = Rect::from_min_size(egui::pos2(cursor_x, y - 8.0), egui::vec2(38.0, 16.0));
        let t = ctx.input(|i| i.time) as f32;
        let painter = ui.painter();
        painter.rect_filled(badge_rect, egui::CornerRadius::same(8), theme::semantic::PLAYING);
        painter.text(badge_rect.center(), Align2::CENTER_CENTER, "LIVE", egui::FontId::proportional(10.0), Color32::BLACK);
        // 等化器:4 根竖條,正弦驅動;時間來自幀計時(UI-006.N1 節流見 draw)。
        for (i, phase) in [0.0f32, 1.1, 2.2, 3.3].into_iter().enumerate() {
            let h = 4.0 + 8.0 * (0.5 + 0.5 * (t * 5.0 + phase).sin());
            let bx = badge_rect.max.x + 8.0 + i as f32 * 5.0;
            painter.rect_filled(
                Rect::from_min_size(egui::pos2(bx, y + 7.0 - h), egui::vec2(3.0, h)),
                egui::CornerRadius::same(1),
                accent,
            );
        }
    }
}

/// 上一台/下一台純圖示按鈕(向量圖示,UI-002.F5;hover 底)。
/// 播放列與小型面板(UI-009.F3)共用。
pub(crate) fn transport_button(
    ui: &mut Ui,
    center: egui::Pos2,
    icon: icons::Icon,
    p: theme::Palette,
    action: impl FnOnce(),
) {
    let rect = Rect::from_center_size(center, egui::vec2(36.0, 36.0));
    let id = ui.auto_id_with(icon.slug());
    let resp = ui.interact(rect, id, egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(6), p.hover);
    }
    icons::paint(ui.painter(), icon, rect.center(), 15.0, p.text);
    if resp.clicked() {
        action();
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
}

// spec: UI-006.N1(動畫僅播放/緩衝中運行;停止/錯誤不重繪)
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_006_n1_animation_only_when_active() {
        assert!(animation_active(&PlayerState::Playing));
        assert!(animation_active(&PlayerState::Buffering));
        assert!(!animation_active(&PlayerState::Stopped));
        assert!(!animation_active(&PlayerState::Paused));
        assert!(!animation_active(&PlayerState::Reconnecting { attempt: 1 }));
    }
}