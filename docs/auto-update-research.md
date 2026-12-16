# 自動更新方案調研(T3.10)

結論:**v0.1.0 不做自動更新,延期至 v0.2**。以下为評估紀錄。

## 需求

- 純 Rust、無 Tauri/Electron 生態可供直接取用(其 updater 綁 Tauri 框架)。
- 三平台:macOS(.app 内嵌)、Windows(per-user exe)、Linux(AppImage/deb)。

## 選項評估

### A. Sparkle(macOS 事實標準)
- _via_sparkle / sparkly crate 可從 Rust 呼叫 Objective-C API。
- 限制:只解 macOS;需 EdDSA 簽章金鑰管理;app 必須已簽章+公證才順。
- 成本:中。只有單平台收益。

### B. self-update 自製(三平台)
- 做法:檢查 GitHub Releases API → 下載 artifact → 校验 sha256 →
  替換(executable 自我替換 in Windows 需透過 helper/重啟;macOS _replace
  running .app 需先退出;Linux 取決於 package manager)。
- 限制:平台差異大、邊角多(正則執行中替換、權限、Gatekeeper 重評)。
  「簡陋方案」的維護成本被低估,且更新失敗卡在半路的 UX 風險高。
- 成本:高。不建議。

### C. 僅提示更新(lite,推薦 v0.2 首步)
- 啟動時(或每日一次)打 GitHub Releases `latest` API,有新版就在狀態列
  顯示「有更新:vX.Y.Z」+ 開啟 release 頁按鈕。**不下載不自動安裝**。
- 成本:低(半個工作天)、零更新失敗風險、三平台一致。
- 需求端:Release workflow 已產 artifacts + tag,資料源現成。

### D. 交給套件管理器
- macOS:Homebrew cask(`auto_updates true` 時 brew 會自動upgrade)。
- Linux:Flathub/Snap 自帶更新。Windows:winget 目前無自動更新。
- 成本:低(公開發表公式),但覆蓋率取決於使用者怎么裝。

## 決定

1. **v0.1.0**:無自動更新;README 指引至 Releases 頁手动更新。
2. **v0.2**:做 **C(lite 提示)+ D(Homebrew cask)**;
   若市場反應需要 truly silent update,再評估 A(僅 mac)或
   B(全平台,預設 opt-in)。

## 附注

- 无论哪个方案,更新下载必须走 HTTPS + 校验(RSSI/Builds JSON 的
  EdDSA 或 release artifact 的 sha256),避免 downgrade/MitM。
- GitHub API rate limit(未認證 60 req/h/機器)對「每日一次」檢查無壓力。