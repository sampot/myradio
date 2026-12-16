# 打包與散布(T3.5/T3.6)

三平台打包脚本:`scripts/package-{macos,linux}.sh`、`scripts/package-windows.ps1`。
Release 由 `.github/workflows/release.yml`(tag `v*` 觸發)自動建置並發布 draft release。

## macOS

```sh
cargo run --example gen_icons   # 先產生 PNG 資產
./scripts/make-iconset.sh       # PNG → MyRadio.icns
./scripts/package-macos.sh      # → dist/MyRadio.app + MyRadio-<ver>.dmg
```

### 簽章與公證

脚本預設 **ad-hoc 簽章**(`codesign --sign -`):本機可用,但散布時
Gatekeeper 會擋未公證的 app。正式散布需:

1. Apple Developer 帳號($99/年)與 "Developer ID Application" 憑證
2. 環境變數:

```sh
export MACOS_SIGNING_IDENTITY="Developer ID Application: Your Name (TEAMID)"
export MACOS_NOTARIZE_APPLE_ID="you@example.com"
export MACOS_NOTARIZE_TEAM_ID="TEAMID"
export MACOS_NOTARIZE_PASSWORD="app-specific-password"  # appleid.apple.com 產生
```

脚本會自動 `codesign --options runtime` → `notarytool submit --wait` →
`stapler staple`。

### 無憑證(unassigned)路徑

- **自用/內測**:接收端執行一次
  `xattr -dr com.apple.quarantine /Applications/MyRadio.app` 即可開啟
- **Homebrew tap**:公式指向 release 的 .dmg,`sha256` 由 release workflow
  提供;使用者仍需上記 xattr(或自行公證)
- 長久之計:加入 Apple Developer Program 走正式公證

## Windows

- NSIS 3(per-user 安裝,免管理員);腳本:`packaging/windows/installer.nsi`
- CI(chocolatey 裝 NSIS)或本機:`makensis /DAPP_VERSION=x.y.z packaging/windows/installer.nsi`
- 未簽章的 .exe 會觸發 SmartScreen「仍要執行」;正式散布需 OV/EV 憑證
  或Azure Trusted Signing(v0.2 評估)

## Linux

- `.deb`:`dpkg-deb` 直接打包(含 desktop entry + hicolor 圖示)
- `AppImage`:linuxdeploy(首次自動下載);本機執行需 FUSE
  (`sudo apt install libfuse2` 或 `--appimage-extract-and-run`)

## 版本同步

版本來源唯一:`Cargo.toml [package] version`。各腳本與 workflow 都由
`cargo metadata` / Cargo.toml 讀取,發版只改這一個地方:

```sh
# 發版流程
vim Cargo.toml            # version = "0.1.0" → "0.2.0"
git commit -am "release v0.2.0" && git tag v0.2.0
git push && git push --tags   # → release.yml 自動跑三平台
```