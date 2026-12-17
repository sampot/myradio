//! 外觀:強調色 preset 與 visuals 施加(UI-004.F4)。
//!
//! preset 以 key 存於 config(`accent_color`);""=預設(不覆寫,
//! 跟隨 egui 深淺色主題)。施加點:selection 背景與 active/open
//! widget 背景(選取/作用中元素)。

/// 預置色盤(≥4 色;key, 繁體中文標籤, RGB)。
pub const ACCENT_PRESETS: [(&str, &str, [u8; 3]); 6] = [
    ("blue", "藍", [89, 140, 242]),
    ("green", "綠", [96, 178, 106]),
    ("orange", "橘", [230, 145, 56]),
    ("red", "紅", [224, 92, 82]),
    ("purple", "紫", [158, 106, 224]),
    ("cyan", "青", [72, 172, 192]),
];

/// key → RGB;""或未知 key 回傳 None。
pub fn preset_color(key: &str) -> Option<[u8; 3]> {
    ACCENT_PRESETS.iter().find(|(k, _, _)| *k == key).map(|(_, _, rgb)| *rgb)
}

/// config 值是否為已知 preset(或空字串=預設)。
pub fn is_known_accent(key: &str) -> bool {
    key.is_empty() || preset_color(key).is_some()
}

/// 把強調色施加到 visuals(selection/active/open 背景)。
/// key 為 ""或未知 → 回到該深淺模式的預設(清除先前強調色)。
pub fn apply_accent(visuals: &mut egui::Visuals, key: &str) {
    match preset_color(key) {
        Some([r, g, b]) => {
            let c = egui::Color32::from_rgb(r, g, b);
            visuals.selection.bg_fill = c;
            visuals.widgets.active.bg_fill = c;
            visuals.widgets.open.bg_fill = c;
        }
        None => {
            let d = if visuals.dark_mode {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
            visuals.selection.bg_fill = d.selection.bg_fill;
            visuals.widgets.active.bg_fill = d.widgets.active.bg_fill;
            visuals.widgets.open.bg_fill = d.widgets.open.bg_fill;
        }
    }
}

// spec: UI-004.F4(色盤 ≥4、preset 查詢、visuals 施加)
#[cfg(test)]
mod tests {
    use super::*;

    // spec: UI-004.F4(預置色盤 ≥4 色)
    #[test]
    fn presets_at_least_four_unique_keys() {
        assert!(ACCENT_PRESETS.len() >= 4);
        let mut keys: Vec<_> = ACCENT_PRESETS.iter().map(|(k, _, _)| *k).collect();
        let n = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), n, "preset key 不可重複");
        for (_, label, rgb) in ACCENT_PRESETS {
            assert!(!label.is_empty());
            assert!(rgb.iter().any(|&c| c > 0), "色值不可全黑");
        }
    }

    // spec: UI-004.F4(preset 查詢:已知 → Some;空/未知 → None)
    #[test]
    fn preset_color_lookup() {
        assert!(preset_color("blue").is_some());
        assert!(preset_color("").is_none(), "空字串=預設,非 preset");
        assert!(preset_color("chartreuse").is_none());
    }

    #[test]
    fn is_known_accent_accepts_presets_and_empty() {
        assert!(is_known_accent(""));
        for (k, _, _) in ACCENT_PRESETS {
            assert!(is_known_accent(k), "{k} 應為已知");
        }
        assert!(!is_known_accent("chartreuse"));
    }

    // spec: UI-004.F4(施加於選取/作用中元素;空 key 不改動)
    #[test]
    fn apply_accent_overwrites_selection_and_active() {
        let mut v = egui::Visuals::dark();
        let before_sel = v.selection.bg_fill;
        let before_active = v.widgets.active.bg_fill;
        apply_accent(&mut v, "red");
        let [r, g, b] = preset_color("red").unwrap();
        assert_eq!(v.selection.bg_fill, egui::Color32::from_rgb(r, g, b));
        assert_eq!(v.widgets.active.bg_fill, egui::Color32::from_rgb(r, g, b));
        assert_eq!(v.widgets.open.bg_fill, egui::Color32::from_rgb(r, g, b));
        // 其他層不受影響
        assert_ne!(v.faint_bg_color, v.selection.bg_fill);
        let _ = before_sel;
        let _ = before_active;
    }

    // spec: UI-004.F4(空/未知 key → 回到深淺色預設,清除先前強調色)
    #[test]
    fn apply_accent_empty_resets_to_default() {
        let mut v = egui::Visuals::dark();
        let default_sel = v.selection.bg_fill;
        let default_active = v.widgets.active.bg_fill;
        apply_accent(&mut v, "red");
        assert_ne!(v.selection.bg_fill, default_sel);
        apply_accent(&mut v, "");
        assert_eq!(v.selection.bg_fill, default_sel, "空 key 應回預設");
        assert_eq!(v.widgets.active.bg_fill, default_active);
        // 未知 key 同語意
        apply_accent(&mut v, "red");
        apply_accent(&mut v, "chartreuse");
        assert_eq!(v.selection.bg_fill, default_sel);
    }
}