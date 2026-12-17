# MyRadio 規格書(概覽與入口)

| 項目 | 內容 |
|---|---|
| 專案名稱 | MyRadio(暫定) |
| 文件版本 | v0.3 |
| 日期 | 2026-12-17 |
| 狀態 | **需求明細已遷移至 [`specs/`](specs/README.md)**(ADR-001);本檔僅為概覽 |
| 需求 of truth | [`specs/`](specs/README.md)(條款 ID:`AU/LI/SR/UI/SY-NNN.Fn/.Nn`) |
| 開發流程 | [`specs/PROCESS.md`](specs/PROCESS.md)、章程 [`AGENTS.md`](AGENTS.md) |
| 技術參考 | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)、[`docs/FORMAT-MATRIX.md`](docs/FORMAT-MATRIX.md) |
| 相關文件 | `PLAN.md`(歷史里程碑記錄)、`CHANGELOG.md` |

> v0.2 之前的舊版需求編號(FR-01~FR-14、NFR-01~06)已退役;
> 新舊對照表見 [`specs/README.md`](specs/README.md)。

---

## 1. 專案概述

### 1.1 目標
開發一款輕量、跨平台的桌面網路電台播放器。**純 Rust 實作**,單一 codebase 支援 macOS / Windows / Linux,macOS 為第一優先發布平台。

### 1.2 產品定位
- 輕量:小體積、低記憶體、低 CPU
- 無帳號、無遙測、隱私優先(SY-010)
- 內建數萬個電台搜尋(Radio Browser 開放目錄);v0.2.0 起目錄落地本地資料庫,裝好即可離線搜尋(SR-002)
- 背景播放:系統匣 + 全域快捷鍵
- UI 採自繪設計語言(參考 Spotify / ncspot 風格),非 OS 原生控件

### 1.3 目標平台

| 平台 | 最低版本 | 優先級 | 音訊後端 |
|---|---|---|---|
| macOS | 11+ | P0 | CoreAudio |
| Windows | 10 | P0 | WASAPI |
| Linux | 含 pipewire 或 pulseaudio 之發行版 | P1 | pipewire / pulseaudio |

### 1.4 名詞定義

| 名詞 | 定義 |
|---|---|
| ICY metadata | Shoutcast/Icecast 伺服器注入音訊串流中的文字中繼資料(`StreamTitle='...'` 等) |
| Icecast / Shoutcast | 兩大網路廣播串流伺服器軟體 |
| Radio Browser | 免費開放的社群電台目錄 API(radio-browser.info) |
| HLS | HTTP Live Streaming(m3u8 播放清單 + TS/fMP4 分段) |
| ADTS | Audio Data Transport Stream,AAC 的封框格式(Icecast AAC 串流最常見) |
| HE-AAC / AAC+ | AAC+ High Efficiency,含 SBR/PS 延伸的 AAC profile |

---

## 2. 範圍

### 2.1 MVP(P0)功能範圍
1. 電台庫管理(手動新增/編輯/刪除、我的最愛、排序)— LI-001/LI-002
2. 播放核心(播放/暫停/停止、音量、緩衝、斷線自動重連)— AU-001~AU-004
3. Radio Browser 電台搜尋與一鍵入庫(本地優先)— SR-001
4. ICY 中繼資料顯示(現在播放曲目)— AU-005
5. 系統匣(圖示、選單、關閉最小化)— SY-001
6. 全域快捷鍵 — SY-002
7. 資料持久化(SQLite + JSON 設定)— SY-003
8. 三平台打包(macOS 優先)— SY-008

### 2.2 本期明確排除
Podcast、錄音、time-shift 暫停(回拖)、AirPlay/DLNA 投放、等化器、自動更新(列為 P1/P2,見 2.3)。

### 2.3 版本規劃

