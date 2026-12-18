//! Radio Browser search panel (FR-07 / T2.4–T2.5): keyword + filters,
//! debounced 300 ms auto-search, paged results, one-click import with
//! stationuuid dedupe. v0.2.0: results come from the local mirror database;
//! the network is only used for syncing (status line below the filters).

use crate::app::{MyRadioApp, RbSyncStatus, SearchStatus, SEARCH_PAGE};
use crate::search::{localdb, SearchParams};
use egui::RichText;

pub fn draw(app: &mut MyRadioApp, ctx: &egui::Context) {
    if !app.search.open {
        return;
    }

    let mut close = false;
    // Row index to import this frame.
    let mut import: Option<usize> = None;
    let mut load_more = false;

    egui::Window::new("搜尋電台(Radio Browser)")
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_size([680.0, 480.0])
        .show(ctx, |ui| {
            // --- filters ---
            // SR-001.F1(2026-12-18 修訂):國家/語言為選單(SR-001.F7,選項
            // 來自本地鏡像庫);codec 篩選移除(鏡像僅含可播格式,SR-002.F9)。
            ui.horizontal(|ui| {
                ui.label("關鍵字");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut app.search.query)
                            .desired_width(180.0)
                            .hint_text("電台名稱…"),
                    )
                    .changed()
                {
                    app.search_touched();
                }
                ui.label("國家");
                if app.search.country_options.is_empty() {
                    // 本地庫未就緒:降級自由輸入(現行行為)。
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut app.search.country)
                                .desired_width(120.0),
                        )
                        .changed()
                    {
                        app.search_touched();
                    }
                } else if crate::ui::combo::searchable_combo(
                    ui,
                    "search_country",
                    &mut app.search.country,
                    &app.search.country_options,
                    170.0,
                ) {
                    app.search_touched();
                }
                ui.label("標籤");
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut app.search.tag)
                            .desired_width(90.0),
                    )
                    .changed()
                {
                    app.search_touched();
                }
            });
            ui.horizontal(|ui| {
                ui.label("語言");
                if app.search.language_options.is_empty() {
                    // 本地庫未就緒:降級自由輸入(現行行為)。
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut app.search.language)
                                .desired_width(120.0),
                        )
                        .changed()
                    {
                        app.search_touched();
                    }
                } else if crate::ui::combo::searchable_combo(
                    ui,
                    "search_language",
                    &mut app.search.language,
                    &app.search.language_options,
                    170.0,
                ) {
                    app.search_touched();
                }
                if ui.button("搜尋").clicked() {
                    app.search_now();
                }
            });

            // --- 本地資料庫狀態(v0.2.0)---
            ui.horizontal(|ui| {
                match &app.rb_sync.status {
                    RbSyncStatus::Syncing { rows } => {
                        ui.colored_label(
                            crate::ui::theme::semantic::INFO,
                            format!("⏳ 電台資料庫同步中…已下載 {rows} 筆"),
                        );
                    }
                    RbSyncStatus::Seeding { rows } => {
                        ui.colored_label(
                            crate::ui::theme::semantic::INFO,
                            format!("⏳ 匯入初始資料庫…已匯入 {rows} 筆"),
                        );
                    }
                    RbSyncStatus::Err(e) => {
                        ui.colored_label(
                            crate::ui::theme::semantic::ERROR,
                            RichText::new(format!("⚠ 資料庫同步失敗:{e}")).small(),
                        );
                    }
                    RbSyncStatus::Idle => {
                        match app.rb_info {
                            Some(i) => {
                                ui.label(RichText::new(format!(
                                    "電台資料庫:{} 同步 · {} 筆",
                                    localdb::format_date(i.synced_at),
                                    i.row_count
                                ))
                                .weak()
                                .small());
                            }
                            None => {
                                ui.label(
                                    RichText::new("電台資料庫:尚未下載(搜尋暫用遠端)").weak().small(),
                                );
                            }
                        }
                    }
                }
                if !app.rb_sync.status.is_busy() {
                    let label = if app.rb_info.is_some() { "立即更新" } else { "立即下載" };
                    if ui.small_button(label).clicked() {
                        app.start_rb_sync();
                    }
                }
            });
            ui.separator();

            // --- status line ---
            match &app.search.status {
                SearchStatus::Idle => {}
                SearchStatus::Searching => {
                    ui.colored_label(crate::ui::theme::semantic::INFO, "⏳ 搜尋中…");
                }
                SearchStatus::Done(n) => {
                    ui.label(RichText::new(format!("本頁 {n} 筆")).weak().small());
                }
                SearchStatus::Err(e) => {
                    ui.colored_label(
                        crate::ui::theme::semantic::ERROR,
                        RichText::new(format!("⚠ {e}")).small(),
                    );
                }
            }
            ui.separator();

            // --- results ---
            let count = app.search.results.len();
            let rows: Vec<_> = app.search.results.clone();
            // 保留底部「關閉」頁腳空間:auto_shrink([false, false]) 的捲動區
            // 會吃光剩餘高度,不預留則頁腳被推出視窗底緣裁掉(UI-005.F2)。
            const FOOTER_H: f32 = 56.0;
            let scroll_h = (ui.available_height() - FOOTER_H).max(80.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(scroll_h)
                .show(ui, |ui| {
                    for (i, s) in rows.into_iter().enumerate() {
                        ui.horizontal(|ui| {
                            // SR-001.F8:僅標籤(UI-008.F1 — 無 codec/bitrate/點擊數)。
                            let meta = result_meta(s.tags.as_deref());
                            ui.label(RichText::new(s.name.clone()).strong());
                            if !meta.is_empty() {
                                ui.label(RichText::new(format!("({})", meta.join(" · "))).small().weak());
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let already = app.repo.exists_uuid(&s.stationuuid).unwrap_or(false);
                                if already {
                                    ui.colored_label(crate::ui::theme::palette(ui.visuals().dark_mode).text_weak, "已入庫");
                                } else if ui.small_button("＋ 入庫").clicked() {
                                    import = Some(i);
                                }
                            });
                        });
                    }
                    // 「載入更多」隨結果底端(放在捲動區外同樣會被裁掉)。
                    if count >= SEARCH_PAGE as usize {
                        ui.separator();
                        if ui.button("載入更多…").clicked() {
                            load_more = true;
                        }
                    }
                });

            // UI-005.F2:視覺點擊關閉(與設定頁「關閉」按鈕一致)。
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Button::new("關閉").min_size(egui::vec2(80.0, 24.0)))
                    .clicked()
                {
                    close = true;
                }
            });
        });

    if let Some(i) = import {
        app.import_search_result(i);
    }
    if load_more {
        app.search_load_more();
    }

    // Debounced auto-search (300 ms after the last edit; FR-07).
    if app.search_due() {
        app.search_now();
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if close {
        app.search.open = false;
    }
}

