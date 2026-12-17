# MyRadio 開發計畫書(Project Plan)

| 項目 | 內容 |
|---|---|
| 文件版本 | v0.1 |
| 日期 | 2026-12-16 |
| 依據 | `SPEC.md` v0.1 |
| 開發模式 | 單人開發 |
| 進度追蹤 | 完成項將 `[ ]` 勾為 `[x]`;偏離 >150% 工時需更新本文件 |

---

## 1. 目標與範圍

依 `SPEC.md`:交付純 Rust 跨平台桌面電台播放器 MVP(P0),macOS 優先、三平台可 build。音訊管線(串流→ICY→symphonia→cpal)為核心技術風險,**以 M0 spike 先行驗證**。

---

## 2. 里程碑總覽

| 里程碑 | 目標 | 預估工時 | 出口條件(Exit Criteria) |
|---|---|---|---|
| **M0** | 音訊管線 spike 驗證 | 1–2 天 | 見 §3;產出 `docs/M0-RESULTS.md` |
| **M1** | MVP 核心:資料層 + 音訊引擎產品化 + 主視窗 | 4–6 天 | 見 §4.5 |
| **M2** | 整合:搜尋 + 中繼資料 UI + 系統匣 + 快捷鍵 | 3–5 天 | 見 §5.4 |
| **M3** | 打磨與發布:設定頁、主題、打包、CI | 3–4 天 | 見 §6.4 |
| **v0.2** | P1 功能池(睡眠計時器、ffmpeg fallback、錄音、i18n…) | 另估 | 見 SPEC §2.3 |

**MVP 總計:約 11–17 個工作天。** 時程視個人投入時間而定(全職 ≈ 2.5–3.5 週;每日 2 小時 ≈ 1.5–2.5 個月)。

依賴鏈:M0 → M1 → M2 → M3,嚴格順序(M1 的音訊引擎直接由 M0 原型產品化)。

---

## 3. M0 — 音訊管線 Spike(1–2 天)

> 目的:在寫任何正式 UI 前,驗證最大技術風險。允許髒程式碼,置於 `spike/` 目錄(不進主線)。

### 3.1 任務

- [x] **T0.1 專案腳手架**:`cargo init`;引入 eframe + 依賴;確認本機(macOS)build/run 通過
- [x] **T0.2 依賴編譯驗證**:以下 crates 全部編譯通過並寫最小測試
  - `symphonia`(features:`mp3` `aac` `isomp4` `flac` `vorbis` `ogg` `wav`)
  - `cpal`、`reqwest`(rustls-tls)、`tray-icon`、`global-hotkey`、`rusqlite`(bundled)
- [x] **T0.3 串流播放原型**:reqwest 拉串流 → symphonia 解碼(non-seekable bytes 流)→ cpal 輸出
  - 測試電台(2026-12-16 經 Radio Browser API 確認 live;失效則用 `codec=MP3&hidebroken=true&order=clickcount` 重取):
    - MP3 320k:`https://icecast.walmradio.com:8443/classic`(Classic Vinyl HD)
    - AAC 128k:`https://xmas-node1.zip.wf/live.aac`(Christmas FM)
  - 驗證:連續播放 ≥ 10 分鐘、無雜音/爆音、停止 promptly
- [x] **T0.4 AAC 相容性實測**:T0.3 的 AAC 電台若失敗,記錄symphonia 錯誤;測 ADTS vs fMP4;試 `symphonia-all` feature;結論回填 SPEC §7
- [x] **T0.5 ICY metadata 驗證**:
  - 先以 `curl -sD - -o /dev/null -H 'Icy-MetaData: 1' <url> --max-time 5` 檢查回應頭是否有 `ICY-Meta-Interval`
  - 有者:實作剝離器原型,確認 `StreamTitle` 可解析(找 2–3 個已知有 metadata 的電台)
  - 無者:記錄降級行為可行
- [x] **T0.6 重連原型**:kill 連線(或斷網)→ 指數退避重連 → 恢復播放;確認buffer 重置正確
- [x] **T0.7 資源量測**:idle 與播放中記憶體/CPU(為 NFR-01 建立基準)
- [x] **T0.8 結論文件** `docs/M0-RESULTS.md`:格式矩陣實測結果、metadata 可行性、問題清單、對 M1 的調整建議

