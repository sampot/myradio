# MyRadio 規格書(Software Requirements Specification)

| 項目 | 內容 |
|---|---|
| 專案名稱 | MyRadio(暫定) |
| 文件版本 | v0.2 |
| 日期 | 2026-12-17 |
| 狀態 | M0 已驗證;格式矩陣已修訂(見 `docs/M0-RESULTS.md`);v0.2.0 電台資料庫本地化已實作(FR-07/FR-14/§5.5/§5.7) |
| 相關文件 | `PLAN.md`(開發計畫書) |

---

## 1. 專案概述

### 1.1 目標
開發一款輕量、跨平台的桌面網路電台播放器。**純 Rust 實作**,單一 codebase 支援 macOS / Windows / Linux,macOS 為第一優先發布平台。

### 1.2 產品定位
- 輕量:小體積、低記憶體、低 CPU
- 無帳號、無遙測、隱私優先
- 內建數萬個電台搜尋(Radio Browser 開放目錄);**v0.2.0 起目錄落地本地資料庫,裝好即可離線搜尋**
- 背景播放:系統匣 + 全域快捷鍵
- UI 採自繪設計語言(參考 Spotify / ncspot 風格),非 OS 原生控件

### 1.3 目標平台

| 平台 | 最低版本 | 優先級 | 音訊後端 |
|---|---|---|---|
| macOS | 11+(M0 確認 wgpu/egui 實際要求) | P0 | CoreAudio |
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
| HE-AAC / AAC+ | AAC+ High Efficiency,含 SBR/PS 延伸的 AAC .profile |

---

## 2. 範圍

### 2.1 MVP(P0)功能範圍
1. 電台庫管理(手動新增/編輯/刪除、我的最愛、排序)
2. 播放核心(播放/暫停/停止、音量、緩衝、斷線自動重連)
3. Radio Browser API 電台搜尋與一鍵入庫
4. ICY 中繼資料顯示(現在播放曲目)
5. 系統匣(圖示、選單、關閉最小化)
6. 全域快捷鍵
7. 資料持久化(SQLite + JSON 設定)
8. 三平台打包(macOS 優先)

### 2.2 本期明確排除
Podcast、錄音、time-shift 暫停(回拖)、AirPlay/DLNA 投放、等化器、自動更新(列為 P1/P2,見 2.3)。

### 2.3 版本規劃

| 版本 | 範圍 |
|---|---|
| **P0 — MVP v0.1.0(已發布)** | 2.1 全部 |
| **v0.1.1(已 commit,未發布)** | 串流強固性:循環片段偵測與來源自癒(FR-14) |
| **v0.2.0(已 commit,未發布)** | 電台資料庫本地化:本地鏡像 + 批次同步 + 內建初始資料庫(FR-07);移除 clickcount 回報 |
| **P1 — v0.2 池** | 睡眠計時器、ffmpeg fallback(HLS/Opus/HE-AAC)、錄音、繁中/英文 i18n、清單匯入匯出、主題手動切換、開機啟動、快捷鍵自訂、播放歷史視覺化 |
| **P2 — Backlog** | Time-shift 暫停(滾動緩衝)、Podcast 模組、等化器、投放到其他裝置、自動更新 |

---

## 3. 功能需求(FR)

> 優先級:P0 = MVP 必做;P1 = v0.2;P2 = backlog。

### FR-01 電台庫管理(P0)
- 欄位:名稱(必填)、串流 URL(必填)、首頁、Logo URL、標籤、國家、語言、codec、bitrate。
- 手動新增、從搜尋結果入庫(FR-07)、右鍵選單編輯/刪除/複製 URL。
- URL 重複偵測(資料庫 UNIQUE 約束;新增時提示)。
- 拖曳排序(`sort_order`);我的最愛分頁內同樣可排序。
- **驗收**:完整 CRUD;重複 URL 被擋;重啟 앱 後資料保留。

### FR-02 播放控制(P0)
- 播放/暫停/停止單一電台;上一台/下一台(依目前清單順序)。
- **暫停語義(MVP)**:中斷串流連線並丟棄緩衝;繼續 = 重新連線接回最新直播位置。無 time-shift。
- 收聽時自動記錄播放歷史(起訖時間)。
- **驗收**:切換電台無殘留聲音;暫停後 resume 接到live 音訊;歷史正確入庫。

### FR-03 音量控制(P0)
- 0–100% 滑桿 + 靜音切換;音量以增益套用於解碼後 PCM(f32)。
- 最後音量與靜音狀態持久化。
- **驗收**:調整即時生效;重啟後保留。

