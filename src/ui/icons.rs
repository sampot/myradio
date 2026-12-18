//! 向量圖示庫(UI-002.F5):播放列所有圖示以程式繪製的向量幾何呈現,
//! 不依賴 Unicode 字形的字型渲染。純幾何函式(`shapes`/`spinner_shapes`)
//! 與繪製函式(`paint`/`paint_spinner`)分離,幾何可單元測試。
//!
//! 座標約定:圖示畫在以 `center` 為中心、邊長 `size` 的正方形內;
//! 正規化座標 x 向右、y 向下(螢幕座標)。

use egui::epaint::{CircleShape, EllipseShape, RectShape};
use egui::{Color32, Pos2, Rect, Shape, Stroke, Vec2};

/// 播放列圖示種類(UI-002.F5)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// 播放:右指實心三角形。
    Play,
    /// 暫停:兩根豎實條。
    Pause,
    /// 上一台:左指實心三角形+左側豎條。
    Prev,
    /// 下一台:右指實心三角形+右側豎條。
    Next,
    /// 停止:實心方塊。
    Stop,
    /// 音量開啟:喇叭+聲波。
    Volume,
    /// 已靜音:喇叭+斜線。
    Muted,
    /// 重連中:圓形箭頭。
    Reconnect,
    /// 錯誤:警告三角形+驚嘆號。
    Error,
    /// 封面佔位符:音符。
    Note,
    /// 小型面板切換(UI-009.F2):PiP 風 — 視窗輪廓+右下小矩形。
    Compact,
    /// 返回完整 UI(UI-009.F3):全框角括號(展開至完整視窗)。
    Expand,
}

impl Icon {
    /// 穩定 ID 字串(widget id 用)。
    pub fn slug(self) -> &'static str {
        match self {
            Icon::Play => "play",
            Icon::Pause => "pause",
            Icon::Prev => "prev",
            Icon::Next => "next",
            Icon::Stop => "stop",
            Icon::Volume => "volume",
            Icon::Muted => "muted",
            Icon::Reconnect => "reconnect",
            Icon::Error => "error",
            Icon::Note => "note",
            Icon::Compact => "compact",
            Icon::Expand => "expand",
        }
    }
}