### 3.2 出口條件
- MP3 與 AAC 電台各一穩定播放 ≥ 10 分鐘(或已確認 ffmpeg fallback 為必要且範圍明確)
- ICY metadata 至少一個電台成功解析(或確認普遍不可行、降級方案定稿)
- 重連原型可用;T0.7 數據記錄完成
- **決策點**:若 AAC 完全不可行 → M1 排入 ffmpeg fallback(工時 +2 天),SPEC §7 修訂

---

## 4. M1 — MVP 核心(4–6 天)

### 4.1 任務

**骨架與基建**
- [x] T1.1 模組目錄落地:`src/{app.rs, ui/, audio/{stream,decode,buffer,output,reconnect}.rs, library/, search/, config.rs, tray.rs, hotkeys.rs}`
- [x] T1.2 日誌基建:tracing + 滾動日誌檔(使用者資料目錄)
- [x] T1.3 CI 骨架:GitHub Actions 三平台 `cargo build` + `cargo test`(M1 起綠)

**資料層**
- [x] T1.4 SQLite migration 框架 + schema v1(SPEC §5.5)
- [x] T1.5 `library/` StationRepo:CRUD、我的最愛、sort_order、play_history
- [x] T1.6 `config.rs`:讀寫 SPEC §5.6 設定、預設值、損壞時重建
- [x] T1.7 單元測試:CRUD、重複 URL、history、config round-trip

**音訊引擎(M0 原型產品化)**
- [x] T1.8 Command/Event 協議定義(`Command::{Play, Pause, Resume, Stop, Next, Prev, SetVolume, Mute, Retry}` / `Event::{State, Metadata, Volume, Error}`)
- [x] T1.9 音訊執行緒完整生命週期:播放→暫停(斷線丟緩衝)→繼續→換台→停止;無殘留聲音
- [x] T1.10 重連狀態機產品化(FR-04:退避序列、狀態事件、可取消)
- [x] T1.11 有界 buffer + 背壓 + 高/低水位狀態(FR-05)
- [x] T1.12 音量增益 + 靜音 + 持久化(FR-03)
- [x] T1.13 錯誤分類(FR-13)與逾時(NFR-02)
- [x] T1.14 整合測試:對真實電台播放 5 分鐘腳本(可選,手動 checklist 亦可)

**UI 骨架**
- [x] T1.15 主視窗版面(SPEC §6.1):清單 + 播放列 + 選單列(File/View/Help 基本項)
- [x] T1.16 電台清單:讀 DB、★ favorite、playing 高亮、雙擊播放、右鍵選單(播放/favorite/刪除)
- [x] T1.17 播放列:⏮ ⏯ ⏭、音量滑桿、狀態五態指示(SPEC §6.4)
- [x] T1.18 新增/編輯電台 dialog(驗證:F13 格式與重複)
- [x] T1.19 分頁:全部 / 我的最愛 / 最近收聽(FR-08;最近收聽由 history 推導)
- [x] T1.20 視窗狀態持久化(大小/位置)、關閉行為(tray/quit 預設 tray,設定項先留;關閉即退出,tray 於 M2 接管)

### 4.2 出口條件(M1 驗收)
- 可手動新增 ≥ 2 個電台並流暢播放(MP3 + AAC);換台/暫停/ resume 正常
- 斷網→恢復,自動重連且 UI 不凍結
- 重啟 app:電台庫、音量、分頁、視窗狀態保留
- `cargo test` 全綠;三平台 CI build 通過
- SPEC FR-01/02/03/04/05/08/11/13 達成

---

## 5. M2 — 整合功能(3–5 天)

### 5.1 任務

**Radio Browser 搜尋**
- [x] T2.1 `search/` client:鏡像清單 + 容錯降級、User-Agent、搜尋/篩選(國家/語言/標籤/codec)、分頁
- [x] T2.2 clickcount 回報(播放入庫電台時,失敗僅 log 不阻斷)
- [x] T2.3 解析單元測試(mock 真實 JSON 樣本,含 2026-12-16 實測格式)
- [x] T2.4 搜尋面板 UI:debounce 300ms、結果列(favicon/tags/codec/bitrate/clickcount)、「入庫」按鈕、stationuuid 去重提示、HLS 電台標註「暫不支援」
- [x] T2.5 入庫後跳轉「全部」分頁並高亮

