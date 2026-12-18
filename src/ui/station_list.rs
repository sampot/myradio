//! Station list view (UI-001):卡片化清單列(UI-006.F7)、空狀態
//! (UI-006.F4)、雙擊播放、右鍵選單。導航在左側邊欄(UI-001.F7)。

use egui::{RichText, Ui, WidgetText};

use crate::app::{MyRadioApp, Tab};
use crate::ui::theme;

/// 我的最愛星色(金色)。
use theme::semantic::FAVORITE as FAVORITE_GOLD;

pub fn draw(app: &mut MyRadioApp, ui: &mut Ui) {
    // 導航已移至左側邊欄(UI-001.F7,src/ui/nav.rs);此處僅繪清單。
    let stations = app.visible_stations();
    if stations.is_empty() {
        draw_empty(ui, app.tab);
        return;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Snapshot: the context menu may mutate `app` while iterating.
            let snapshot = stations.clone();
            for s in snapshot {
                draw_row(app, ui, &s);
                ui.add_space(2.0);
            }
        });
}

/// 空狀態(UI-006.F4):置中圖示 + 放大主文案 + 次要說明。
fn draw_empty(ui: &mut Ui, tab: Tab) {
    let p = theme::palette(ui.visuals().dark_mode);
    ui.add_space(72.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("📻").size(44.0));
        let (main, sub) = empty_state(tab);
        ui.add_space(14.0);
        ui.label(RichText::new(main).size(17.0));
        ui.add_space(4.0);
        ui.label(RichText::new(sub).color(p.text_weak));
    });
}

/// 空狀態文案(UI-006.F4):(主文案, 說明)。
pub fn empty_state(tab: Tab) -> (&'static str, &'static str) {
    match tab {
        Tab::All => ("電台庫是空的", "點左側「＋ 新增電台」開始,或用「搜尋電台」尋找Station"),
        Tab::Favorites => ("還沒有我的最愛", "在電台列右側點 ☆ 即可加入我的最愛"),
        Tab::Recent => ("還沒有收聽紀錄", "收聽過的電台會顯示在這裡"),
    }
}

/// 類型標籤 pill badge 文字(UI-006.F7):逗號分隔取前 3 個非空標籤、以
/// 「/」連接;超過 24 字元截斷加省略號;無標籤回傳空字串(不顯示徽章)。
/// codec/位元率不再顯示(UI-008.F1)。
pub fn tag_badge(tags: Option<&str>) -> String {
    const MAX_CHARS: usize = 24;
    let joined = tags
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .take(3)
        .collect::<Vec<_>>()
        .join("/");
    if joined.chars().count() > MAX_CHARS {
        let truncated: String = joined.chars().take(MAX_CHARS).collect();
        format!("{truncated}…")
    } else {
        joined
    }
}