/// 產生圖示的形狀清單(純函式;UI-002.F5 幾何契約見單元測試)。
pub fn shapes(icon: Icon, center: Pos2, size: f32, color: Color32) -> Vec<Shape> {
    match icon {
        Icon::Play => vec![filled_tri(
            [
                (-0.36, -0.42),
                (0.44, 0.0),
                (-0.36, 0.42),
            ],
            center,
            size,
            color,
        )],
        Icon::Pause => vec![
            filled_rect(-0.28, -0.40, -0.08, 0.40, center, size, color),
            filled_rect(0.08, -0.40, 0.28, 0.40, center, size, color),
        ],
        Icon::Prev => skip(center, size, color, false),
        Icon::Next => skip(center, size, color, true),
        Icon::Stop => vec![filled_rect(-0.36, -0.36, 0.36, 0.36, center, size, color)],
        Icon::Volume => {
            let mut v = speaker(center, size, color);
            // 聲波:兩段弧,圆心在喇叭口右緣中點。
            let wc = pt(center, size, 0.06, 0.0);
            for r in [0.26, 0.44] {
                v.push(Shape::line(
                    arc_points(wc, r * size, -0.96, 0.96, 12),
                    Stroke::new(0.075 * size, color),
                ));
            }
            v
        }
        Icon::Muted => {
            let mut v = speaker(center, size, color);
            // 斜線:跨越中心的刪除線。
            v.push(Shape::line_segment(
                [pt(center, size, -0.44, -0.44), pt(center, size, 0.44, 0.44)],
                Stroke::new(0.09 * size, color),
            ));
            v
        }
        Icon::Reconnect => {
            // 圓形箭頭:開放弧(右上留缺口)+ 末端順向箭頭三角形。
            let r = 0.38;
            let a0 = -1.3f32;
            let sweep = 5.5f32;
            let arc = arc_points(center, r * size, a0, a0 + sweep, 24);
            let end = *arc.last().unwrap();
            // 行進方向(切線)與徑向。
            let t = Vec2::new(-(a0 + sweep).sin(), (a0 + sweep).cos());
            let n = Vec2::new((a0 + sweep).cos(), (a0 + sweep).sin());
            let tip = end + t * (0.16 * size);
            let b1 = end + n * (0.11 * size) - t * (0.05 * size);
            let b2 = end - n * (0.11 * size) - t * (0.05 * size);
            vec![
                Shape::line(arc, Stroke::new(0.085 * size, color)),
                Shape::convex_polygon(vec![tip, b1, b2], color, Stroke::NONE),
            ]
        }
        Icon::Error => {
            // 警告三角形輪廓 + 驚嘆號(豎線+圓點)。
            let tri = Shape::closed_line(
                vec![
                    pt(center, size, 0.0, -0.44),
                    pt(center, size, -0.46, 0.38),
                    pt(center, size, 0.46, 0.38),
                ],
                Stroke::new(0.085 * size, color),
            );
            vec![
                tri,
                Shape::line_segment(
                    [pt(center, size, 0.0, -0.18), pt(center, size, 0.0, 0.08)],
                    Stroke::new(0.085 * size, color),
                ),
                Shape::Circle(CircleShape {
                    center: pt(center, size, 0.0, 0.24),
                    radius: 0.05 * size,
                    fill: color,
                    stroke: Stroke::NONE,
                }),
            ]
        }
        Icon::Note => {
            // 八分音符:符頭(橢圓)+ 符幹(豎線)+ 旗號(弧線)。
            let head = Shape::Ellipse(EllipseShape::filled(
                pt(center, size, -0.16, 0.30),
                Vec2::new(0.17 * size, 0.13 * size),
                color,
            ));
            let stem = Shape::line_segment(
                [pt(center, size, 0.0, 0.26), pt(center, size, 0.0, -0.42)],
                Stroke::new(0.075 * size, color),
            );
            // 旗號:自符幹頂端向右下彎的二次曲線取樣。
            let flag: Vec<Pos2> = (0..=10usize)
                .map(|i| {
                    let t = i as f32 / 10.0;
                    let u = 1.0 - t;
                    let p0 = (0.0f32, -0.42f32);
                    let p1 = (0.34, -0.34);
                    let p2 = (0.22, -0.02);
                    pt(
                        center,
                        size,
                        u * u * p0.0 + 2.0 * u * t * p1.0 + t * t * p2.0,
                        u * u * p0.1 + 2.0 * u * t * p1.1 + t * t * p2.1,
                    )
                })
                .collect();
            vec![head, stem, Shape::line(flag, Stroke::new(0.075 * size, color))]
        }
        Icon::Compact => pip(center, size, color),
        Icon::Expand => corners(center, size, color),
    }
}

/// PiP 風圖示(UI-009.F2):視窗輪廓 + 右下角填充小矩形(小型播放視窗),
/// 隱含「縮成小視窗」。
fn pip(center: Pos2, size: f32, color: Color32) -> Vec<Shape> {
    // 視窗輪廓(僅描邊、不填充)。
    let frame = Shape::Rect(RectShape::stroke(
        Rect::from_min_max(pt(center, size, -0.44, -0.34), pt(center, size, 0.44, 0.34)),
        egui::CornerRadius::same(2),
        Stroke::new(0.09 * size, color),
        egui::StrokeKind::Middle,
    ));
    // 右下角填充小矩形(小型視窗)。
    let mini = Shape::Rect(RectShape::filled(
        Rect::from_min_max(pt(center, size, 0.08, 0.02), pt(center, size, 0.34, 0.24)),
        egui::CornerRadius::same(1),
        color,
    ));
    vec![frame, mini]
}

