//! 可搜尋選單(SR-001.F7):下拉按鈕 + popup(固定過濾框 + 捲動選項列)。
//!
//! 純滑鼠即可完成選擇:選項依站數遞減、首項「全部」;過濾框是長清單
//! (如 877 個語言值)的輔助,打字為選填。過濾框狀態以 id_salt 為鍵跨幀
//! 存於 egui Data;popup 關閉時清除,下次開啟回到初始。
//!
//! 關閉行為:`CloseOnClickOutside`(CloseOnClick 會讓 popup 內點擊也關閉,
//! 過濾框將無法使用);選取選項後以 `Popup::close_id` 手動關閉。Esc 只關閉
//! 本選單(consume 事件,避免同幀觸發外層對話框的 Esc 關閉,UI-005)。

use egui::{RichText, Ui};

/// 一次渲染的選項上限(長清單保護;更多匹配時提示以過濾框縮小範圍)。
const MAX_VISIBLE: usize = 300;

/// 選項捲動區最大高度。
const LIST_HEIGHT: f32 = 320.0;

/// popup 固定寬(比按鈕寬:長語言名不致裁切)。
const POPUP_WIDTH: f32 = 320.0;

/// 顯示一個國家/語言選單:`current` 為目前選值(空字串 = 「全部」)、
/// `options` 為依頻排序的選項(不含「全部」)。選取變更回傳 true。
pub fn searchable_combo(
    ui: &mut Ui,
    id_salt: &str,
    current: &mut String,
    options: &[String],
    button_width: f32,
) -> bool {
    let before = current.clone();
    let display = if current.trim().is_empty() {
        "全部".to_string()
    } else {
        current.clone()
    };

    // 下拉按鈕(固定寬;過長選值以刪節號截斷)。
    let button_resp = ui.add_sized(
        egui::vec2(button_width, ui.spacing().interact_size.y),
        egui::Button::new(RichText::new(format!("{display} ▾"))).truncate(),
    );

    let popup_id = egui::Id::unique((id_salt, "popup"));
    let filter_id = egui::Id::unique((id_salt, "menu_filter"));
    // popup 開啟的第一幀:尚無過濾快取 → 聚焦過濾框(後續幀不搶焦點)。
    let just_opened = ui.ctx().data(|d| d.get_temp::<String>(filter_id).is_none());

    let inner = egui::Popup::menu(&button_resp)
        .id(popup_id)
        .width(POPUP_WIDTH)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            // 固定過濾框(選填輔助;純滑鼠瀏覽不需打字)。
            let mut filter = ui
                .ctx()
                .data(|d| d.get_temp::<String>(filter_id).unwrap_or_default());
            let filter_resp = ui.add(
                egui::TextEdit::singleline(&mut filter)
                    .hint_text("過濾…")
                    .desired_width(f32::INFINITY),
            );
            // 開啟期間每幀寫回快取(也確保下一幀起 just_opened 為 false)。
            ui.ctx().data_mut(|d| d.insert_temp(filter_id, filter.clone()));
            if just_opened {
                filter_resp.request_focus();
            }
            ui.separator();

            let needle = filter.trim().to_lowercase();
            let matches: Vec<&String> = options
                .iter()
                .filter(|o| needle.is_empty() || o.to_lowercase().contains(&needle))
                .collect();

            // 選項列(捲動;上限 MAX_VISIBLE 幀渲染保護)。
            egui::ScrollArea::vertical()
                .max_height(LIST_HEIGHT)
                .show(ui, |ui| {
                    // 「全部」= 不篩選(空字串)。
                    ui.selectable_value(current, String::new(), "全部");
                    for opt in matches.iter().take(MAX_VISIBLE) {
                        ui.selectable_value(current, (*opt).clone(), opt.as_str());
                    }
                    if matches.len() > MAX_VISIBLE {
                        ui.label(
                            RichText::new(format!(
                                "…還有 {} 筆符合,請輸入以縮小範圍",
                                matches.len() - MAX_VISIBLE
                            ))
                            .weak()
                            .small(),
                        );
                    }
                });
        });

    match inner {
        None => {
            // popup 已關閉:清掉過濾快取,下次開啟回到初始。
            ui.ctx().data_mut(|d| d.remove_temp::<String>(filter_id));
        }
        Some(_) => {
            // 選取選項後手動關閉(CloseOnClickOutside 不因內部點擊關閉)。
            if *current != before {
                egui::Popup::close_id(ui.ctx(), popup_id);
            }
            // Esc 只關閉本選單:consume 事件,避免同幀觸發外層對話框關閉。
            if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                ui.ctx()
                    .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            }
        }
    }

    *current != before
}