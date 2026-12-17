//! 外觀:強調色 preset、設計令牌 palette 與 visuals 施加(UI-004.F4、UI-006)。
//!
//! preset 以 key 存於 config(`accent_color`);""=預設(預設強調色
//! spotify 綠,UI-006.F6)。施加點:selection 背景與 active/open
//! widget 背景(選取/作用中元素)。

use egui::Color32;

/// 預設強調色:spotify 綠(UI-006.F6)。
pub const DEFAULT_ACCENT: [u8; 3] = [0x1D, 0xB9, 0x54];

/// 語意色(狀態指示/錯誤/警告/收藏)— 收編各视图散落硬編碼(UI-006.F1)。
pub mod semantic {
    use egui::Color32;
    /// 資訊/進行中(同步中、搜尋中)。
    pub const INFO: Color32 = Color32::from_rgb(89, 140, 242);
    /// 錯誤。
    pub const ERROR: Color32 = Color32::from_rgb(230, 77, 64);
    /// 警告/重連中。
    pub const WARN: Color32 = Color32::from_rgb(242, 153, 38);
    /// 播放中/ LIVE。
    pub const PLAYING: Color32 = Color32::from_rgb(77, 191, 89);
    /// 我的最愛星。
    pub const FAVORITE: Color32 = Color32::from_rgb(240, 195, 60);
}

/// 設計令牌(UI-006.F1):深/淺各一套;视图取色一律走此,不硬編碼。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// 主視窗底色。
    pub bg: Color32,
    /// 面板/浮起層(側邊欄、播放列)。
    pub surface: Color32,
    /// 卡片/輸入框。
    pub card: Color32,
    /// 列表列 hover。
    pub hover: Color32,
    /// 主要文字。
    pub text: Color32,
    /// 次要文字(meta、說明)。
    pub text_weak: Color32,
}

/// 深/淺 palette(UI-006.F1):深色對齊 Spotify 式暗色,淺色為對應清爽版。
pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bg: Color32::from_rgb(0x12, 0x12, 0x12),
            surface: Color32::from_rgb(0x18, 0x18, 0x18),
            card: Color32::from_rgb(0x28, 0x28, 0x28),
            hover: Color32::from_rgb(0x2A, 0x2A, 0x2A),
            text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            text_weak: Color32::from_rgb(0xB3, 0xB3, 0xB3),
        }
    } else {
        Palette {
            bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            surface: Color32::from_rgb(0xF6, 0xF6, 0xF6),
            card: Color32::from_rgb(0xEC, 0xEC, 0xEC),
            hover: Color32::from_rgb(0xE2, 0xE2, 0xE2),
            text: Color32::from_rgb(0x12, 0x12, 0x12),
            text_weak: Color32::from_rgb(0x6A, 0x6A, 0x6A),
        }
    }
}

/// 目前生效的強調色:preset key → 對應色;""或未知 key → 預設spotify綠
/// (UI-006.F6)。
pub fn effective_accent(key: &str) -> Color32 {
    match preset_color(key) {
        Some([r, g, b]) => Color32::from_rgb(r, g, b),
        None => Color32::from_rgb(DEFAULT_ACCENT[0], DEFAULT_ACCENT[1], DEFAULT_ACCENT[2]),
    }
}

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
/// key 為 ""或未知 → 預設強調色spotify綠(UI-006.F6)。
pub fn apply_accent(visuals: &mut egui::Visuals, key: &str) {
    let c = effective_accent(key);
    visuals.selection.bg_fill = c;
    visuals.widgets.active.bg_fill = c;
    visuals.widgets.open.bg_fill = c;
}

