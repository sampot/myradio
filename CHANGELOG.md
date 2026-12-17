# Changelog

本檔案記錄 MyRadio 的所有重要變更。

格式參考 [Keep a Changelog](https://keepachangelog.com/zh-TW/);
版本號採 [SemVer](https://semver.org/lang/zh-TW/)。

## [Unreleased]

### 文件與流程
- **採用 spec-driven development(ADR-001)** — 建立 `specs/`(25 份規格、
  穩定條款 ID:`AU/LI/SR/UI/SY-NNN`)、`specs/PROCESS.md`、`plans/`、
  `docs/DECISIONS.md`、`AGENTS.md` 章程;舊 SPEC.md v0.2 的 FR/NFR 完整遷移
  (對照表見 `specs/README.md`),SPEC.md 改為概覽;技術參考移至
  `docs/ARCHITECTURE.md`、`docs/FORMAT-MATRIX.md`

## [0.2.0] - 2026-12-17

### 新增
- **內建初始資料庫** — Radio Browser 收聽次數前 2 萬台(非 HLS)快照編譯進程式,首次啟動自動匯入本地(實測 67ms):**裝好就能離線搜尋,免等下載**;快照過期(7 天)時自動接續背景同步換成完整資料庫;每次發布前以 `cargo run --example gen_rb_seed` 重新產生
- **電台資料庫本地化** — 整個 Radio Browser 目錄(≈7 萬筆電台)同步到本地 SQLite(`radio-browser.db`),搜尋直接查本地、**不再每次連線遠端 API**:
  - 同步時機:首次啟動自動、超過 7 天自動更新(設定頁可關)、搜尋面板/設定頁手動「立即更新」;完整同步約 1–2 分鐘
  - 原子換檔:同步寫入暫存檔完成後才一次性換入,失敗不影響現用資料庫(離線/中斷時搜尋自動降級遠端,完成後無縫切回本地)
  - 搜尋面板顯示資料庫狀態(同步日期、筆數、進度)
- **串流自愈離線化**:循環片段自癒改先查本地鏡像資料庫找替代來源,無候選才連遠端
- 設定項:`rb_auto_sync`(預設開啟)、`rb_sync_days`(預設 7 天,1–90)

### 移除
- **clickcount 回報**:播放時不再 POST 給 Radio Browser;除同步外 app 不再連線 Radio Browser(完全離線可用)

### 文件
- 「說明」選單與設定「關於」加入 radio-browser.info 資料致謝(社群授權要求)

## [0.1.1] - 2026-12-17

### 修復與強化
- **串流強固性:循環片段偵測與來源自癒** — 修正「透過搜尋加入的電台(如 ICRT)只播放一小段循環聲音」的問題:
  - 根因:Radio Browser 失效條目的伺服器只發十幾秒的宣傳循環片段 — HTTP、解碼、輸出全部正常,唯內容是 loop(實測 ICRT teaser 為 11.2 秒、262 個唯一訊框週期重複)
  - 播放中偵測:解碼執行緒統計編碼框重複率(FNV-1a 雜湊;≥1024 框且重複 ≥60% → 疑似循環),每 session 最多回報一次、不中斷播放
  - 自動自癒:Radio Browser 來源的電台自動搜尋同名條目(排除自身 uuid、當前 URL、HLS),切換至收聽次數最高的替代來源並持久化;每電台每次執行上限一次自動切換,避免抖動
  - 非 Radio Browser 來源:僅狀態列提示
- 單元測試:偵測器(含 ICRT teaser 形狀迴歸)+ 候選篩選;端對端迴歸測試(ignored,真實 teaser URL 全鏈路)

## [0.1.0] - 2026-12-16

首個正式版本。

### 播放引擎
- ICY 串流播放:MP3(MPEG-1/2 Layer III)、AAC-LC(ADTS/MP4)
- 串流中斷自動重連(指數退避);暫停=斷線、恢復接回直播邊緣
- 軟體音量(PCM gain)+ 靜音;緩衝目標 2–60 秒可調(執行期即時生效)
- ICY metadata 即時曲目顯示;過長標題跑馬燈捲動;無 metadata 時降級顯示 codec/bitrate

### 電台庫
- SQLite 本地資料庫:新增/編輯/刪除、我的最愛、最近收聽、播放計次
- 資料庫/設定檔損壞自動重建(舊檔保留),永不崩潰

### Radio Browser 搜尋
- 關鍵字 + 國家/語言/標籤/codec 篩選;300ms debounce;50 筆/頁分頁
- 鏡像容錯降級(de1→at1→nl1→ch1);一鍵入庫(stationuuid 去重)
- 播放入庫電台時回報 clickcount( best-effort)

### 系統整合
- 系統匣:三狀態圖示(播放/暫停/停止)、常駐選單、關閉視窗收進系統匣
- 全域快捷鍵:播放/暫停、音量±、上/下一台(被佔用時僅提示不崩潰)
- 設定頁:關閉行為、緩衝目標、關於;修改立即生效並持久化
- 主題跟隨系統深/淺,可手動覆寫

### 打包
- macOS:`.app` + `.dmg`(ad-hoc 簽章;Developer ID + 公證為選填)
- Windows:NSIS per-user 安裝程式
- Linux:`.deb` + AppImage

### 已知限制
- HLS(.m3u8)/Opus 不支援(v0.2 ffmpeg fallback)
- 無自動更新(v0.2:狀態列提示 + Homebrew cask)
- 未簽章建置:macOS 首次開啟需右鍵→打開

[Unreleased]: https://github.com/sampot/myradio/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/sampot/myradio/releases/tag/v0.2.0
[0.1.1]: https://github.com/sampot/myradio/releases/tag/v0.1.1
[0.1.0]: https://github.com/sampot/myradio/releases/tag/v0.1.0