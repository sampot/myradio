# MyRadio

<img src="assets/icons/myradio-256.png" width="96" alt="MyRadio 圖示">

極簡跨平台網路電台播放程式 — 純 Rust(無 Electron/Tauri)。

[![CI](../../actions/workflows/ci.yml/badge.svg)](../../actions/workflows/ci.yml)

## 功能

- **電台庫**:新增/編輯/刪除、我的最愛、最近收聽、播放次數統計(本地 SQLite)
- **電台資料庫本地化**:Radio Browser 前 2 萬台**內建初始資料**裝好即可離線搜尋;完整目錄(≈7 萬筆)同步到本地 SQLite,**搜尋不連遠端 API**;之後每週自動更新(可關)+ 手動更新
- **Radio Browser 搜尋**:關鍵字+國家/語言/標籤/codec 篩選、一鍵入庫(自動去重)
- **播放引擎**:MP3 / AAC-LC / **HE-AAC(AAC+)** / **Opus** / **HLS(m3u8 + TS/fMP4)**,純 Rust 解碼(無外部程式),串流中斷自動重連(指數退避)
- **匯出/匯入**:電台庫 JSON 備份與匯入(跳過/覆蓋策略、近重複提示)
- **個人化**:深色/淺色/跟隨系統主題 + 6 色強調色;快捷鍵可自訂(含修飾鍵驗證)
- **開機啟動**:隨登入自動啟動(per-user 原生機制,免管理員)
- **曲目資訊**:ICY metadata 即時顯示,過長標題跑馬燈捲動
- **系統匣**:三狀態圖示、常駐播放、關閉視窗收進系統匣
- **全域快捷鍵**:背景也能播放/暫停、換台、調整音量
- 輕量:idle 記憶體 < 200 MB、冷啟動 < 2 秒(See SPEC NFR-01)

## 安裝

至 [Releases](../../releases) 下載對應平台安裝包:

| 平台 | 檔案 |
|---|---|
| macOS | `MyRadio-x.y.z.dmg`(Apple Silicon) |
| Windows | `MyRadio-x.y.z-setup.exe`(per-user,免管理員) |
| Linux | `.deb`(Debian/Ubuntu)或 `.AppImage` |

> ⚠️ 發佈套件目前**未簽章/未公證**:
> - macOS:首次開啟需右鍵→打開(或 `xattr -dr com.apple.quarantine /Applications/MyRadio.app`)
> - Linux:AppImage 需 `chmod +x`
>
> 詳細說明見 [docs/packaging.md](docs/packaging.md)。

## 從原始碼建置

需求:Rust stable(1.75+)、各平台原生依賴見 [CI workflow](.github/workflows/ci.yml)。

```sh
cargo run --release          # 直接執行
cargo run --example gen_icons # 重新產生圖示資產
./scripts/package-macos.sh   # macOS:.app + .dmg(見 scripts/)
```

## 快捷鍵

| 快捷鍵(macOS / 其他) | 功能 |
|---|---|
| `⌘⌥P` / `Ctrl+Alt+P` | 播放/暫停 |
| `⌘⌥↑` / `Ctrl+Alt+↑` | 音量 +5 |
| `⌘⌥↓` / `Ctrl+Alt+↓` | 音量 −5 |
| `⌘⌥→` / `Ctrl+Alt+→` | 下一台 |
| `⌘⌥←` / `Ctrl+Alt+←` | 上一台 |

快捷鍵被其他程式佔用時,app 會提示但不影響其他功能;亦可於設定頁重新綁定(至少一個修飾鍵)或一鍵恢復預設。

## 已知限制

- **加密串流(HLS AES-128)不支援**:遇台明確提示、不無限重試
- AC-3 等罕見格式不支援(明確提示);LL-HLS/DASH 不在支援範圍
- **暫停 = 斷線**:恢復播放時接回直播邊緣(無時間平移)
- 音量為軟體增益(PCM),非系統音量

## 開發

```sh
cargo test                        # 單元測試
cargo test -- --ignored           # 需網路/音效裝置的端對端測試
cargo clippy -p myradio --all-targets -- -D warnings
```

設定檔:`~/.config/myradio/config.json` · 資料庫與日誌:`~/Library/Application Support/myradio/`(macOS;含電台庫 `myradio.db` 與電台目錄鏡像 `radio-browser.db`)

電台資料由 [radio-browser.info](https://www.radio-browser.info/)(社群維護)提供。

## 授權

MIT