### FR-04 串流重連(P0)
- 連線中斷/串流結束時,以指數退避重試:1s → 2s → 4s → 8s → 16s → 30s(上限),持續重試。
- 狀態列顯示「重連中(第 n 次)」。
- 使用者任何操作(換台/停止)即取消重連。
- **驗收**:拔除網路再恢復,播放自動繼續;重連期間 UI 不凍結。

### FR-05 緩衝與狀態顯示(P0)
- 目標緩衝 5–10 秒音訊(可設定);緩衝未滿時先不發聲。
- 狀態五態:`停止 / 緩衝中 / 播放中 / 重連中 / 錯誤`,圖示 + 文字 + 顏色 triple 編碼(不-only-靠顏色)。
- **驗收**:啟動播放 1–3 秒內發聲;各狀態正確顯示。

### FR-06 ICY 中繼資料(P0)
- 播放時請求串流帶 `Icy-MetaData: 1` 標頭;若回應含 `ICY-Meta-Interval`,解析交錯注入的 metadata 區塊,取出 `StreamTitle`。
- 顯示格式:有曲目時「Station name — Track title」;無曲目時顯示電台名(+codec/bitrate,若已知)。
- 過長文字以 marquee 捲動顯示。
- 無 ICY metadata 的電台:正常播放,僅顯示電台名(不報錯)。
- **驗收**:在支援 ICY 的電台可看到曲目名稱;不支援的電台不受影響。

### FR-07 電台搜尋 — Radio Browser(P0)
- 搜尋面板:關鍵字 + 篩選器(國家、語言、標籤、codec)。
- 結果欄位:名稱、favicon、標籤(截斷顯示)、codec、bitrate、clickcount。
- 一鍵入庫;以 `stationuuid` 去重(已入庫則提示)。
- **本地資料庫鏡像(v0.2.0)**:整個電台目錄同步到本地 SQLite(見 5.7),搜尋直接查本地、不連網;僅同步時連線。本地庫未就緒(首次下載中/損毀)時降級走遠端搜尋。
- **內建初始資料庫(v0.2.0)**:clickcount 前 2 萬台(非 HLS)快照編譯進程式(`assets/rb_seed.json`),首次啟動自動匯入本地 — 離線也能立即搜尋,免等下載;快照超過 `rb_sync_days` 天時由背景同步換成完整資料庫。
- 同步時機:首次啟動自動、此後超過 `rb_sync_days` 天自動(設定可關)、搜尋面板/設定頁手動「立即更新」;同步採原子換檔,失敗不影響現用資料庫。
- 搜尋 debounce 300ms;單頁 50 筆;分頁載入更多。
- API 細節見 5.7。
- **驗收**:可搜到並播放至少 3 個不同國家/類型的電台;中斷網路後搜尋仍可用(本地庫已同步或已匯入初始資料時)。

### FR-08 我的最愛與最近收聽(P0)
-  starred 切換;分頁:`全部 / 我的最愛 / 最近收聽`。
- 最近收聽自動記錄(前 20 筆,去重、最新在前)。
- **驗收**:分頁過濾正確;最近收聽隨播放更新。

### FR-09 系統匣(P0)
- 圖示依狀態切換(播放中/暫停/停止)。
- 選單:
  - 現在播放:`<station> — <track>`(disabled 項目)
  - ▶ 播放 / ⏸ 暫停(toggle)
  - ⏮ 上一台 / ⏭ 下一台
  - ───
  - 顯示/隱藏視窗
  - 結束
- 關閉視窗 = 最小化到系統匣(可在設定改為直接結束)。
- **驗收**:三平台 tray 圖示與選單正常;最小化後播放不中斷。

### FR-10 全域快捷鍵(P0)
- 預設按鍵(見 6.6;P1 提供自訂 UI):播放/暫停、音量+、音量-、下一台、上一台。
- 視窗隱藏時快捷鍵仍有效(背景控制)。
- 快捷鍵與 OS/其他 apps 衝突時:登記失敗僅 log + 狀態列提示,不崩潰。
- **驗收**:其他 app 在前景時快捷鍵仍可控制播放。

### FR-11 資料持久化(P0)
- SQLite(schema 見 5.5):stations、play_history。
- **電台目錄鏡像庫(v0.2.0)**:獨立的 `radio-browser.db`(schema 見 5.5/5.7),由內建初始資料或批次同步填充;與電台庫互不影響,損壞時各自重建。
- JSON 設定檔(見 5.6):音量、靜音、主題、語言、視窗大小/位置、關閉行為、最後播放電台、資料庫自動同步。
- **驗收**:重啟後所有狀態還原;資料庫損壞時重建並提示(不崩潰)。

