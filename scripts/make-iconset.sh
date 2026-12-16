#!/bin/bash
# 從 assets/icons 的 PNG 產生 macOS MyRadio.icns(T3.4)。
# 需求:macOS 內建 iconutil/sips;先跑 `cargo run --example gen_icons`。
set -euo pipefail
cd "$(dirname "$0")/.."

SRC=assets/icons
OUT=assets/MyRadio.iconset
mkdir -p "$OUT"

# iconutil 命名慣例:@2x 檔對應 2 倍尺寸
cp "$SRC/myradio-16.png"   "$OUT/icon_16x16.png"
cp "$SRC/myradio-32.png"   "$OUT/icon_16x16@2x.png"
cp "$SRC/myradio-32.png"   "$OUT/icon_32x32.png"
cp "$SRC/myradio-64.png"   "$OUT/icon_32x32@2x.png"
cp "$SRC/myradio-128.png"  "$OUT/icon_128x128.png"
cp "$SRC/myradio-256.png"  "$OUT/icon_128x128@2x.png"
cp "$SRC/myradio-256.png"  "$OUT/icon_256x256.png"
cp "$SRC/myradio-512.png"  "$OUT/icon_256x256@2x.png"
cp "$SRC/myradio-512.png"  "$OUT/icon_512x512.png"
cp "$SRC/myradio-1024.png" "$OUT/icon_512x512@2x.png"

iconutil -c icns "$OUT" -o assets/MyRadio.icns
rm -rf "$OUT"
echo "wrote assets/MyRadio.icns"