/// Build the current filter set as [`SearchParams`].
pub fn params_of(app: &MyRadioApp, offset: u32) -> SearchParams {
    SearchParams {
        name: app.search.query.clone(),
        country: non_empty(&app.search.country),
        language: non_empty(&app.search.language),
        tag: non_empty(&app.search.tag),
        // SR-001.F1 修訂:codec 篩選移除(鏡像僅含可播格式,SR-002.F9);
        // 欄位保留供遠端 API 語義對齊。
        codec: None,
        limit: SEARCH_PAGE,
        offset,
    }
}

/// 搜尋結果列中繼資料(SR-001.F8):僅標籤 — 逗號分隔取前 3 個非空、以
/// 「/」連接;無標籤回傳空(不顯示括號段)。codec/bitrate/點擊數不顯示
/// (UI-008.F1)。
pub fn result_meta(tags: Option<&str>) -> Vec<String> {
    match tags {
        Some(t) => {
            let tags: Vec<&str> = t.split(',').map(str::trim).filter(|s| !s.is_empty()).take(3).collect();
            if tags.is_empty() {
                vec![]
            } else {
                vec![tags.join("/")]
            }
        }
        None => vec![],
    }
}

fn non_empty(s: &str) -> Option<String> {
    if s.trim().is_empty() {
        None
    } else {
        Some(s.trim().to_string())
    }
}

// spec: SR-001.F8(結果列僅名稱+標籤;無 codec/bitrate/點擊數)
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sr_001_f8_result_meta_tags_only() {
        // 標籤:逗號分隔取前 3 個、以「/」連接。
        assert_eq!(result_meta(Some("jazz,smooth jazz,rock,pop")), vec!["jazz/smooth jazz/rock"]);
        assert_eq!(result_meta(Some("jazz")), vec!["jazz"]);
        // 無標籤/空白 → 空(不顯示括號段)。
        assert_eq!(result_meta(None), Vec::<String>::new());
        assert_eq!(result_meta(Some("  ")), Vec::<String>::new());
        // 空元素跳過。
        assert_eq!(result_meta(Some("jazz,,rock")), vec!["jazz/rock"]);
    }
}