### FR-12 設定頁(P0 基本 / P1 完整)
- P0:一般(關閉行為)、播放(緩衝目標秒數)、**電台資料庫(v0.2.0:自動同步開關、上次同步日期/筆數、手動「立即更新」)**、關於(版本、授權、radio-browser.info 致謝)。
- P1:快捷鍵自訂、語言、主題手動切換、開機啟動。
- **驗收**:設定立即生效並持久化;開啟自動同步且資料庫已過期時立即觸發同步。

### FR-13 錯誤處理(P0)
- 錯誤分類:DNS 失敗、連線被拒、逾時、SSL 錯誤、不支援的格式、HTTP 非 200。
- 處理:狀態列顯示人類可讀錯誤 + 日誌記錄(含 URL 與原因);提供「重試」動作。
- 不支援格式:明確提示「此電台格式暫不支援(見文件)」,不無限重試。
- **驗收**:每類錯誤都有對應提示且 app 不崩潰。

### FR-14 串流強固性:循環片段偵測與自癒(v0.1.1,P0)
- 背景:上游來源可能失效而 HTTP 層完全正常 — Radio Browser 條目實測會對 ICRT 提供 11.2 秒的宣傳循環片段(teaser loop),播放端看似一切正常。
- 偵測:解碼路徑統計編碼框雜湊(FNV-1a)重複率;≥1024 框且重複率 ≥60% → 疑似循環片段。每 session 回報一次(`Event::StreamSuspectLoop`),非終止性、不中斷播放。
- 自癒:具 Radio Browser uuid 的電台 → 背景搜尋同名條目(v0.2.0:先查本地鏡像資料庫,離線可用;本地無候選才降級遠端;排除自身 uuid、當前播放 URL、HLS、無 resolved URL),自動切換至 clickcount 最高者並寫回資料庫;每電台每次執行上限一次自動切換(防「全部來源都壞」時抖動)。
- 提示:狀態列顯示結果(已切換至替代來源/找不到替代來源/非 Radio Browser 來源無法自動處理)。
- **驗收**:真實失效條目能於播放約 1 分鐘內偵測並自動切換至正常來源;正常直播電台永不誤報。

---

## 4. 非功能需求(NFR)

### NFR-01 效能
| 指標 | 目標 |
|---|---|
| 冷啟動 | < 2 秒(至視窗可操作);初始資料庫匯入於背景執行緒,不阻塞啟動(實測 2 萬筆 ≈ 67ms) |
| 搜尋回應(本地庫) | < 100ms(≈7 萬筆 LIKE 掃描;實測毫秒級) |
| 記憶體(idle) | < 200 MB |
| CPU(播放中、無操作) | < 5%(單核) |
| UI 更新 | 流暢(egui 立即模式,目標 60fps) |
| 播放起始延遲 | < 3 秒(自按下播放至發聲,緩衝目標內) |

### NFR-02 可靠性
- 連續播放 24 小時無崩潰、無記憶體洩漏(音訊執行緒與緩衝區有明確生命週期)。
- 音訊執行緒與 UI 執行緒完全隔離:串流卡死/當機不影響 UI  responsiveness。
- 所有網路操作有逾時(連線 10s、讀取 30s 無資料視為斷線)。

### NFR-03 平台與格式相容性
- 必支援:MP3(MPEG-1/2 Layer III)、AAC-LC(ADTS 與 MP4 容器)。
- 附加支援:FLAC、WAV、Vorbis(非廣播主流,有則支援)。
- 完整矩陣見第 7 節(M0 實測後修訂)。

### NFR-04 打包與發布
| 平台 | 格式 | 備註 |
|---|---|---|
| macOS | `.dmg` | 公證(notarization)需 Apple Developer 帳號;個人 unasigned build 可先執行但需手動放行 |
| Windows | NSIS `.exe` 安裝程式 | 程式碼簽章可選 |
| Linux | AppImage + `.deb` | |

### NFR-05 可維護性
- 模組化:ui / audio / library / search / 系統整合 分層(見 5.3)。
- 結構化日誌:`tracing`,輸出至終端機 + 滾動日誌檔(設於使用者資料目錄)。
- 單元測試涵蓋:library CRUD、Radio Browser 解析、ICY metadata 解析、重連退避狀態機。