/// 卡片化清單列(UI-006.F7):圓角、hover 底色、播放中左緣強調色
/// 豎條、類型標籤 pill badge;單擊選取、雙擊播放、右鍵選單、★ 收藏。
fn draw_row(app: &mut MyRadioApp, ui: &mut Ui, s: &crate::library::Station) {
    let is_selected = app.selected == Some(s.id);
    let is_playing = app.now_playing.as_ref().map(|n| n.id) == Some(s.id);
    let p = theme::palette(ui.visuals().dark_mode);

    let (row_rect, resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::click());
    let painter = ui.painter();
    let radius = egui::CornerRadius::same(8);
    if is_selected || is_playing {
        painter.rect_filled(row_rect, radius, p.card);
    } else if resp.hovered() {
        painter.rect_filled(row_rect, radius, p.hover);
    }
    if is_playing {
        // 播放中:左緣強調色豎條(UI-006.F2)。
        let bar = egui::Rect::from_min_size(
            row_rect.min + egui::vec2(4.0, 10.0),
            egui::vec2(3.0, row_rect.height() - 20.0),
        );
        painter.rect_filled(bar, egui::CornerRadius::same(2), theme::effective_accent(""));
    }

    // 封面(UI-007.F1):36px,左緣;無 texture 時繪字母頭像 fallback。
    app.ensure_cover(s);
    let cover = app.cover_store.get(s.id);
    let cover_rect = egui::Rect::from_min_size(
        egui::pos2(row_rect.min.x + 10.0, row_rect.center().y - 18.0),
        egui::vec2(36.0, 36.0),
    );
    crate::ui::covers::paint_cover(ui, cover_rect, cover.as_ref(), &s.name);

    // ★ 收藏切換(列右側;列後配置 → 點擊優先於列)。未收藏時僅 hover
    // 顯現(UI-006.F5);已收藏恆显。
    let star_center = egui::pos2(row_rect.max.x - 26.0, row_rect.center().y);
    let star_rect = egui::Rect::from_center_size(star_center, egui::vec2(28.0, 28.0));
    let star_id = ui.auto_id_with(("fav", s.id));
    let star_resp = ui.interact(star_rect, star_id, egui::Sense::click());
    if s.is_favorite || resp.hovered() || star_resp.hovered() {
        let star = if s.is_favorite { "★" } else { "☆" };
        painter.text(
            star_center,
            egui::Align2::CENTER_CENTER,
            star,
            egui::FontId::proportional(15.0),
            FAVORITE_GOLD,
        );
    }
    if star_resp.clicked() {
        app.toggle_favorite(s.id, !s.is_favorite);
    }

    // 電台名稱:播放中 → 強調色;否則主色。
    let name_color = if is_playing {
        theme::effective_accent("")
    } else {
        p.text
    };
    let name_galley = WidgetText::from(RichText::new(&s.name).color(name_color))
        .into_galley(ui, None, row_rect.width() - 160.0, egui::FontSelection::default());
    let name_pos = egui::pos2(row_rect.min.x + 56.0, row_rect.center().y - name_galley.size().y / 2.0);
    painter.galley(name_pos, name_galley.clone(), name_color);

    // 類型標籤 pill badge(名稱右側,描邊圓角;UI-006.F7)。
    let badge = tag_badge(s.tags.as_deref());
    if !badge.is_empty() {
        let badge_galley = WidgetText::from(RichText::new(&badge).size(11.0).color(p.text_weak))
            .into_galley(ui, None, 160.0, egui::FontSelection::default());
        let pad = egui::vec2(7.0, 3.0);
        let badge_rect = egui::Rect::from_min_size(
            egui::pos2(name_pos.x + name_galley.size().x + 12.0, row_rect.center().y - badge_galley.size().y / 2.0 - pad.y),
            badge_galley.size() + pad * 2.0,
        );
        painter.rect_stroke(
            badge_rect,
            egui::CornerRadius::same(255),
            egui::Stroke::new(1.0, p.text_weak),
            egui::StrokeKind::Outside,
        );
        painter.galley(badge_rect.min + pad, badge_galley, p.text_weak);
    }

    if resp.clicked() {
        app.selected = Some(s.id);
    }
    if resp.double_clicked() {
        app.play_station(s);
    }
    if resp.secondary_clicked() {
        app.context_menu = Some(s.id);
        app.selected = Some(s.id);
    }
    if resp.hovered() || star_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

/// Right-click context menu (T1.16): drawn as a floating panel at the last
/// pointer position; any primary click elsewhere or the actions close it.
pub fn draw_context_menu(app: &mut MyRadioApp, ctx: &egui::Context) {
    let Some(id) = app.context_menu else { return };

    // Close on click outside / Escape.
    let clicked_elsewhere = ctx.input(|i| i.pointer.primary_clicked() || i.key_pressed(egui::Key::Escape));

    let pos = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.latest_pos()));
    let Some(pos) = pos else {
        app.context_menu = None;
        return;
    };

    // The opening secondary click must not immediately close the menu.
    let just_opened = ctx.input(|i| i.pointer.secondary_clicked());

    let mut close = false;
    let mut action: Option<CtxAction> = None;

    egui::Window::new("ctx_menu")
        .id(egui::Id::unique("station_ctx"))
        .fixed_pos(pos + egui::vec2(4.0, 4.0))
        .resizable(false)
        .collapsible(false)
        .title_bar(false)
        .default_width(140.0)
        .show(ctx, |ui| {
            if ui.button("▶ 播放").clicked() {
                action = Some(CtxAction::Play);
                close = true;
            }
            let fav = app.station_by_id(id).map(|s| s.is_favorite).unwrap_or(false);
            if ui.button(if fav { "☆ 移除我的最愛" } else { "★ 加入我的最愛" }).clicked() {
                action = Some(CtxAction::Favorite(!fav));
                close = true;
            }
            if ui.button("✎ 編輯…").clicked() {
                action = Some(CtxAction::Edit);
                close = true;
            }
            ui.separator();
            if ui
                .button(RichText::new("🗑 刪除").color(theme::semantic::ERROR))
                .clicked()
            {
                action = Some(CtxAction::Delete);
                close = true;
            }
        });

    if close {
        app.context_menu = None;
        match action {
            Some(CtxAction::Play) => {
                if let Some(s) = app.station_by_id(id) {
                    app.play_station(&s);
                }
            }
            Some(CtxAction::Favorite(fav)) => app.toggle_favorite(id, fav),
            Some(CtxAction::Edit) => app.open_editor_edit(id),
            Some(CtxAction::Delete) => app.delete_station(id),
            None => {}
        }
    } else if clicked_elsewhere && !just_opened {
        app.context_menu = None;
    }
}

enum CtxAction {
    Play,
    Favorite(bool),
    Edit,
    Delete,
}

// spec: UI-006.F7(類型標籤徽章:逗號分隔取前 3 個以「/」連接;無標籤為空;過長截斷)
// spec: UI-006.F4(空狀態主文案與說明)
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_006_f7_tag_badge_text() {
        // 逗號分隔取前 3 個、以「/」連接。
        assert_eq!(tag_badge(Some("jazz,smooth jazz,rock,pop")), "jazz/smooth jazz/rock");
        assert_eq!(tag_badge(Some("jazz")), "jazz");
        // 空值/空白/空元素 → 空字串(不顯示徽章)。
        assert_eq!(tag_badge(Some("  ")), "");
        assert_eq!(tag_badge(None), "");
        assert_eq!(tag_badge(Some("jazz,,rock")), "jazz/rock");
        // 過長截斷(上限 24 字元 + 省略號)。
        let long = tag_badge(Some(&"a".repeat(32)));
        assert_eq!(long.chars().count(), 25, "截斷後應為 24 字元 + …:{long}");
        assert!(long.ends_with('…'), "應以省略號結尾:{long}");
    }

    #[test]
    fn ui_006_f4_empty_state_copies() {
        for tab in [Tab::All, Tab::Favorites, Tab::Recent] {
            let (main, sub) = empty_state(tab);
            assert!(!main.is_empty() && !sub.is_empty(), "{tab:?} 空狀態文案應齊備");
        }
    }
}