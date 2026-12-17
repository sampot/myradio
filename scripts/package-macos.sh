#!/bin/bash
# macOS 打包(T3.5):release 建置 → MyRadio.app → MyRadio-<ver>.dmg
#
# 用法:./scripts/package-macos.sh
# 產出:dist/MyRadio.app、dist/MyRadio-<version>.dmg
#
# 簽章/公證(選填,需 Apple Developer 帳號):
#   export MACOS_SIGNING_IDENTITY="Developer ID Application: ..."
#   export MACOS_NOTARIZE_APPLE_ID="you@example.com"   # + app 專用密碼:
#   export MACOS_NOTARIZE_TEAM_ID="ABCDE12345"
#   export MACOS_NOTARIZE_PASSWORD="xxxx-xxxx-xxxx-xxxx"
# 未設定時採 ad-hoc 簽章(本機可用,散佈會被 Gatekeeper 擋 — 見
# docs/packaging.md 的 unassigned 路徑說明)。
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(cargo metadata --no-deps --format-version 1 | python3 -c "import json,sys;print(next(p['version'] for p in json.load(sys.stdin)['packages'] if p['name']=='myradio'))")
TARGET=$(rustc -vV | sed -n 's/^host: //p')
APP="dist/MyRadio.app"
DIST="dist"

echo "==> build release ($TARGET) v$VERSION"
cargo build --release --target "$TARGET"

echo "==> bundle $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "target/$TARGET/release/myradio" "$APP/Contents/MacOS/MyRadio"
cp assets/MyRadio.icns "$APP/Contents/Resources/"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>MyRadio</string>
  <key>CFBundleDisplayName</key><string>MyRadio</string>
  <key>CFBundleIdentifier</key><string>tw.sampot.myradio</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleExecutable</key><string>MyRadio</string>
  <key>CFBundleIconFile</key><string>MyRadio</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>MyRadio 不會使用麥克風。</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
</dict>
</plist>
PLIST

echo "==> sign"
if [[ -n "${MACOS_SIGNING_IDENTITY:-}" ]]; then
  codesign --force --options runtime --sign "$MACOS_SIGNING_IDENTITY" "$APP"
  echo "    signed with Developer ID"
else
  codesign --force --sign - "$APP"
  echo "    ad-hoc signed (set MACOS_SIGNING_IDENTITY for distribution)"
fi

# 公證 + stapler(選填)
if [[ -n "${MACOS_NOTARIZE_APPLE_ID:-}" && -n "${MACOS_NOTARIZE_PASSWORD:-}" ]]; then
  echo "==> notarize (zip → notarytool → staple)"
  ZIP="$DIST/MyRadio-notarize.zip"
  ditto -c -k --keepParent "$APP" "$ZIP"
  xcrun notarytool submit "$ZIP" \
    --apple-id "$MACOS_NOTARIZE_APPLE_ID" \
    --team-id "${MACOS_NOTARIZE_TEAM_ID:-}" \
    --password "$MACOS_NOTARIZE_PASSWORD" \
    --wait
  xcrun stapler staple "$APP"
  rm -f "$ZIP"
fi

echo "==> dmg"
STAGE="$DIST/dmg-staging"
rm -rf "$STAGE" && mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DIST/MyRadio-$VERSION.dmg"
hdiutil create -volname "MyRadio" -srcfolder "$STAGE" -ov -format UDZO \
  "$DIST/MyRadio-$VERSION.dmg"
rm -rf "$STAGE"

echo "==> done:"
echo "    $APP"
echo "    $DIST/MyRadio-$VERSION.dmg"