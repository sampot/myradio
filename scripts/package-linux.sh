#!/bin/bash
# Linux 打包(T3.6):AppImage + .deb
#
# 用法(於 Ubuntu/Debian):./scripts/package-linux.sh
# 依賴:cargo build 已通過;AppImage 需 network(linuxdeploy 自動下載);
#       .deb 需 dpkg-deb(預設安裝)。
# 產出:dist/MyRadio-<ver>.AppImage、dist/myradio_<ver>_amd64.deb
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(cargo metadata --no-deps --format-version 1 | python3 -c "import json,sys;print(next(p['version'] for p in json.load(sys.stdin)['packages'] if p['name']=='myradio'))")
echo "==> build release v$VERSION"
cargo build --release

mkdir -p dist

# ---------- .deb ----------
echo "==> .deb"
DEB_ROOT="dist/deb-root"
rm -rf "$DEB_ROOT"
# NOTE: plain mkdir+cp instead of `install -D` — the runner's install
# failed with a bare "No such file or directory" on 2026-12-16 first run.
mkdir -p "$DEB_ROOT/usr/bin" "$DEB_ROOT/DEBIAN" \
  "$DEB_ROOT/usr/share/icons/hicolor/512x512/apps" \
  "$DEB_ROOT/usr/share/icons/hicolor/256x256/apps" \
  "$DEB_ROOT/usr/share/applications"
cp target/release/myradio "$DEB_ROOT/usr/bin/myradio"
chmod 755 "$DEB_ROOT/usr/bin/myradio"
cp assets/icons/hicolor/512x512/apps/myradio.png \
  "$DEB_ROOT/usr/share/icons/hicolor/512x512/apps/myradio.png"
cp assets/icons/hicolor/256x256/apps/myradio.png \
  "$DEB_ROOT/usr/share/icons/hicolor/256x256/apps/myradio.png"
cat > "$DEB_ROOT/usr/share/applications/myradio.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=MyRadio
Comment=Lightweight internet radio player
Exec=myradio
Icon=myradio
Categories=AudioVideo;Audio;Player;
Terminal=false
DESKTOP
cat > "$DEB_ROOT/DEBIAN/control" <<CTRL
Package: myradio
Version: $VERSION
Section: sound
Priority: optional
Architecture: $(dpkg --print-architecture)
Maintainer: sampot <sam@sampot.dev>
Depends: libgtk-3-0
Description: MyRadio — lightweight cross-platform internet radio player
  Pure-Rust desktop radio player (MP3/AAC via ICY). Features library,
  Radio Browser search, system tray and global hotkeys.
CTRL
dpkg-deb --build "$DEB_ROOT" "dist/myradio_${VERSION}_$(dpkg --print-architecture).deb"
rm -rf "$DEB_ROOT"

# ---------- AppImage ----------
echo "==> AppImage (linuxdeploy)"
if ! command -v linuxdeploy >/dev/null 2>&1; then
  curl -fsSL -o linuxdeploy \
    "https://github.com/linuxdeploy/linuxdeploy/releases/latest/download/linuxdeploy-x86_64.AppImage"
  chmod +x linuxdeploy
  export LINUXDEPLOY="$PWD/linuxdeploy"
fi
LDEPLOY="${LINUXDEPLOY:-linuxdeploy}"
APPDIR="dist/AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" "$APPDIR/usr/share/icons/hicolor/512x512/apps"
cp target/release/myradio "$APPDIR/usr/bin/myradio"
cp assets/icons/hicolor/512x512/apps/myradio.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/"
cat > "$APPDIR/usr/share/applications/myradio.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=MyRadio
Exec=myradio
Icon=myradio
Categories=AudioVideo;Audio;Player;
DESKTOP
"$LDEPLOY" --appdir "$APPDIR" --output appimage || \
  echo "    AppImage 建置失敗(缺 FUSE?);.deb 仍可用"
mv -v MyRadio*.AppImage dist/ 2>/dev/null || true
rm -rf "$APPDIR"

echo "==> done: $(ls dist/*.deb dist/*.AppImage 2>/dev/null || true)"