**中繼資料 UI**
- [x] T2.6 播放列整合 `Event::Metadata`:「Station — Track」顯示;過長 marquee 捲動
- [x] T2.7 無 metadata 降級顯示(電台名 + codec/bitrate)

**系統匣**
- [x] T2.8 `tray.rs`:圖示(三狀態)、選單(FR-09 完整項)、現在播放文字更新
- [x] T2.9 關閉行為接線(tray/quit 設定項生效)

**全域快捷鍵**
- [x] T2.10 `hotkeys.rs`:預設按鍵註冊(SPEC §6.6)、失敗僅提示不崩潰
- [x] T2.11 背景控制驗證:視窗隱藏時播放/暫停/換台/音量可用

### 5.2 出口條件(M2 驗收)
- 搜尋→入庫→播放全流程順暢;去重與 HLS 標註正確
- ICY 電台顯示曲目;marquee 正常
- 三平台 tray 與快捷鍵可用(至少 macOS 全驗)
- SPEC FR-06/07/09/10 達成

---

## 6. M3 — 打磨與發布(3–4 天)

### 6.1 任務

- [x] T3.1 設定頁(FR-12 P0 項):關閉行為、緩衝目標、關於(版本/授權)
- [x] T3.2 主題:跟隨系統深/淺切換正確、對比度檢查
- [x] T3.3 錯誤 UX 收尾:狀態列 + 重試按鈕;所有錯誤路徑手動走查
- [x] T3.4 圖示設計:app icon + tray icon(三尺寸);Windows .ico / macOS .icns / Linux png
- [x] T3.5 macOS 打包:`.dmg`;signing + notarization 腳本(notarytool);unassigned 路徑文件化
- [x] T3.6 Windows 打包:NSIS 安裝程式;Linux:AppImage + `.deb`
- [x] T3.7 GitHub Actions release workflow:tag 觸發三平台 build → artifacts → draft release
- [x] T3.8 README:截圖、安裝、 build from source、已知限制(HLS/Opus)
- [x] T3.9 1 小時連續播放 stability 測試(SPEC §9);記憶體/CPU 對照 NFR-01
- [x] T3.10 (選用)自動更新方案調研——Rust 無 Tauri updater,評估自簡陋方案或延期至 v0.2

### 6.2 出口條件(M3 驗收)
- SPEC §9 DoD 全部勾選
- 三平台安裝包可安裝、冒煙測試通過
- v0.1.0 tag + GitHub Release 發佈(或本機 artifacts)

---

## 7. v0.2 功能池(P1,順序待定)

| 功能 | 備註 |
|---|---|
| ffmpeg fallback(HLS/Opus/HE-AAC) | 若 M0 判定 AAC 有缺口則提前至 M1+ |
| 睡眠計時器 | 倒數結束淡出停止 |
| 錄音 | ffmpeg 寫檔 + 入庫回放;需要 storage 管理 UI |
| i18n 繁中/英文 | 字串抽離前置作業可提前在 M1 做(決定成本) |
| 清單匯入/匯出(JSON) | |
| 主題手動切換 / 開機啟動 / 快捷鍵自訂 | |
| 播放歷史視覺化 | |

---

## 8. 開發環境

### 8.1 工具鏈
- Rust stable(rustup);targets:`aarch64-apple-darwin`、`x86_64-pc-windows-msvc`、`x86_64-unknown-linux-gnu`
- macOS:Xcode Command Line Tools
- Windows:MSVC Build Tools
- Linux:ALSA/PipeWire 開發標頭檔(僅本機 dev;cross-compile 用 CI)

### 8.2 依賴清單(Cargo.toml 草稿;版本以 `cargo add` 實際最新為準)

```toml
[dependencies]
eframe = "…"            # egui/eframe
egui_extras = { version = "…", features = ["image"] }
symphonia = { version = "…", features = ["mp3", "aac", "isomp4", "flac", "vorbis", "ogg", "wav"] }
cpal = "…"
reqwest = { version = "…", default-features = false, features = ["rustls-tls"] }
tray-icon = "…"
global-hotkey = "…"
rusqlite = { version = "…", features = ["bundled"] }
serde = { version = "…", features = ["derive"] }
serde_json = "…"
dirs = "…"
tracing = "…"
tracing-subscriber = "…"
tracing-appender = "…"
crossbeam-channel = "…"   # 或 std::sync::mpsc
```