### NFR-06 隱私
- 無遙測、無當機回報(除非使用者主動)。
- 網路請求僅限:(1) 使用者選擇的電台串流;(2) Radio Browser **目錄同步**(使用者觸發或自動週期,一次性批量;v0.2.0 起播放不再回報 clickcount,搜尋不連網);(3) favicon/Logo 圖片下載(可離線快取)。
- Radio Browser 請求帶識別 User-Agent(如 `MyRadio/<version> (pure-rust desktop radio player)`)。

---

## 5. 技術架構

### 5.1 技術棧

| 層 | 選型 | 備註 |
|---|---|---|
| UI 框架 | **egui / eframe** | 立即模式;wgpu 渲染 |
| UI 擴充 | egui_extras | 圖片載入(favicon/Logo) |
| 音訊解碼 | **symphonia** | features: `mp3` `aac` `isomp4` `flac` `vorbis` `ogg` `wav` |
| 音訊輸出 | **cpal** | 跨平台 PCM 輸出 |
| HTTP | **reqwest**(rustls-tls) | 串流下載;避免 OpenSSL system 依賴 |
| 系統匣 | **tray-icon** | 三平台 |
| 全域快捷鍵 | **global-hotkey** | 三平台 |
| 資料庫 | **rusqlite**(bundled) | SQLite 靜態編入 |
| 序列化 | serde / serde_json | 設定檔、API 解析 |
| 路徑 | dirs | 設定檔/日誌位置 |
| 日誌 | tracing + tracing-subscriber + tracing-appender | 滾動檔案 |
| 併發 | std/crossbeam channels + 執行緒 | 不引入 tokio |

> 版本以實作時 `cargo add` 最新版為準。

### 5.2 架構圖

```
┌──────────────────────── UI execution緒(eframe)────────────────────────┐
│  app.rs 狀態機                                                          │
│  ├─ ui/station_list   ui/player_bar   ui/search   ui/settings          │
│  └─ 接收 Event(狀態/中繼資料/錯誤)→ 重新繪製                          │
└───────┬──────────────────────────────────────────▲──────────────────────┘
        │ Command(play/pause/volume/switch...)     │ Event::State/Metadata/Error
        ▼                                          │
┌──────────────────── 音訊執行緒(單一)─────────────┴──────────────────────┐
│  stream.rs   reqwest 連線 → 讀 Icy-Meta-Interval → 剝離 metadata 區塊   │
│  decode.rs   symphonia 解碼 → f32 PCM(套用音量增益)                    │
│  buffer.rs   有界 ring buffer(上限 ~30s;高水位丟棄舊資料)             │
│  output.rs   cpal OutputStream 拉取播放;背壓處理                        │
│  reconnect   指數退避狀態機                                              │
└──────────────────────────────────────────────────────────────────────────┘
┌──────────────────────── 輔助模組(各自執行緒或同步呼叫)─────────────────┐
│  library/(rusqlite:stations, history)  search/(localdb+sync+seed+client)│
│  config.rs(JSON)   tray.rs(tray-icon)   hotkeys.rs(global-hotkey)      │
└──────────────────────────────────────────────────────────────────────────┘
```

### 5.3 模組職責

| 模組 | 職責 | 測試 |
|---|---|---|
| `app.rs` | UI 狀態機:持有 app 狀態、處理事件、分發指令 | — |
| `ui/` | 純視圖:依狀態繪製、產生 Command | snapshot(選配) |
| `audio/stream.rs` | HTTP 串流、ICY 剝離與解析、重連 | ICY 解析單元測試 |
| `audio/decode.rs` | symphonia wrapper、格式探測 | 格式偵測測試 |
| `audio/buffer.rs` + `output.rs` | 緩衝、cpal 輸出、音量 | — |
| `library/` | StationRepo:CRUD、最愛、排序、歷史 | CRUD 單元測試 |
| `search/` | 電台目錄:本地鏡像庫(localdb)+ 批量同步(sync)+ 內建初始資料(seed)+ Radio Browser client(降級/容錯) | 解析測試(mock JSON)、本地搜尋/同步/seed 匯入測試 |
| `config.rs` | 設定讀寫、預設值 | — |
| `tray.rs` / `hotkeys.rs` | 系統整合,轉發為 Command/Event | 手動 |

