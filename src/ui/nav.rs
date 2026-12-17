//! 左側導航邊欄(UI-001.F7):全部/我的最愛/最近收聽 三項單選;
//! 選取態外觀(強調色左豎條+高亮底色+粗體)見 UI-006.F3。
//! 取代舊分頁列(UI-001.F2 已退役)。

use egui::{RichText, Ui, WidgetText};

use crate::app::{MyRadioApp, Tab};
use crate::ui::theme;

/// 導航項目定義(順序即顯示順序;UI-001.F7)。
pub fn nav_items() -> [(Tab, &'static str); 3] {
    [
        (Tab::All, "全部"),
        (Tab::Favorites, "我的最愛"),
        (Tab::Recent, "最近收聽"),
    ]
}

/// 繪製側邊欄(於左側 Panel 內呼叫)。
pub fn draw(app: &mut MyRadioApp, ui: &mut Ui) {
    let palette = theme::palette(ui.visuals().dark_mode);

    ui.add_space(10.0);
    for (tab, label) in nav_items() {
        let selected = app.tab == tab;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), egui::Sense::click());
        if response.clicked() {
            app.tab = tab;
        }

        let painter = ui.painter();
        let radius = egui::CornerRadius::same(6);
        if selected {
            painter.rect_filled(rect, radius, palette.card);
            // 選取態:左緣強調色豎條(UI-006.F3)。
            let bar = egui::Rect::from_min_size(
                rect.min + egui::vec2(6.0, 8.0),
                egui::vec2(3.0, rect.height() - 16.0),
            );
            painter.rect_filled(bar, egui::CornerRadius::same(2), theme::effective_accent(""));
        } else if response.hovered() {
            painter.rect_filled(rect, radius, palette.hover);
        }

        // 文字:選取態粗體+主色,否則次要色(UI-006.F3)。
        let color = if selected { palette.text } else { palette.text_weak };
        let mut rt = RichText::new(label).color(color);
        if selected {
            rt = rt.strong();
        }
        let galley = WidgetText::from(rt)
            .into_galley(ui, None, rect.width() - 24.0, egui::FontSelection::default());
        painter.galley(
            egui::pos2(rect.min.x + 20.0, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
    }

    // 底部動作:搜尋/新增(自舊 tab 列移入邊欄)。
    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        ui.add_space(8.0);
        if nav_button(ui, "🔍 搜尋電台").clicked() {
            app.open_search();
        }
        if nav_button(ui, "＋ 新增電台").clicked() {
            app.open_editor_add();
        }
        ui.add_space(8.0);
    });
}

fn nav_button(ui: &mut Ui, label: &str) -> egui::Response {
    let palette = theme::palette(ui.visuals().dark_mode);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, egui::CornerRadius::same(6), palette.hover);
    }
    let galley = WidgetText::from(RichText::new(label).color(palette.text_weak))
        .into_galley(ui, None, rect.width() - 24.0, egui::FontSelection::default());
    painter.galley(
        egui::pos2(rect.min.x + 20.0, rect.center().y - galley.size().y / 2.0),
        galley.clone(),
        palette.text_weak,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// spec: UI-001.F7(導航三項單選;標籤與舊分頁一致)
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_001_f7_nav_items_cover_three_tabs() {
        let items = nav_items();
        let tabs: Vec<_> = items.iter().map(|(t, _)| *t).collect();
        assert_eq!(tabs, vec![Tab::All, Tab::Favorites, Tab::Recent]);
        let labels: Vec<_> = items.iter().map(|(_, l)| *l).collect();
        assert_eq!(labels, vec!["全部", "我的最愛", "最近收聽"]);
    }
}