### 8.3 驗證用測試資源
- Radio Browser API(2026-12-16 實測可用):`https://de1.api.radio-browser.info/json/stations/search?...`
- M0 測試串流見 §3.1 T0.3(失效時用 API 重取:`hidebroken=true`、高 clickcount)

---

## 9. 風險登記簿(與 SPEC §8 同步)

| ID | 風險 | 機率 | 影響 | 緩解 | 狀態 |
|---|---|---|---|---|---|
| R1 | AAC-ADTS 與 symphonia 不相容 | 中 | 高 | M0 T0.4 立即驗證;ffmpeg fallback 備援(+2 天) | 待 M0 |
| R2 | HE-AAC 不支援比率高於預期 | 中 | 中 | M0 抽測商業電台;UI 標註 + v0.2 | 待 M0 |
| R3 | HLS 電台 MVP 不可播 | 高 | 中 | 產品決策已定:標註不支持;v0.2 ffmpeg | 已接受 |
| R4 | macOS 簽章/公證卡關 | 中 | 低 | 先 unassigned 個人使用;M3 補流程 | 待 M3 |
| R5 | egui/wgpu 效能或 Linux 問題 | 低 | 中 | M0 T0.7 量測;必要時切 glow 渲染後端 | 待 M0 |
| R6 | Radio Browser API 異動/限流 | 低 | 中 | 鏡像容錯;解析層隔離;mock 測試 | 緩解中 |
| R7 | 範圍蔓延 | 中 | 中 | 新需求一律進 v0.2 池;照本計畫執行 | 持續 |
| R8 | 單人開發工時估計失準 | 中 | 低 | 里程碑粒度小;每週覆盤更新預估 | 持續 |

---

## 10. 發布流程(v0.1.0 起)

1. 更新版本號(`Cargo.toml`)+ `CHANGELOG.md`
2. `git tag v0.1.0` → push
3. CI 三平台 build(test + bundle)→ 上傳 artifacts
4. macOS:codesign → `xcrun notarytool submit` → staple
5. GitHub Release(draft → 檢查 → publish)
6. 冒煙測試清單:安裝、播放 MP3/AAC 各一、tray、快捷鍵、重啟持久化

---

## 11. 進度追蹤約定

- 本文件為唯一進度來源:任務完成即勾 `[x]`,日期留於 commit message
- M0 結論寫入 `docs/M0-RESULTS.md`,並回填 `SPEC.md` §7 格式矩陣
- 每個里程碑結束做 15 分鐘覆盤:實際 vs 預估、風險狀態更新
- 工時偏差 > 150%:更新本文件並在對話中同步

---

## 12. v0.1.1 — 串流強固性(發布後修固,2026-12-17)

起因:v0.1.0 發布後使用者回報「透過搜尋加入的電台(如 ICRT)只播放一小段聲音」。
根因:Radio Browser 條目的伺服器只發 11.2 秒宣傳循環片段(HTTP/解碼/輸出全部正常)。

### 12.1 任務(FR-14)

- [x] T4.1 循環片段偵測器(`src/audio/loopcheck.rs`):編碼框 FNV-1a 雜湊重複率;≥1024 框且 ≥60% → 疑似循環;單元測試含 ICRT teaser 形狀迴歸
- [x] T4.2 解碼管線整合:每個 packet 餵入偵測器;`Ctrl::SuspectLoop` → `Event::StreamSuspectLoop`(非終止性,播放不中斷)
- [x] T4.3 UI 層自癒:RB 來源電台背景搜尋同名條目(排除自身 uuid/當前 URL/HLS)→ 自動切換 clickcount 最高者並寫回 DB;每電台每次執行上限一次;狀態列提示
- [x] T4.4 手動 DB 修正:使用者庫中 ICRT(id=3)URL 換為 live 條目(n27a-eu)
- [x] T4.5 端對端迴歸測試(ignored):真實 teaser URL 全鏈路(實測 14 秒偵測成功)
- [x] T4.6 文件:SPEC FR-14、CHANGELOG 0.1.1、版本號 0.1.1