### 5.4 併發模型
- **UI 執行緒**:eframe 主迴圈;非阻塞接收 `Event`。
- **音訊執行緒**:單一執行緒擁有串流/解碼/輸出全生命週期;停止、換台、重連皆由 Command 驅動。
- **資料庫同步/匯入 worker(v0.2.0)**:各自獨立執行緒;進度經 channel 回 UI 執行緒輪詢(每幀 `try_recv`)。同步與初始匯入**不可並行**(共用同一 staging 檔),以 `is_busy()` 狀態守衛。
- **tray / hotkey 回呼**:跨執行緒僅 sending Command(_channel  handles 為 Send_)。
- **共用狀態**:僅「現在播放資訊、音量、狀態」以 `Arc<Mutex<..>>` 或事件推送;原則為訊息傳遞,最小化鎖。鏡像庫讀取採**每查詢開啟**(無長連線),避開 Windows rename 鎖檔問題。

### 5.5 資料庫 Schema(SQLite)

```sql
CREATE TABLE stations (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    rb_uuid       TEXT UNIQUE,              -- Radio Browser stationuuid(手動新增為 NULL)
    name          TEXT NOT NULL,
    url           TEXT NOT NULL,
    url_resolved  TEXT,                     -- RB 提供之解析後 URL
    homepage      TEXT,
    favicon       TEXT,
    tags          TEXT,                     -- 逗號分隔原始字串
    country       TEXT,
    countrycode   TEXT,
    language      TEXT,
    codec         TEXT,                     -- MP3 / AAC / ...
    bitrate       INTEGER,
    is_hls        INTEGER NOT NULL DEFAULT 0,
    is_favorite   INTEGER NOT NULL DEFAULT 0,
    sort_order    INTEGER NOT NULL DEFAULT 0,
    play_count    INTEGER NOT NULL DEFAULT 0,
    last_played_at TEXT,
    created_at    TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at    TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE UNIQUE INDEX idx_stations_url ON stations(url);

CREATE TABLE play_history (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    station_id   INTEGER REFERENCES stations(id) ON DELETE SET NULL,
    station_name TEXT NOT NULL,             -- 冗餘保存,電台刪除後仍可顯示
    started_at   TEXT NOT NULL,
    ended_at     TEXT
);
CREATE INDEX idx_history_started ON play_history(started_at);
```

**電台目錄鏡像庫 `radio-browser.db`(v0.2.0,source of truth:`src/search/localdb.rs`)**

置於 `<app_dir>`(與電台庫 `myradio.db` 同目錄、獨立檔案);每次同步整檔重建(staging → 原子換檔),故無 `user_version` 機制。`rb_meta` 為 key-value 表,存 `synced_at`(unix 秒)、`row_count`。

```sql
CREATE TABLE rb_stations (
    stationuuid  TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    url          TEXT,
    url_resolved TEXT,
    homepage     TEXT,
    favicon      TEXT,
    tags         TEXT,
    country      TEXT,
    countrycode  TEXT,
    language     TEXT,
    codec        TEXT,
    bitrate      INTEGER,
    hls          INTEGER NOT NULL DEFAULT 0,
    lastcheckok  INTEGER,
    clickcount   INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX idx_rb_clickcount ON rb_stations(clickcount DESC);
CREATE INDEX idx_rb_countrycode ON rb_stations(countrycode);

CREATE TABLE rb_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
```

### 5.6 設定檔(JSON,`dirs::config_dir()/myradio/config.json`)

```jsonc
{
  "volume": 80,
  "muted": false,
  "theme": "system",            // system | dark | light(P1)
  "language": "zh-Hant",        // P1
  "close_behavior": "tray",     // tray | quit
  "buffer_target_secs": 8,
  "last_station_id": 12,
  "rb_auto_sync": true,         // 電台資料庫自動同步(v0.2.0)
  "rb_sync_days": 7,            // 自動同步間隔(天,1–90)
  "window": { "width": 900, "height": 600, "maximized": false }
}
```

### 5.7 Radio Browser API 整合

- **Base URL(鏡像)**:`de1.api.radio-browser.info`(主),備援 `at1` / `nl1` / `ch1` 等;可經 `GET /json/servers` 取得清單。失敗時自動降級下一鏡像。

