//! Generate icon assets from the procedural design (T3.4).
//!
//! Run: `cargo run --example gen_icons`
//!
//! Writes:
//! - `assets/icons/myradio-{16,24,32,48,64,128,256,512,1024}.png`
//! - `assets/icons/myradio.ico` (16+32+48+256 — Windows)
//! - `assets/icons/hicolor/.../myradio.png` (Linux icon-theme layout)
//!
//! macOS `.icns` is produced separately by `scripts/make-iconset.sh`
//! (iconutil needs an `.iconset` folder).

use std::fs;
use std::path::Path;

use image::RgbaImage;

const PNG_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256, 512, 1024];
const ICO_SIZES: &[u32] = &[16, 32, 48, 256];
const HICOLOR_SIZES: &[u32] = &[16, 22, 24, 32, 48, 64, 128, 256, 512];

fn main() {
    let out = Path::new("assets/icons");
    fs::create_dir_all(out).expect("create assets/icons");

    // Render each size once, keep the ICO set in memory.
    let mut ico_images: Vec<(u32, RgbaImage)> = Vec::new();
    for &size in PNG_SIZES {
        let img = render(size);
        let path = out.join(format!("myradio-{size}.png"));
        img.save_with_format(&path, image::ImageFormat::Png)
            .unwrap_or_else(|e| panic!("save {}: {e}", path.display()));
        println!("wrote {}", path.display());
        if ICO_SIZES.contains(&size) {
            ico_images.push((size, img));
        }
    }

    // Windows .ico (frames are PNG-compressed inside, per ICO spec 2010+)
    let ico_path = out.join("myradio.ico");
    let frames: Vec<_> = ico_images
        .iter()
        .map(|(_, img)| {
            image::codecs::ico::IcoFrame::as_png(
                img.as_raw(),
                img.width(),
                img.height(),
                image::ExtendedColorType::Rgba8,
            )
            .expect("ico frame")
        })
        .collect();
    image::codecs::ico::IcoEncoder::new(fs::File::create(&ico_path).expect("create ico"))
        .encode_images(&frames)
        .expect("encode ico");
    println!("wrote {}", ico_path.display());

    // Linux hicolor layout
    for &size in HICOLOR_SIZES {
        let dir = out.join("hicolor").join(format!("{size}x{size}")).join("apps");
        fs::create_dir_all(&dir).expect("create hicolor dir");
        let img = render(size);
        let path = dir.join("myradio.png");
        img.save_with_format(&path, image::ImageFormat::Png)
            .unwrap_or_else(|e| panic!("save {}: {e}", path.display()));
    }
    println!("wrote hicolor tree under {}", out.display());
}

fn render(size: u32) -> RgbaImage {
    let (rgba, w, h) = myradio::icons::app_icon_rgba(size);
    RgbaImage::from_raw(w, h, rgba).expect("valid image dims")
}