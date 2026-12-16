//! Programmatic icon design (T3.4): the app icon is a rounded-square
//! "radio dial" — warm amber face, white broadcast waves from a dot.
//!
//! Rendered procedurally so the same artwork serves the runtime window
//! icon (egui IconData) and the exported PNG/ICO/ICNS assets (see
//! `examples/gen_icons.rs`). Supersampled 4× then box-filtered down for
//! smooth edges.

/// App icon palette.
const BG_TOP: [u8; 3] = [244, 162, 89]; // amber
const BG_BOTTOM: [u8; 3] = [214, 94, 60]; // burnt orange
const FACE: [u8; 3] = [255, 248, 240]; // warm white

/// Render the app icon at `size`×`size`. Returns premultiply-free RGBA.
pub fn app_icon_rgba(size: u32) -> (Vec<u8>, u32, u32) {
    const SS: u32 = 4; // supersample factor
    let n = size * SS;
    let mut hi_res = vec![0u8; (n * n * 4) as usize];

    let radius = n as f32 * 0.22; // rounded-square corner
    // Wave origin: lower-left quadrant, like a broadcast antenna.
    let ox = n as f32 * 0.32;
    let oy = n as f32 * 0.68;

    for y in 0..n {
        for x in 0..n {
            let i = ((y * n + x) * 4) as usize;

            // Rounded-square coverage (supersampled, no extra AA needed).
            let outside = rounded_square_alpha(x as f32, y as f32, n as f32, radius);
            if outside <= 0.0 {
                hi_res[i + 3] = 0; // fully transparent
                continue;
            }

            // Vertical gradient background.
            let t = (y as f32 / n as f32).clamp(0.0, 1.0);
            let mut r = lerp(BG_TOP[0], BG_BOTTOM[0], t) as f32;
            let mut g = lerp(BG_TOP[1], BG_BOTTOM[1], t) as f32;
            let mut b = lerp(BG_TOP[2], BG_BOTTOM[2], t) as f32;

            // Broadcast waves: three arcs + center dot, all warm-white.
            let dist = ((x as f32 - ox).powi(2) + (y as f32 - oy).powi(2)).sqrt();
            let stroke = n as f32 * 0.045;
            let dot = dist < n as f32 * 0.07;
            let ring1 = (dist - n as f32 * 0.19).abs() < stroke;
            let ring2 = (dist - n as f32 * 0.33).abs() < stroke;
            let ring3 = (dist - n as f32 * 0.47).abs() < stroke;
            // Arcs open to the upper-right only (quarter arcs); the center
            // dot is always drawn (it's the wave origin).
            let quadrant = (x as f32 >= ox) || (y as f32 <= oy);
            if dot || (quadrant && (ring1 || ring2 || ring3)) {
                r = FACE[0] as f32;
                g = FACE[1] as f32;
                b = FACE[2] as f32;
            }

            hi_res[i] = r as u8;
            hi_res[i + 1] = g as u8;
            hi_res[i + 2] = b as u8;
            hi_res[i + 3] = (outside * 255.0) as u8;
        }
    }

    // Box-filter SS×SS → size.
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0u32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let j = (((y * SS + sy) * n + x * SS + sx) * 4) as usize;
                    for k in 0..4 {
                        acc[k] += hi_res[j + k] as u32;
                    }
                }
            }
            let i = ((y * size + x) * 4) as usize;
            for k in 0..4 {
                rgba[i + k] = (acc[k] / (SS * SS)) as u8;
            }
        }
    }
    (rgba, size, size)
}

/// 1.0 inside the rounded square, 0.0 outside; hard edge (AA comes from
/// supersampling).
fn rounded_square_alpha(x: f32, y: f32, n: f32, radius: f32) -> f32 {
    // Distance from the corner circles' centers.
    let lo = radius;
    let hi = n - radius;
    let cx = x.clamp(lo, hi);
    let cy = y.clamp(lo, hi);
    let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
    if d <= radius {
        1.0
    } else {
        0.0
    }
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_is_solid_at_center() {
        let (rgba, _, _) = app_icon_rgba(64);
        // Dot center ≈ (0.32·64, 0.68·64) = (20.5, 43.5).
        for (x, y) in [(20, 43), (21, 43), (21, 44), (22, 44)] {
            let i = ((y * 64 + x) * 4) as usize;
            assert_eq!(&rgba[i..i + 3], &[255, 248, 240], "dot pixel ({x},{y})");
        }
    }

    #[test]
    fn icon_has_transparent_corners_and_opaque_center() {
        let (rgba, w, h) = app_icon_rgba(64);
        assert_eq!((w, h), (64, 64));
        // Corner (outside rounded square) → transparent.
        assert_eq!(rgba[3], 0);
        // Center → opaque.
        let ci = ((32 * 64 + 32) * 4 + 3) as usize;
        assert_eq!(rgba[ci], 255);
    }

    #[test]
    fn sizes_work() {
        for s in [16, 128, 512] {
            let (rgba, w, h) = app_icon_rgba(s);
            assert_eq!(rgba.len(), (s * s * 4) as usize);
            assert_eq!((w, h), (s, s));
        }
    }
}