- **本地資料庫鏡像(v0.2.0)**:整個目錄同步到 `<app_dir>/radio-browser.db`(獨立於電台庫 `myradio.db`),搜尋/自愈直接查本地 SQL,不因搜尋連網。
  - **內建初始資料庫**:首次啟動且本地庫不存在時,自動匯入編譯進程式的快照 `assets/rb_seed.json`(產生:`cargo run --example gen_rb_seed [count]`;clickcount 前 2 萬台、非 HLS、有 resolved URL、精簡欄位)。匯入走與網路同步相同的 staging + 原子換檔程序,`synced_at` = 快照產生時間 → 過期即自動接續完整同步。快照隨版本提交(≈6.5 MB,二進制 +6.5 MB),每次發布前重新產生。
  - **同步來源**:`GET /json/stations?hidebroken=true&order=clickcount&reverse=true&limit=5000&offset=N` 分頁(實測 2026-12:一頁 ≈ 6 MB / 4–8 秒;全庫 ≈ 7 萬筆,完整同步 1–2 分鐘)。
  - **寫入程序**:分頁寫入 staging 檔(`radio-browser.db.sync-tmp`)→ 單一次交易 + 索引 → 記錄 `rb_meta(synced_at, row_count)` → **原子 rename 換檔**。任何階段失敗都保留原資料庫可繼續使用,暫存檔清除。
  - **本地 schema**:`rb_stations`(stationuuid PK、name、url、url_resolved、homepage、favicon、tags、country、countrycode、language、codec、bitrate、hls、lastcheckok、clickcount)+ `rb_meta`;每次同步整檔重建,無需 migration。
  - **本地搜尋語義**(對齊遠端):name 子字串(ASCII 不區分大小寫、 LIKE 萬用字元跳脫)、國家比對名稱或 ISO 代碼、語言子字串、標籤整段精確比對、codec 不區分大小寫精確比對;隱藏 `lastcheckok=0`;`clickcount` 遞減 + 名稱/uuid 定序(分頁穩定)。
  - **觸發**:首啟動自動、超過 `rb_sync_days` 天自動(可關)、手動「立即更新」。同步期間搜尋降級遠端;完成後搜尋面板自動改用本地結果。
  - **官方每日 gz 備份不採用**(`backups.radio-browser.info`):缺 codec/bitrate/hls/clickcount/url_resolved 欄位,無法支撐搜尋 UX。

- **端點**:

| 用途 | 端點 |
|---|---|
| 批量同步(建本地鏡像) | `GET /json/stations?hidebroken=true&order=clickcount&reverse=true&limit=5000&offset=` |
| 遠端搜尋(僅本地庫未就緒時降級) | `GET /json/stations/search?name=&country=&language=&tag=&codec=&limit=50&offset=&hidebroken=true&order=clickcount&reverse=true` |
| 篩選選項(國家/語言清單) | `GET /json/stations/countries`、`/json/stations/languages`(實作時確認路徑) |

- **回應欄位映射**(實測樣本已確認):

| API 欄位 | 本地鏡像欄位 | 入庫欄位 |
|---|---|---|
| `stationuuid` | `stationuuid`(PK) | `rb_uuid` |
| `name` / `url` / `url_resolved` / `homepage` / `favicon` | 同名字段 | 同名字段 |
| `tags`(逗號字串) | `tags` | `tags` |
| `country` / `countrycode` / `language` | 同名字段 | 同名字段 |
| `codec` / `bitrate` | `codec` / `bitrate` | `codec` / `bitrate` |
| `hls`(0/1) | `hls` | `is_hls` |
| `lastcheckok`、`clickcount` | 同名字段 | 僅供搜尋排序/顯示,不入庫 |

- **使用紀律**:要求帶 User-Agent;搜尋 debounce;不輪詢(同步為一次性批量,非輪詢);單次請求失敗重試 1 次後換鏡像。v0.2.0 起播放時不再回報 clickcount(已移除)。

### 5.8 音訊管線細節(ICY 流程)