| 版本 | 範圍 |
|---|---|
| **P0 — MVP v0.1.0(已發布)** | 2.1 全部 |
| **v0.1.1(已 commit,未發布)** | 串流強固性:循環片段偵測與來源自癒(AU-007) |
| **v0.2.0(已 commit,未發布)** | 電台資料庫本地化:本地鏡像 + 批次同步 + 內建初始資料庫(SR-001/SR-002);移除 clickcount 回報 |
| **P1 — v0.2 池** | 睡眠計時器、ffmpeg fallback(HLS/Opus/HE-AAC)、錄音、繁中/英文 i18n、清單匯入匯出、主題手動切換、開機啟動、快捷鍵自訂、播放歷史視覺化 |
| **P2 — Backlog** | Time-shift 暫停(滾動緩衝)、Podcast 模組、等化器、投放到其他裝置、自動更新 |

---

## 3. 需求索引

**需求明細以 [`specs/`](specs/README.md) 為準**(25 份規格、穩定條款 ID):

| 領域 | 前綴 | 內容 |
|---|---|---|
| [audio](specs/audio/) | AU | 播放控制、音量、重連、緩衝、ICY、錯誤、循環自癒 |
| [library](specs/library/) | LI | 電台庫管理、我的最愛與最近收聽 |
| [search](specs/search/) | SR | 本地優先搜尋、目錄鏡像與內建初始資料庫 |
| [ui](specs/ui/) | UI | 主視窗、播放列、編輯器、主題 |
| [system](specs/system/) | SY | 系統匣、快捷鍵、持久化、設定、效能/可靠/格式/發布/維護/隱私 |

完整索引與Status 見 [`specs/README.md`](specs/README.md)。

---

## 4. 風險與假設

| ID | 風險/假設 | 影響 | 緩解 |
|---|---|---|---|
| R1 | AAC-ADTS 與 symphonia 實際相容性未驗證 | 高 | M0 已實測通過(見 SY-007、docs/M0-RESULTS.md) |
| R2 | HE-AAC(SBR)不支援比率高 | 中 | M0 統計;v0.2 ffmpeg(SY-007.N4) |
| R3 | HLS 電台在 MVP 無法播放 | 中 | 搜尋結果與手動新增時標註;v0.2 補 |
| R4 | macOS 簽章/公證流程成本 | 低 | 個人使用先 unasigned;M3 補流程(SY-008) |
| R5 | egui/wgpu 記憶體或 Linux 相容性 | 低 | M0 實測;必要時降 egui 預設 glow 渲染 |
| R6 | Radio Browser API 異動/限流 | 低 | 鏡像容錯 + 解析層隔離;搜尋走本地庫,API 異動僅影響同步與降級路徑 |
| R7 | 範圍蔓延(podcast/錄音誘惑) | 中 | 嚴格照 spec;新需求進 v0.2 池 |
| R8 | 內建初始資料庫快照過期/膨脹 | 低 | 快照含 `generated_at`,過期自動被完整同步取代;發布前重跑 `cargo run --example gen_rb_seed`(SR-002) |
| R9 | 鏡像庫損毀(電源/磁碟異常) | 低 | 原子換檔使損壞視窗極小;開啟失敗即降級遠端搜尋 + 提示重新同步 |
| A1 | 假設:單人開發、本機已有 Rust toolchain | — | 環境需求見 PLAN.md §8 |

---

## 5. MVP 驗收總則(Definition of Done)

- [x] 可新增/搜尋/我的最愛/播放至少 3 個真實電台(含 MP3 與 AAC 各一)
- [x] 中斷網路後搜尋仍可用(本地庫已同步或已匯入初始資料);還原網路後同步自動接續
- [x] 斷線自動重連並恢復播放
- [x] ICY 電台顯示曲目名稱;非 ICY 電台正常降級
- [x] 系統匣與全域快捷鍵三平台可用(macOS 必驗;Win/Linux build 通過 + 手動抽驗)
- [x] 重啟後電台庫/音量/視窗狀態保留
- [x] 連續播放 1 小時無崩潰、無音訊中斷(非網路因素)
- [x] 三平台均可 build 出可執行檔(macOS .dmg / Windows 安裝程式 / Linux AppImage)
- [x] `cargo test` 全綠;日誌檔正常滾動

> 各需求的驗收細項見各 spec 的 Acceptance 章節。