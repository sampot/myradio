//! Station list view (T1.16 + T1.19): tabs, rows with ★/codec tag,
//! double-click to play, right-click context menu.

use egui::{Color32, RichText, Ui};

use crate::app::{MyRadioApp, Tab};

pub fn draw(app: &mut MyRadioApp, ui: &mut Ui) {
    // Tab strip (T1.19)
    ui.horizontal(|ui| {
        for (tab, label) in [(Tab::All, "全部"), (Tab::Favorites, "我的最愛"), (Tab::Recent, "最近收聽")] {
            if ui.selectable_label(app.tab == tab, label).clicked() {
                app.tab = tab;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("🔍 搜尋").clicked() {
                app.open_search();
            }
            if ui.small_button("＋ 新增電台").clicked() {
                app.open_editor_add();
            }
        });
    });
    ui.separator();

    let stations = app.visible_stations();
    if stations.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(match app.tab {
                Tab::All => "電台庫是空的 — 點「＋ 新增電台」開始",
                Tab::Favorites => "還沒有我的最愛 — 在電台旁點 ☆ 加入",
                Tab::Recent => "還沒有收聽紀錄",
            })
            .weak());
        });
        return;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Snapshot: the context menu may mutate `app` while iterating.
            let snapshot = stations.clone();
            for s in snapshot {
                draw_row(app, ui, &s);
            }
        });
}

fn draw_row(app: &mut MyRadioApp, ui: &mut Ui, s: &crate::library::Station) {
    let is_selected = app.selected == Some(s.id);
    let is_playing = app.now_playing.as_ref().map(|n| n.id) == Some(s.id);

    ui.horizontal(|ui| {
        let tag = match (&s.codec, s.bitrate) {
            (Some(c), Some(b)) => format!("[{c}·{b}k]"),
            (Some(c), None) => format!("[{c}]"),
            _ => String::new(),
        };
        let label = if is_playing {
            RichText::new(format!("▶ {}  {tag}", s.name)).strong()
        } else {
            RichText::new(format!("♪ {}  {tag}", s.name))
        };
        let resp = ui.selectable_label(is_selected, label);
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
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        // ★ favorite toggle (FR-08)
        let star = if s.is_favorite { "★" } else { "☆" };
        if ui
            .small_button(RichText::new(star).color(Color32::from_rgb(240, 195, 60)))
            .clicked()
        {
            app.toggle_favorite(s.id, !s.is_favorite);
        }
    });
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
                .button(RichText::new("🗑 刪除").color(Color32::from_rgb(230, 77, 64)))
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