1. `GET <stream url>`,請求標頭含 `Icy-MetaData: 1` 與識別 User-Agent。
2. 讀回應標頭:`ICY-Meta-Interval: N`(有則代表每 N  bytes 音訊後交錯一段 metadata)。
3. 剝離器(spliter):
   - 累計 N bytes 音訊 → 讀 1 byte 長度前綴 L → 讀 L bytes metadata 文字(`'StreamTitle=...;')→ 解析 `StreamTitle` → 發 `Event::Metadata`。
   - 音訊 bytes → 解碼器。
4. 無 `ICY-Meta-Interval`:跳過剝離,直接解碼(FR-06 降級行為)。
5. 解碼:symphonia 由 bytes 流建立 demuxer/decoder(non-seekable;MP3 與 AAC-ADTS 皆為 frame-based,可行);輸出 f32 PCM → 套用增益 → 寫入有界 buffer。
6. 輸出:cpal `OutputStream` 自 buffer 拉取;buffer 高水位(> 30s)丟棄最舊資料(live radio 可容忍);低水位(< 2s)進入「緩衝中」狀態。
7. 錯誤/串流終了 → 重連狀態機(FR-04);重連成功後清空 buffer 重新緩衝。

---

## 6. UI 規格

### 6.1 主視窗
- 預設 900×600,可縮放,最小 720×480;大小/位置持久化。

```
┌───────────────────────────────────────────────────────────────┐
│ 選單列:File(新增電台…/結束)  View(主題)  Help(關於)        │
├──────────────┬────────────────────────────────────────────────┤
│ [搜尋電台...]│  分頁:全部 | 我的最愛 | 最近收聽 | 搜尋結果    │
│              │  ┌──────────────────────────────────────────┐  │
│  (篩選器)    │  │ ♪ 電台名稱            [MP3·128]  ★      │  │
│  國家/語言/  │  │ ▶ 正在播的電台(高亮)     [AAC·128]  ★  │  │
│  標籤/codec  │  │ ♪ 其他電台...                        ★  │  │
│              │  └──────────────────────────────────────────┘  │
├──────────────┴────────────────────────────────────────────────┤
│ [Logo] 電台名稱              ⏮  ⏯/⏸  ⏭    🔊 ──●──  ●播放中  │
│        ♫ 現在播放:Artist - Track Title(marquee 捲動)        │
└───────────────────────────────────────────────────────────────┘
```

### 6.2 互動
- 清單:單擊選取、雙擊播放;右鍵選單(播放/我的最愛/編輯/複製 URL/刪除)。
- 搜尋:輸入框 debounce 300ms;結果列帶「RB」來源badge;入庫後自動切回「全部」並高亮新項目。
- 搜尋面板底部資料庫狀態列(v0.2.0):同步日期/筆數、同步/匯入進度(已下載/已匯入 N 筆)、「立即下載/更新」按鈕;本地庫未就緒時標示「搜尋暫用遠端」。
- 播放列:圖示按鈕(大點擊區域)、音量滑桿、狀態指示。

### 6.3 電台編輯器(dialog)
- 欄位:名稱*、URL*、首頁、Logo URL、標籤、國家、語言(自動從 RB 帶入者可唯讀顯示)。
- 驗證:名稱與 URL 必填;URL 格式檢查;重複提示。

### 6.4 狀態指示(五態)

| 狀態 | 圖示 | 文字 | 顏色語意 |
|---|---|---|---|
| 停止 | ⏹ | 停止 | 灰 |
| 緩衝中 | ◌(旋轉) | 緩衝中… | 藍 |
| 播放中 | ▶ | 播放中 | 綠 |
| 重連中 | ↻ | 重連中(第 n 次) | 橘 |
| 錯誤 | ⚠ | <錯誤摘要> + [重試] | 紅 |

### 6.5 系統匣選單
見 FR-09。

### 6.6 全域快捷鍵(預設,P1 可自訂)

| 動作 | macOS | Windows / Linux |
|---|---|---|
| 播放/暫停 | `Cmd+Alt+P` | `Ctrl+Alt+P` |
| 音量+ | `Cmd+Alt+↑` | `Ctrl+Alt+↑` |
| 音量- | `Cmd+Alt+↓` | `Ctrl+Alt+↓` |
| 下一台 | `Cmd+Alt+→` | `Ctrl+Alt+→` |
| 上一台 | `Cmd+Alt+←` | `Ctrl+Alt+←` |

> 註:播放/暫停原為 `Cmd+Alt+Space`,與 macOS 系統/常用程式
> (輸入法、Spotlight 系列)衝突機率高,2026-12 改為 `P`。

### 6.7 主題
- P0:跟隨系統深/淺(egui `Visuals::dark()` / `light()`)。
- P1:手動切換、自訂強調色。

---

## 7. 串流格式支援矩陣

> 已於 M0 spike 實測回填(2026-12-16,詳見 `docs/M0-RESULTS.md`);不支援者於 v0.2 以 ffmpeg fallback 處理。

| 格式 | 典型場景 | MVP 支援 | 途徑/備註 |
|---|---|---|---|
| MP3(MPEG-1/2 Layer III) | Icecast/Shoutcast 主流 | ✅ **M0 實測通過** | symphonia `mp3`(walmradio 320k/48kHz、KEXP 128k/44.1kHz) |
| AAC-LC(ADTS 封框) | Icecast AAC 串流 | ✅ **M0 實測通過** | symphonia `aac`(Christmas FM 128k/44.1kHz,AdtsReader) |
| AAC(MP4/fMP4 容器) | 部分串流/分段 | ✅(未遇實際電台,依賴完備) | symphonia `isomp4` |
| HE-AAC / AAC+(SBR) | 商業電台高比率 | ⚠️ 待 M1 遇台實測 | 不支援則提示;v0.2 ffmpeg |
| Opus(Ogg) | 較新電台 | ❌ MVP | symphonia 無 Opus;v0.2 ffmpeg |
| FLAC / WAV / Vorbis | 罕見 | ✅ | 附加支援 |
| HLS(m3u8 + TS/fMP4) | 大型 broadcaster | ❌ MVP | UI 標註「暫不支援」;v0.2 ffmpeg |
| AC-3 等其他 | 極罕見 | ❌ | v0.2 ffmpeg |

### 7.1 M0 實測要點(M1 必須吸收)

1. **ICY metadata 長度位元組以 16-byte 為單位**(非 bytes):length byte `L` 後面是 `L×16` bytes 的 metadata 區塊(通常 null padding 補齊)。兩個主流 server(Icecast/nginx、Shoutcast)皆實測確認。剝離器已實作並含單元測試。
2. **部分伺服器 HTTP/2 下回應空白**(walmradio:curl/reqwest 預設 h2 → empty reply):M1 需要 h2 失敗自動降級 HTTP/1.1 重試(spike 以 `--http1-only` 手動通過)。
3. **metadata 標題可能含未跳脫的單引號**(如 `The Day Isn't Long Enough`):解析器以「引號後緊隨 `;` 或結尾」為閉合條件,不可天真掃描。
4. **非 seekable 串流可行**:symphonia `ReadOnlySource` + `MediaSourceStream`(64KB ring buffer)對 MP3 與 ADTS 均正常 probe/解碼。
5. **TLS**:rustls 對測試電台(含自簽憑證鏈之外之主流憑證)通過;遇到憑證無效電台的降級行為留待 M1 決定(預設拒絕、UI 提示)。

---

## 8. 風險與假設

| ID | 風險/假設 | 影響 | 緩解 |
|---|---|---|---|
| R1 | AAC-ADTS 與 symphonia 實際相容性未驗證 | 高 | M0 第一優先實測;失敗→ffmpeg fallback 提前 |
| R2 | HE-AAC(SBR)不支援比率高 | 中 | M0 統計;v0.2 ffmpeg |
| R3 | HLS 電台在 MVP 無法播放 | 中 | 搜尋結果與手動新增時標註;v0.2 補 |
| R4 | macOS 簽章/公證流程成本 | 低 | 個人使用先 unassigned;M3 補流程 |
| R5 | egui/wgpu 記憶體或 Linux 相容性 | 低 | M0 實測;必要時降 egui 預設 glow 渲染 |
| R6 | Radio Browser API 異動/限流 | 低 | 鏡像容錯 + 解析層隔離;v0.2.0 起搜尋走本地庫,API 異動僅影響同步與降級路徑 |
| R7 | 範圍蔓延(podcast/錄音誘惑) | 中 | 嚴格照本規格;新需求進 v0.2 池 |
| R8 | 內建初始資料庫快照過期/膨脹 | 低 | 快照含 `generated_at`,過期自動被完整同步取代;每次發布前重跑 `cargo run --example gen_rb_seed` |
| R9 | 鏡像庫損毀(電源/磁碟異常) | 低 | 原子換檔使損壞視窗極小;開啟失敗即降級遠端搜尋 + 提示重新同步 |
| A1 | 假設:單人開發、本機已有 Rust toolchain | — | 環境需求見 PLAN.md §8 |

---

## 9. MVP 驗收總則(Definition of Done)

- [ ] 可新增/搜尋/ my favorite/播放至少 3 個真實電台(含 MP3 與 AAC 各一)
- [ ] 中斷網路後搜尋仍可用(本地庫已同步或已匯入初始資料);還原網路後同步自動接續
- [ ] 斷線自動重連並恢復播放
- [ ] ICY 電台顯示曲目名稱;非 ICY 電台正常降級
- [ ] 系統匣與全域快捷鍵三平台可用(macOS 必驗;Win/Linux build 通過 + 手動抽驗)
- [ ] 重啟後電台庫/音量/視窗狀態保留
- [ ] 連續播放 1 小時無崩潰、無音訊中斷(非網路因素)
- [ ] 三平台均可 build 出可執行檔(macOS .dmg / Windows 安裝程式 / Linux AppImage)
- [ ] `cargo test` 全綠;日誌檔正常滾動