/// 施加設計令牌(UI-006.F1):palette 映射至 visuals、圓角與細節。
/// `dark` 決定深淺調性;`accent_key` 為 config `accent_color`。
/// 视图一律经由此函数取外觀,不各自硬編碼色彩。
pub fn apply_tokens(style: &mut egui::Style, dark: bool, accent_key: &str) {
    let p = palette(dark);
    let accent = effective_accent(accent_key);
    let v = &mut style.visuals;
    v.dark_mode = dark;
    v.panel_fill = p.surface;
    v.window_fill = p.bg;
    v.window_stroke = egui::Stroke::NONE;
    v.window_corner_radius = egui::CornerRadius::same(10);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.faint_bg_color = p.card;
    v.extreme_bg_color = p.bg;
    v.text_edit_bg_color = Some(p.card);
    v.hyperlink_color = accent;
    v.selection.bg_fill = accent;
    v.selection.stroke.width = 0.0;
    // 控件:去框、圓角、hover 底色。
    v.widgets.noninteractive.bg_fill = p.surface;
    v.widgets.inactive.weak_bg_fill = p.card;
    v.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
    v.widgets.open.weak_bg_fill = p.card;
    apply_accent(v, accent_key);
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
    // UI-006.F6 語意變更:空/未知 key → 預設強調色 spotify 綠(見下)。
    #[test]
    fn apply_accent_empty_falls_back_to_default_accent() {
        let mut v = egui::Visuals::dark();
        let green = effective_accent("");
        apply_accent(&mut v, "red");
        assert_ne!(v.selection.bg_fill, green);
        apply_accent(&mut v, "");
        assert_eq!(v.selection.bg_fill, green, "空 key 應回預設強調色(UI-006.F6)");
        // 未知 key 同語意
        apply_accent(&mut v, "red");
        apply_accent(&mut v, "chartreuse");
        assert_eq!(v.selection.bg_fill, green);
    }

    // spec: UI-006.F1(深/淺 palette 齊備且相異;深色列值對齊 Spotify 式暗色)
    #[test]
    fn ui_006_f1_palette_dark_light_complete() {
        let d = palette(true);
        let l = palette(false);
        assert_ne!(d, l, "深/淺 palette 應相異");
        assert_eq!(d.bg, egui::Color32::from_rgb(0x12, 0x12, 0x12));
        assert_eq!(d.surface, egui::Color32::from_rgb(0x18, 0x18, 0x18));
        assert_eq!(d.card, egui::Color32::from_rgb(0x28, 0x28, 0x28));
        assert_eq!(d.hover, egui::Color32::from_rgb(0x2A, 0x2A, 0x2A));
        assert_eq!(d.text_weak, egui::Color32::from_rgb(0xB3, 0xB3, 0xB3));
        for p in [d, l] {
            assert_ne!(p.bg, p.surface, "bg/surface 應可區分");
            assert_ne!(p.surface, p.card, "surface/card 應可區分");
            assert_ne!(p.card, p.hover, "card/hover 應可區分");
        }
    }

    // spec: UI-006.F1(令牌施加:panel/window/hover/圓角/連結色)
    #[test]
    fn ui_006_f1_apply_tokens_sets_visuals() {
        let mut style = egui::Style::default();
        apply_tokens(&mut style, true, "");
        let d = palette(true);
        assert_eq!(style.visuals.panel_fill, d.surface);
        assert_eq!(style.visuals.window_fill, d.bg);
        assert_eq!(style.visuals.widgets.hovered.weak_bg_fill, d.hover);
        assert!(style.visuals.widgets.inactive.corner_radius.nw > 0, "控件應有圓角");
        assert_eq!(style.visuals.hyperlink_color, effective_accent(""));
        // 淺色模式同樣施加(不依赖深色基底)
        let mut style_l = egui::Style::default();
        apply_tokens(&mut style_l, false, "");
        assert_eq!(style_l.visuals.panel_fill, palette(false).surface);
    }

    // spec: UI-006.F6(未選強調色 → spotify 綠 #1DB954;preset 照舊)
    #[test]
    fn ui_006_f6_default_accent_green() {
        assert_eq!(effective_accent(""), egui::Color32::from_rgb(0x1D, 0xB9, 0x54));
        assert_eq!(effective_accent("chartreuse"), egui::Color32::from_rgb(0x1D, 0xB9, 0x54));
        let [r, g, b] = preset_color("red").unwrap();
        assert_eq!(effective_accent("red"), egui::Color32::from_rgb(r, g, b));
    }
}