### 12.2 出口條件

- [x] 正常電台零誤報(60 項單元測試 + 既有 52 項全過)
- [x] 真實失效條目自動偵測(端對端測試通過)
- [x] clippy 零警告

---

## 13. v0.2.0 — 電台資料庫本地化(2026-12-17)

起因:搜尋每次都連 Radio Browser 遠端 API(每鍵 300ms debounce 一請求),離線不可用、且受限於公共鏡像的速率。
方案:整個電台目錄(≈7 萬筆)批次同步到本地 SQLite 鏡像,搜尋/自愈改查本地;僅同步時連網。
決策(使用者確認):① 首啟動自動 + 每週自動同步(設定可關)+ 手動更新;② 本地庫未就緒時搜尋降級遠端;③ **移除 clickcount 回報**(除同步外不再連線 Radio Browser)。

### 13.1 資料來源調查(2026-12-17 實測)

| 來源 | 結果 |
|---|---|
| 官方每日 gz 備份(`backups.radio-browser.info`,6.5 MB) | ✗ 缺 codec/bitrate/hls/clickcount/url_resolved,無法支撐搜尋 UX |
| API 批次下載(`/json/stations?hidebroken=true`,limit=5000 分頁) | ✓ 欄位完整;一頁 ≈6 MB/4–8 s;全庫 ≈7 萬筆;完整同步 ≈105 s |

### 13.2 任務(FR-07 修訂)

- [x] T5.1 `search/localdb.rs`:鏡像庫 schema(`rb_stations`+`rb_meta`)、本地搜尋 SQL(對齊遠端語義:hidebroken、clickcount 遞減、穩定分頁、LIKE 跳脫)、`info`/`needs_sync`/日期格式化;單元測試 13 項
- [x] T5.2 `search/sync.rs`:分頁同步(staging 檔 → 單一次交易 → 原子 rename)、進度回報、失敗保留原庫並清暫存;單元測試 4 項 + 端對端(ignored:真實同步 105 s → 本地搜尋 jazz 成功)
- [x] T5.3 `search/client.rs`:抽出鏡像容錯 `get_json`(同步與降級共用);**移除 `report_clickcount`** 及其呼叫點
- [x] T5.4 `app.rs` 接線:搜尋本地優先(同步查詢,毫秒級)、未就緒降級遠端;自愈先查本地鏡像、無候選才降級遠端;啟動時依 `rb_auto_sync`/`rb_sync_days` 自動同步;同步完成時搜尋面板自動改用本地結果
- [x] T5.5 `config.rs` + 設定頁:`rb_auto_sync`(預設 true)、`rb_sync_days`(預設 7,clamp 1–90)、資料庫狀態列 + 「立即更新」
- [x] T5.6 搜尋面板狀態列:同步日期/筆數、同步進度、降級提示;說明選單與「關於」加 radio-browser.info 致謝
- [x] T5.7 文件:SPEC FR-07/§5.6/§5.7/FR-14 修訂、CHANGELOG 0.2.0、版本號 0.2.0、README
- [x] T5.8 **內建初始資料庫**:`examples/gen_rb_seed.rs` 產生 `assets/rb_seed.json`(clickcount 前 2 萬台、非 HLS、精簡欄位、≈6.5 MB);`search/seed.rs` 首啟動自動匯入(走同步的 staging+原子換檔程序,`synced_at`=快照日期 → 過期自動接續完整同步);`RbSyncStatus::Seeding` 狀態與 UI 文案;實測首啟動 67ms 完成匯入

### 13.3 出口條件

- [x] 搜尋/入庫/自愈全流程離線可用(本地庫已同步**或已匯入初始資料**時);82 項單元測試全過(+22 新)
- [x] 真實同步端對端通過(≈7 萬筆、105 s);同步失敗不影響現用資料庫
- [x] 首次啟動冒煙:無本地庫 → 自動匯入 2 萬筆(67 ms)→ 搜尋立即本地;快照過期時接續背景同步
- [x] clippy 零警告;除同步外無任何 Radio Browser 連線(程式碼路徑verified)
