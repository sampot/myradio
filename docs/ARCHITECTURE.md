# MyRadio 技術架構(Architecture)

> 自 `SPEC.md` v0.2 §5 遷移(ADR-001);需求見 `specs/`。

## 5.1 技術棧

| 層 | 選型 | 備註 |
|---|---|---|
| UI 框架 | **egui / eframe** | 立即模式;wgpu 渲染 |
| UI 擴充 | egui_extras | 圖片載入(favicon/Logo) |
| 音訊解碼 | **symphonia** | features: `mp3` `aac` `isomp4` `flac` `vorbis` `ogg` `wav` |
| 解碼擴充(v0.3.0) | symphonia-adapter-fdk-aac / -libopus | HE-AAC 與 Opus(ADR-002;自建 registry,皆非 GPL) |
| 檔案對話框 | rfd | 匯出/匯入(LI-003) |
| 開機啟動 | auto-launch | SMAppService / HKCU Run / XDG(SY-011) |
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

## 5.2 架構圖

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
│  hls/        m3u8 解析 + 區段來源 + TS 解多工 → ES(v0.3.0,AU-008)     │
│  decode.rs   自建 registry(FDK/Opus)解碼 → f32 PCM(原始取樣)       │
│  buffer.rs   有界 ring buffer(上限 ~30s;高水位丟棄舊資料)             │
│  output.rs   cpal OutputStream 拉取播放;背壓處理                        │
│  reconnect   指數退避狀態機                                              │
└──────────────────────────────────────────────────────────────────────────┘
┌──────────────────────── 輔助模組(各自執行緒或同步呼叫)─────────────────┐
│  library/(rusqlite:stations, history)  search/(localdb+sync+seed+client)│
│  config.rs(JSON)   tray.rs(tray-icon)   hotkeys.rs(global-hotkey)      │
└──────────────────────────────────────────────────────────────────────────┘
```

## 5.3 模組職責

| 模組 | 職責 | 測試 |
|---|---|---|
| `app.rs` | UI 狀態機:持有 app 狀態、處理事件、分發指令 | — |
| `ui/` | 純視圖:依狀態繪製、產生 Command | snapshot(選配) |
| `audio/stream.rs` | HTTP 串流、ICY 剝離與解析、重連;Content-Type m3u8 → HLS 分流 | ICY 解析單元測試 |
| `audio/decode.rs` | 探測 + 解碼(自建 registry)、SBR 輸出率修正、Ready 延遲首包 | fixture e2e(經 run()) |
| `audio/codec_registry.rs` | FDK AAC(Preferred)+ Opus adapter 註冊表 | 路由單測 |
| `audio/hls/` | playlist 解析、區段來源(滑動窗口/退避重試)、TS 解多工 | 解析/來源/demux 單測 + 真實電台 e2e(ignored) |
| `autostart.rs` | 開機啟動Backend trait(注入手)+ auto-launch 系統實作 | 失敗路徑注入測試 |
| `audio/buffer.rs` + `output.rs` | 緩衝、cpal 輸出、音量 | — |
| `library/` | StationRepo:CRUD、最愛、排序、歷史 | CRUD 單元測試 |
| `search/` | 電台目錄:本地鏡像庫(localdb)+ 批量同步(sync)+ 內建初始資料(seed)+ Radio Browser client(降級/容錯) | 解析測試(mock JSON)、本地搜尋/同步/seed 匯入測試 |
| `config.rs` | 設定讀寫、預設值 | — |
| `tray.rs` / `hotkeys.rs` | 系統整合,轉發為 Command/Event | 手動 |

## 5.4 併發模型
- **UI 執行緒**:eframe 主迴圈;非阻塞接收 `Event`。
- **音訊執行緒**:單一執行緒擁有串流/解碼/輸出全生命週期;停止、換台、重連皆由 Command 驅動。
- **資料庫同步/匯入 worker(v0.2.0)**:各自獨立執行緒;進度經 channel 回 UI 執行緒輪詢(每幀 `try_recv`)。同步與初始匯入**不可並行**(共用同一 staging 檔),以 `is_busy()` 狀態守衛。
- **tray / hotkey 回呼**:跨執行緒僅 sending Command(_channel  handles 為 Send_)。
- **共用狀態**:僅「現在播放資訊、音量、狀態」以 `Arc<Mutex<..>>` 或事件推送;原則為訊息傳遞,最小化鎖。鏡像庫讀取採**每查詢開啟**(無長連線),避開 Windows rename 鎖檔問題。

## 5.5 資料庫 Schema(SQLite)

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
-- v0.3.0(schema v2,LI-003):正規化 URL 去重
ALTER TABLE stations ADD COLUMN url_normalized TEXT;  -- migrate 時回填
CREATE UNIQUE INDEX idx_stations_url_normalized ON stations(url_normalized);
-- 衝突(舊列正規化後相同)時降級為非唯一索引 + warn,永不丟列。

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

## 5.6 設定檔(JSON,`dirs::config_dir()/myradio/config.json`)

```jsonc
{
  "volume": 80,
  "muted": false,
  "theme": "system",            // system | dark | light(UI-004)
  "accent_color": "",           // 強調色 preset key(""=預設;blue/green/orange/red/purple/cyan)
  "hotkeys": {},                // 自訂快捷鍵(action → "ctrl+alt+j" 樣式;未設定=預設)
  "autostart": false,           // 開機啟動(SY-011;啟動時以系統實際登記對齊)
  "panel_mode": "full",         // 面板模式(UI-009.F4):full | mini(小型播放器面板)
  "language": "zh-Hant",        // P1
  "close_behavior": "tray",     // tray | quit
  "buffer_target_secs": 8,
  "last_station_id": 12,
  "rb_auto_sync": true,         // 電台資料庫自動同步(v0.2.0)
  "rb_sync_days": 7,            // 自動同步間隔(天,1–90)
  "window": { "width": 900, "height": 600, "maximized": false }
}
```

## 5.7 Radio Browser API 整合

- **Base URL(鏡像)**:`de1.api.radio-browser.info`(主),備援 `at1` / `nl1` / `ch1` 等;可經 `GET /json/servers` 取得清單。失敗時自動降級下一鏡像。

- **本地資料庫鏡像(v0.2.0)**:整個目錄同步到 `<app_dir>/radio-browser.db`(獨立於電台庫 `myradio.db`),搜尋/自愈直接查本地 SQL,不因搜尋連網。
  - **內建初始資料庫**:首次啟動且本地庫不存在時,自動匯入編譯進程式的快照 `assets/rb_seed.json`(產生:`cargo run --example gen_rb_seed [count]`;clickcount 前 2 萬台、有 resolved URL、精簡欄位(v0.3.0 起含 HLS 條目))。匯入走與網路同步相同的 staging + 原子換檔程序,`synced_at` = 快照產生時間 → 過期即自動接續完整同步。快照隨版本提交(≈6.5 MB,二進制 +6.5 MB),每次發布前重新產生。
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

## 5.8 音訊管線細節(ICY 流程)

1. `GET <stream url>`,請求標頭含 `Icy-MetaData: 1` 與識別 User-Agent。
2. 讀回應標頭:`ICY-Meta-Interval: N`(有則代表每 N  bytes 音訊後交錯一段 metadata)。
3. 剝離器(spliter):
   - 累計 N bytes 音訊 → 讀 1 byte 長度前綴 L → 讀 L bytes metadata 文字(`'StreamTitle=...;')→ 解析 `StreamTitle` → 發 `Event::Metadata`。
   - 音訊 bytes → 解碼器。
4. 無 `ICY-Meta-Interval`:跳過剝離,直接解碼(FR-06 降級行為)。
5. 解碼:symphonia 由 bytes 流建立 demuxer/decoder(non-seekable;MP3 與 AAC-ADTS 皆為 frame-based,可行);輸出 f32 PCM → 寫入有界 buffer(原始取樣,增益留待輸出端)。
6. 輸出:cpal `OutputStream` 自 buffer 拉取並即時套用最新音量增益(AU-002:每個輸出區塊讀取,變更 ≤100 ms 生效、與緩衝水位無關);buffer 高水位(> 30s)丟棄最舊資料(live radio 可容忍);低水位(< 2s)進入「緩衝中」狀態。
7. 錯誤/串流終了 → 重連狀態機(FR-04);重連成功後清空 buffer 重新緩衝。

---