/// 全框角標圖示(UI-009.F2):四個 L 形角括號,隱含「展開至完整視窗」。
fn corners(center: Pos2, size: f32, color: Color32) -> Vec<Shape> {
    let a = 0.44; // 角點位置
    let b = 0.16; // 臂端(臂長 ≈ 0.28·size)
    let mut v = Vec::new();
    for (sx, sy) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        v.push(Shape::line(
            vec![
                pt(center, size, sx * a, sy * b),
                pt(center, size, sx * a, sy * a),
                pt(center, size, sx * b, sy * a),
            ],
            Stroke::new(0.09 * size, color),
        ));
    }
    v
}

/// 繪製圖示到 painter(UI-002.F5)。
pub fn paint(painter: &egui::Painter, icon: Icon, center: Pos2, size: f32, color: Color32) {
    for shape in shapes(icon, center, size, color) {
        painter.add(shape);
    }
}

/// 緩衝中轉弧(UI-002.F3/F5):開放弧線,`phase`(弧度)隨幀時間旋轉。
pub fn spinner_shapes(
    center: Pos2,
    radius: f32,
    phase: f32,
    color: Color32,
    width: f32,
) -> Vec<Shape> {
    const SWEEP: f32 = 4.7; // ~270°,保留缺口
    const STEPS: usize = 24;
    let pts: Vec<Pos2> = (0..=STEPS)
        .map(|i| {
            let a = phase + SWEEP * i as f32 / STEPS as f32;
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    vec![Shape::line(pts, Stroke::new(width, color))]
}

/// 繪製緩衝中旋轉弧(UI-002.F3/F5)。
pub fn paint_spinner(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    phase: f32,
    color: Color32,
    width: f32,
) {
    for shape in spinner_shapes(center, radius, phase, color, width) {
        painter.add(shape);
    }
}

/// 正規化座標([-0.5,0.5],y 向下)映射到圖示方盒內的螢幕座標。
fn pt(center: Pos2, size: f32, nx: f32, ny: f32) -> Pos2 {
    Pos2::new(center.x + nx * size, center.y + ny * size)
}

/// 填充三角形(頂點依序為正規化座標對)。
fn filled_tri(pts: [(f32, f32); 3], center: Pos2, size: f32, color: Color32) -> Shape {
    Shape::convex_polygon(
        pts.iter().map(|&(nx, ny)| pt(center, size, nx, ny)).collect(),
        color,
        Stroke::NONE,
    )
}

/// 填充長方形(正規化座標:x0<x1、y0<y1)。
fn filled_rect(x0: f32, y0: f32, x1: f32, y1: f32, center: Pos2, size: f32, color: Color32) -> Shape {
    Shape::convex_polygon(
        vec![
            pt(center, size, x0, y0),
            pt(center, size, x1, y0),
            pt(center, size, x1, y1),
            pt(center, size, x0, y1),
        ],
        color,
        Stroke::NONE,
    )
}

/// 上一台/下一台共用幾何:`right=true` 為 next(右指),否則 prev(左指);
/// 兩者互為鏡像(同一組正規化座標乘 ±1)。
fn skip(center: Pos2, size: f32, color: Color32, right: bool) -> Vec<Shape> {
    let s = if right { 1.0 } else { -1.0 };
    // 三角形:頂點朝 s 方向、底邊在另一側。
    let tri = filled_tri(
        [
            (s * 0.14, 0.0),
            (s * -0.34, -0.40),
            (s * -0.34, 0.40),
        ],
        center,
        size,
        color,
    );
    // 豎條:在三角形底邊外側。
    let bx0 = (s * 0.30).min(s * 0.44);
    let bx1 = (s * 0.30).max(s * 0.44);
    let bar = filled_rect(bx0, -0.36, bx1, 0.36, center, size, color);
    vec![tri, bar]
}

/// 喇叭(本體長方形+梯形喇叭口),向右發聲。
fn speaker(center: Pos2, size: f32, color: Color32) -> Vec<Shape> {
    vec![
        filled_rect(-0.46, -0.16, -0.22, 0.16, center, size, color),
        Shape::convex_polygon(
            vec![
                pt(center, size, -0.22, -0.16),
                pt(center, size, 0.06, -0.42),
                pt(center, size, 0.06, 0.42),
                pt(center, size, -0.22, 0.16),
            ],
            color,
            Stroke::NONE,
        ),
    ]
}

/// 取樣圓弧點列(角度採徑度制:0 = +x、正向順時針(y 向下))。
fn arc_points(center: Pos2, radius: f32, a0: f32, a1: f32, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / steps as f32;
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect()
}

// spec: UI-002.F5(圖示向量化:幾何契約測試)
#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::{CircleShape, EllipseShape, PathShape, RectShape};
    use std::f32::consts::{FRAC_PI_2, TAU};

    const C: Pos2 = Pos2 { x: 100.0, y: 100.0 };
    const SZ: f32 = 20.0;
    const WHITE: Color32 = Color32::WHITE;

    fn shapes_of(icon: Icon) -> Vec<Shape> {
        shapes(icon, C, SZ, WHITE)
    }

    fn as_path(shape: &Shape) -> Option<&PathShape> {
        match shape {
            Shape::Path(p) => Some(p),
            _ => None,
        }
    }

    fn as_rect(shape: &Shape) -> Option<&RectShape> {
        match shape {
            Shape::Rect(r) => Some(r),
            _ => None,
        }
    }

    fn as_circle(shape: &Shape) -> Option<&CircleShape> {
        match shape {
            Shape::Circle(c) => Some(c),
            _ => None,
        }
    }

    fn as_ellipse(shape: &Shape) -> Option<&EllipseShape> {
        match shape {
            Shape::Ellipse(e) => Some(e),
            _ => None,
        }
    }

    fn dist(a: Pos2, b: Pos2) -> f32 {
        ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
    }

    fn x_span(p: &PathShape) -> (f32, f32) {
        let mut min = f32::MAX;
        let mut max = f32::MIN;
        for q in &p.points {
            min = min.min(q.x);
            max = max.max(q.x);
        }
        (min, max)
    }

    fn y_span(p: &PathShape) -> (f32, f32) {
        let mut min = f32::MAX;
        let mut max = f32::MIN;
        for q in &p.points {
            min = min.min(q.y);
            max = max.max(q.y);
        }
        (min, max)
    }

    /// 圖示所有 Path 頂點相對於中心與 x 軸的鏡像座標集合(|dx|, dy)。
    fn mirrored_points(shapes: &[Shape]) -> Vec<(f32, f32)> {
        let mut pts: Vec<(f32, f32)> = shapes
            .iter()
            .filter_map(as_path)
            .flat_map(|p| p.points.iter())
            .map(|q| ((q.x - C.x).abs(), q.y - C.y))
            .collect();
        pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap().then(a.1.partial_cmp(&b.1).unwrap()));
        pts
    }

    #[test]
    fn ui_002_f5_play_is_right_pointing_triangle() {
        // spec: UI-002.F5(播放=右指三角形)
        let s = shapes_of(Icon::Play);
        assert_eq!(s.len(), 1, "播放圖示 = 單一填充三角形");
        let p = as_path(&s[0]).expect("填充三角形為 Path");
        assert!(p.closed, "三角形封閉填充");
        assert_eq!(p.fill, WHITE);
        assert_eq!(p.points.len(), 3);
        // 頂點朝右:唯一最右點位於水平中線上
        let (_, max_x) = x_span(p);
        let apexes: Vec<&Pos2> = p
            .points
            .iter()
            .filter(|q| (q.x - max_x).abs() < 1e-3)
            .collect();
        assert_eq!(apexes.len(), 1, "右指:唯一最右頂點");
        assert!((apexes[0].y - C.y).abs() < 1.0, "頂點在水平中線上");
        assert!(max_x > C.x, "頂點在中心右側");
        // 其餘兩點構成左側垂直底邊
        let base: Vec<&Pos2> = p.points.iter().filter(|q| (q.x - max_x).abs() >= 1e-3).collect();
        assert_eq!(base.len(), 2);
        assert!((base[0].x - base[1].x).abs() < 1e-3, "底邊垂直");
        assert!(base[0].x < C.x, "底邊在中心左側");
    }

    #[test]
    fn ui_002_f5_pause_is_two_separated_bars() {
        // spec: UI-002.F5(暫停=兩根分離豎條)
        let s = shapes_of(Icon::Pause);
        assert_eq!(s.len(), 2, "暫停 = 兩根豎條");
        let mut bars: Vec<&PathShape> = s.iter().filter_map(as_path).collect();
        assert_eq!(bars.len(), 2);
        for b in &bars {
            assert!(b.closed, "豎條封閉填充");
            assert_eq!(b.fill, WHITE);
            assert_eq!(b.points.len(), 4, "長方形四角");
        }
        bars.sort_by(|a, b| x_span(a).0.total_cmp(&x_span(b).0));
        let (l, r) = (bars[0], bars[1]);
        assert!(x_span(l).1 < x_span(r).0, "兩條左右分離(有間隙)");
        for b in &bars {
            let (x0, x1) = x_span(b);
            let (y0, y1) = y_span(b);
            assert!(y1 - y0 > x1 - x0, "豎條:高大於寬");
            assert!(((y0 + y1) / 2.0 - C.y).abs() < 1.0, "豎條垂直置中");
        }
    }

    #[test]
    fn ui_002_f5_prev_and_next_are_mirrored_triangle_plus_bar() {
        // spec: UI-002.F5(上一台/下一台=三角+豎條且互為鏡像)
        let prev = shapes_of(Icon::Prev);
        let next = shapes_of(Icon::Next);
        assert!(!prev.is_empty() && !next.is_empty());
        // prev:左指三角形(唯一最左頂點在水平中線上)+ 其左側豎條
        let prev_tri: Vec<&PathShape> = prev
            .iter()
            .filter_map(as_path)
            .filter(|p| p.points.len() == 3)
            .collect();
        assert_eq!(prev_tri.len(), 1, "prev 含一個三角形");
        let (px0, _) = x_span(prev_tri[0]);
        let left_apex = prev_tri[0]
            .points
            .iter()
            .filter(|q| (q.x - px0).abs() < 1e-3)
            .collect::<Vec<_>>();
        assert_eq!(left_apex.len(), 1, "左指:唯一最左頂點");
        assert!((left_apex[0].y - C.y).abs() < 1.0);
        let prev_bar: Vec<&PathShape> = prev
            .iter()
            .filter_map(as_path)
            .filter(|p| p.points.len() == 4)
            .collect();
        assert_eq!(prev_bar.len(), 1, "prev 含一根豎條");
        assert!(x_span(prev_bar[0]).1 <= px0 + 1e-3, "prev 豎條在三角形左側");
        // next:右指三角形+右側豎條
        let next_tri: Vec<&PathShape> = next
            .iter()
            .filter_map(as_path)
            .filter(|p| p.points.len() == 3)
            .collect();
        assert_eq!(next_tri.len(), 1);
        let (_, nx1) = x_span(next_tri[0]);
        let right_apex = next_tri[0]
            .points
            .iter()
            .filter(|q| (q.x - nx1).abs() < 1e-3)
            .collect::<Vec<_>>();
        assert_eq!(right_apex.len(), 1, "右指:唯一最右頂點");
        assert!((right_apex[0].y - C.y).abs() < 1.0);
        let next_bar: Vec<&PathShape> = next
            .iter()
            .filter_map(as_path)
            .filter(|p| p.points.len() == 4)
            .collect();
        assert_eq!(next_bar.len(), 1);
        assert!(x_span(next_bar[0]).0 >= nx1 - 1e-3, "next 豎條在三角形右側");
        // 互為鏡像:|dx| 與 dy 的頂點集合相同
        let (mp, mn) = (mirrored_points(&prev), mirrored_points(&next));
        assert_eq!(mp.len(), mn.len());
        for (a, b) in mp.iter().zip(mn.iter()) {
            assert!((a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01, "prev/next 頂點鏡像對稱");
        }
    }

    #[test]
    fn ui_002_f5_stop_is_filled_square() {
        // spec: UI-002.F5(停止=實心方塊)
        let s = shapes_of(Icon::Stop);
        assert_eq!(s.len(), 1);
        let p = as_path(&s[0]).expect("方塊為填充 Path");
        assert!(p.closed && p.fill == WHITE && p.points.len() == 4);
        let (x0, x1) = x_span(p);
        let (y0, y1) = y_span(p);
        assert!(((x1 - x0) - (y1 - y0)).abs() < 0.5, "方塊:寬≈高");
        assert!(((x0 + x1) / 2.0 - C.x).abs() < 1.0 && ((y0 + y1) / 2.0 - C.y).abs() < 1.0, "置中");
    }

    #[test]
    fn ui_002_f5_buffering_spinner_is_open_rotating_arc() {
        // spec: UI-002.F5(緩衝中=開放弧線隨幀時間旋轉)
        let a = spinner_shapes(C, 10.0, 0.0, WHITE, 2.0);
        assert_eq!(a.len(), 1, "轉弧 = 單一形狀");
        let p = as_path(&a[0]).expect("弧線為 Path");
        assert!(!p.closed, "開放弧線(不封閉)");
        assert_eq!(p.fill, Color32::TRANSPARENT, "弧線不填充");
        assert!(p.points.len() >= 8, "足夠取樣點呈現平滑弧");
        // 所有點等半徑(绕中心圓上)
        let radii: Vec<f32> = p.points.iter().map(|q| dist(*q, C)).collect();
        let mean = radii.iter().sum::<f32>() / radii.len() as f32;
        for r in &radii {
            assert!((r - mean).abs() < 0.05, "弧上半徑一致");
        }
        assert!(mean > 2.0 && mean < 10.0);
        // 掃過角度 < 整圓(_open_ 弧)
        let mut sweep = 0.0f32;
        for w in p.points.windows(2) {
            let a0 = (w[0].y - C.y).atan2(w[0].x - C.x);
            let a1 = (w[1].y - C.y).atan2(w[1].x - C.x);
            let mut d = a1 - a0;
            if d > std::f32::consts::PI {
                d -= TAU;
            }
            if d < -std::f32::consts::PI {
                d += TAU;
            }
            sweep += d.abs();
        }
        assert!(sweep > 1.0 && sweep < TAU - 0.1, "掃過角度介於弧與全圓之間");
        // phase 旋轉:起始點角度跟隨 phase
        let angle_of = |q: Pos2| (q.y - C.y).atan2(q.x - C.x);
        let b = spinner_shapes(C, 10.0, FRAC_PI_2, WHITE, 2.0);
        let pb = as_path(&b[0]).expect("phase 旋轉結果同構");
        assert!(angle_of(p.points[0]).abs() < 0.2, "phase=0:起始點在 0 弧度");
        assert!((angle_of(pb.points[0]) - FRAC_PI_2).abs() < 0.2, "phase=π/2:起始點旋轉 π/2");
    }

    #[test]
    fn ui_002_f5_reconnect_is_arc_with_arrowhead() {
        // spec: UI-002.F5(重連中=圓形箭頭)
        let s = shapes_of(Icon::Reconnect);
        let arcs: Vec<&PathShape> = s
            .iter()
            .filter_map(as_path)
            .filter(|p| !p.closed && p.points.len() >= 8)
            .collect();
        assert_eq!(arcs.len(), 1, "圓形箭頭含一段開放弧");
        let radii: Vec<f32> = arcs[0].points.iter().map(|q| dist(*q, C)).collect();
        let mean = radii.iter().sum::<f32>() / radii.len() as f32;
        for r in &radii {
            assert!((r - mean).abs() < 0.05, "弧上半徑一致");
        }
        let heads: Vec<&PathShape> = s
            .iter()
            .filter_map(as_path)
            .filter(|p| p.closed && p.points.len() == 3)
            .collect();
        assert_eq!(heads.len(), 1, "箭頭為封閉三角形");
        let end = *arcs[0].points.last().unwrap();
        let hc = heads[0].points.iter().fold((0.0, 0.0), |acc, q| (acc.0 + q.x, acc.1 + q.y));
        let hc = Pos2::new(hc.0 / 3.0, hc.1 / 3.0);
        assert!(dist(hc, end) < SZ * 0.35, "箭頭緊貼弧的末端");
    }

    #[test]
    fn ui_002_f5_error_is_warning_triangle_with_exclamation() {
        // spec: UI-002.F5(錯誤=警告三角形+驚嘆號)
        let s = shapes_of(Icon::Error);
        // 警告三角形:封閉 3 點輪廓、不填充、頂角朝上且置中
        let tri = s
            .iter()
            .filter_map(as_path)
            .find(|p| p.closed && p.points.len() == 3)
            .expect("警告三角形輪廓");
        assert_eq!(tri.fill, Color32::TRANSPARENT, "三角形僅輪廓");
        let top = tri
            .points
            .iter()
            .min_by(|a, b| a.y.partial_cmp(&b.y).unwrap())
            .unwrap();
        assert!((top.x - C.x).abs() < 1.0, "頂角朝上且置中");
        // 驚嘆號:垂直線段(豎線)+ 填充圓點
        let stem = s.iter().any(|sh| {
            matches!(sh, Shape::LineSegment { points, .. }
                if (points[0].x - points[1].x).abs() < 0.5
                    && (points[0].y - points[1].y).abs() > 2.0)
        });
        assert!(stem, "驚嘆號含垂直豎線");
        let dot = s.iter().find_map(as_circle).expect("驚嘆號含圓點");
        assert_eq!(dot.fill, WHITE);
        assert!(dot.center.y > top.y, "圓點在頂角下方");
        assert!((dot.center.x - C.x).abs() < 1.0, "圓點在垂直中線上");
    }

    #[test]
    fn ui_002_f5_volume_is_speaker_with_sound_waves() {
        // spec: UI-002.F5(音量開啟=喇叭+聲波)
        let s = shapes_of(Icon::Volume);
        let filled: Vec<&PathShape> = s
            .iter()
            .filter_map(as_path)
            .filter(|p| p.closed && p.fill != Color32::TRANSPARENT)
            .collect();
        assert!(filled.len() >= 2, "喇叭本體+喇叭口(至少兩個填充多邊形)");
        let waves: Vec<&PathShape> = s.iter().filter_map(as_path).filter(|p| !p.closed).collect();
        assert!(waves.len() >= 2, "兩段聲波弧");
        // 本體在左、喇叭口向右延伸(依 min_x 排序後相接)
        let mut sorted = filled.clone();
        sorted.sort_by(|a, b| x_span(a).0.total_cmp(&x_span(b).0));
        let (body, horn) = (sorted[0], sorted[1]);
        assert!(x_span(horn).0 >= x_span(body).1 - 0.5, "喇叭口與本體相連向右");
        // 聲波在右側(超出中心)
        let max_x = s
            .iter()
            .filter_map(as_path)
            .flat_map(|p| p.points.iter())
            .map(|q| q.x)
            .fold(f32::MIN, f32::max);
        assert!(max_x > C.x, "聲波延伸至中心右側");
    }

    #[test]
    fn ui_002_f5_muted_is_speaker_with_slash() {
        // spec: UI-002.F5(已靜音=喇叭+斜線)
        let s = shapes_of(Icon::Muted);
        let filled: Vec<&PathShape> = s
            .iter()
            .filter_map(as_path)
            .filter(|p| p.closed && p.fill != Color32::TRANSPARENT)
            .collect();
        assert!(filled.len() >= 2, "含喇叭(本體+口)");
        // 斜線:跨越圖示中心的線段(左上→右下)
        let slash = s.iter().any(|sh| {
            matches!(sh, Shape::LineSegment { points, .. }
                if (points[0].x - C.x) * (points[1].x - C.x) < 0.0
                    && (points[0].y - C.y) * (points[1].y - C.y) < 0.0)
        });
        assert!(slash, "斜線跨越中心(與喇叭重疊)");
    }

    // spec: UI-009.F2(Compact = PiP 視窗輪廓+右下填充小矩形;Expand = 四角括號)
    #[test]
    fn ui_009_f2_compact_and_expand_icons() {
        // --- Compact:PiP — 描邊視窗輪廓 + 填充小矩形(右下、明顯較小)---
        let s = shapes(Icon::Compact, C, SZ, WHITE);
        let rects: Vec<&RectShape> = s.iter().filter_map(as_rect).collect();
        assert_eq!(rects.len(), 2, "PiP = 視窗輪廓 + 小型視窗");
        let frame = rects
            .iter()
            .find(|r| r.fill == Color32::TRANSPARENT)
            .expect("視窗輪廓:僅描邊不填充");
        let mini = rects.iter().find(|r| r.fill == WHITE).expect("小型視窗:填充");
        assert!(frame.stroke.width > 0.0, "輪廓有描邊");
        assert!(
            frame.rect.contains_rect(mini.rect),
            "小型視窗在輪廓內部(不越界)"
        );
        assert!(
            mini.rect.min.x > C.x && mini.rect.min.y > C.y,
            "小型視窗在右下象限"
        );
        let frame_area = frame.rect.width() * frame.rect.height();
        let mini_area = mini.rect.width() * mini.rect.height();
        assert!(mini_area < frame_area / 4.0, "小型視窗明顯較小");

        // --- Expand:四角括號 — 四條 3 點開放折線;90° 旋轉對稱 ---
        let s = shapes(Icon::Expand, C, SZ, WHITE);
        let paths: Vec<&PathShape> = s.iter().filter_map(as_path).collect();
        assert_eq!(paths.len(), 4, "四個角括號");
        let big = 0.40 * SZ;
        for t in &paths {
            assert!(!t.closed && t.points.len() == 3, "L 形 = 3 點開放折線");
            assert_eq!(t.fill, Color32::TRANSPARENT, "折線不填充");
            // 角點:兩座標皆大;臂端:恰好一個座標大、一個小。
            let corner = t
                .points
                .iter()
                .filter(|q| (q.x - C.x).abs() > big && (q.y - C.y).abs() > big)
                .count();
            assert_eq!(corner, 1, "恰一個角點");
            let ends = t
                .points
                .iter()
                .filter(|q| ((q.x - C.x).abs() > big) != ((q.y - C.y).abs() > big))
                .count();
            assert_eq!(ends, 2, "兩個臂端(一大一小)");
        }
        // 90° 旋轉對稱:點集在 (dx,dy) → (-dy,dx) 下不變。
        let pts: Vec<(f32, f32)> = paths
            .iter()
            .flat_map(|p| p.points.iter())
            .map(|q| (q.x - C.x, q.y - C.y))
            .collect();
        let norm = |v: &[(f32, f32)]| {
            let mut s = v.to_vec();
            s.sort_by(|a, b| {
                a.0.partial_cmp(&b.0)
                    .unwrap()
                    .then(a.1.partial_cmp(&b.1).unwrap())
            });
            s
        };
        let rotated: Vec<(f32, f32)> = pts.iter().map(|&(x, y)| (-y, x)).collect();
        assert_eq!(norm(&pts), norm(&rotated), "繞中心 90° 旋轉對稱");
    }

    #[test]
    fn ui_002_f5_note_has_head_stem_and_flag() {
        // spec: UI-002.F5(封面佔位符=音符)
        let s = shapes_of(Icon::Note);
        let has_round_head = s
            .iter()
            .any(|sh| as_circle(sh).is_some() || as_ellipse(sh).is_some());
        assert!(has_round_head, "音符含實體符頭(圓/橢圓)");
        let stem = s.iter().any(|sh| {
            matches!(sh, Shape::LineSegment { points, .. }
                if (points[0].x - points[1].x).abs() < 0.5
                    && (points[0].y - points[1].y).abs() > 2.0)
        });
        assert!(stem, "音符含垂直符幹");
        assert!(s.len() >= 3, "音符 = 符頭+符幹+旗號(至少三形狀)");
    }
}
