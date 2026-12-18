# Changelog

本檔案記錄 MyRadio 的所有重要變更。

格式參考 [Keep a Changelog](https://keepachangelog.com/zh-TW/);
版本號採 [SemVer](https://semver.org/lang/zh-TW/)。

## [Unreleased]

### 新增
- **小型播放器面板**(UI-009)— 播放列按鈕或「檢視」選單一鍵切換完整
  UI ↔ 小型面板:小型面板為固定小視窗(~360×170、不可縮放),只顯示
  當前電台、節目名稱、五態狀態、⏮ ⏯ ⏭、音量/靜音與返回按鈕;模式
  跨重啟記憶(config `panel_mode`),切換期間播放不中斷,切回完整 UI
  恢復原視窗大小
- **搜尋面板「關閉」按鈕**(UI-005.F2)— 面板底端右側、捲動區外
  恆可見;滑鼠/觸控點擊即關閉(與設定頁一致)
- **國家/語言選單篩選**(SR-001.F7)— 搜尋面板的國家與語言改為可搜尋
  選單:選項來自本地鏡像庫(依站數遞減、首項「全部」、選單內附過濾框),
  純滑鼠即可完成選擇、不需打字;本地庫未就緒時降級為自由輸入

### 變更
- **用戶友善文字 — UI 不顯示技術名詞**(UI-008,ADR-003)— 移除
  codec/位元率顯示:播放列副標僅曲目(無曲目時只顯示電台名)、清單列
  徽章改顯示類型標籤、搜尋結果僅留名稱+標籤(移除點擊數)、錯誤訊息改
  日常中文(DNS/TLS/HTTP 等術語僅進日誌)、電台編輯器「URL」改「串流
  網址」並移除過時格式注意事項、設定「關於」移除技術棧行;系統匣
  tooltip 同步。codec 顯示管線(`Event::Codec`)一併移除;資料模型
  (codec/bitrate 欄位、SR-002.F9 可播性過濾)不變
- **播放列圖示向量化**(UI-002.F5)— transport 鍵(上一台/播放/暫停/下一台)、
  靜音鍵、五態狀態圖示與封面佔位符由 Unicode 字形改為程式繪製的向量
  幾何:跨平台不缺字、樣式統一;緩衝中狀態由靜態「◌」改為隨幀時間
  旋轉的開放弧線(補齊 UI-002.F3「旋轉」語意)
- **電台編輯器支援 ESC 關閉**(UI-005.F1)— 與「取消」同語義(丟棄
  未儲存輸入);三個對話框(設定/編輯器/搜尋)現在 ESC 與視覺點擊
  雙路徑關閉一致
- **本地電台資料庫僅含可播格式**(SR-002.F9)— 同步/初始匯入跳過非
  HLS 且 codec 不在支援清單(MP3/AAC/AAC+/OGG/Opus/FLAC/WAV)的車站
  (FLV、UNKNOWN 等,實測全目錄約 0.05%);HLS 一律保留(AU-008 容器
  支援,codec 欄位不可靠 — BBC Radio 4 等可播電台不受影響)。既有鏡像
  於下次同步自動換檔清理;搜尋面板移除 codec 篩選輸入欄(SR-001.F1;
  結果列 codec 顯示另見上方 UI-008 條目移除)

### 修復
- **音量/靜音調整立即生效**(AU-002.F1/N1)— 增益套用自解碼端移至輸出端:
  先前已緩衝的音訊(ICY 數秒、HLS 可達 ~20 秒)以舊音量播放,拖曳音量
  滑桿/點靜音感受上沒有作用;現在每個輸出區塊讀取最新增益,≤100 ms 內
  audible

## [0.3.0] - 2026-12-17

### 新增
- **HLS(.m3u8)串流播放** — 自建播放清單解析與 MPEG-TS audio-only 解多工
  (純 Rust、無外部程式);live 滑動窗口追蹤、區段指數退避重試;
  fMP4/CMAF 區段走 init 串接;BBC Radio 4(HE-AAC)與 FIP(AAC-LC)實測。
  加密串流(AES-128)明確提示不支援、不無限重試
- **HE-AAC/AAC+ 與 Opus 解碼** — symphonia 第三方 adapter(FDK AAC、libopus;
  皆非 GPL、靜態編入):商業電台高比率串流與 OGG Opus 電台可直接播放;
  SBR 輸出率(2× 核心率)自動修正;播放列顯示實際 codec(Opus、AAC+ 等)
- **電台庫匯出/匯入** — JSON 備份與匯入(跳過/覆蓋策略、逐筆驗證、
  近重複提示);匯入保留最愛/播放統計
- **個人化** — 深色/淺色/跟隨系統主題 + 6 色強調色;快捷鍵可重新綁定
  (至少一個修飾鍵、被佔用時保留原設定)或一鍵恢復預設
- **開機啟動** — 隨登入自動啟動(per-user 原生機制:macOS 登入項/
  Windows 使用者登入層級(HKCU Run)/Linux XDG;免管理員;機制不可用時降級提示)
- **資料庫 schema v2** — 正規化 URL 唯一索引(匯入/新增去重更正確;
  舊庫自動 migration,衝突時降級非唯一索引、永不丟列)
- **內建初始資料庫含 HLS 電台**(1,655/20,000 台)— 快照產生不再排除
  HLS(SR-002.F3 修訂):裝好即可搜尋、入庫、播放 HLS 電台

### 變更
- 播放列 codec 顯示:串流探測結果優先於電台庫 metadata
- 串流自愈候選不再排除 HLS 電台;搜尋面板移除「HLS 暫不支援」標註

### 文件與流程
- **採用 spec-driven development(ADR-001)** — 建立 `specs/`(25 份規格、
  穩定條款 ID:`AU/LI/SR/UI/SY-NNN`)、`specs/PROCESS.md`、`plans/`、
  `docs/DECISIONS.md`、`AGENTS.md` 章程;舊 SPEC.md v0.2 的 FR/NFR 完整遷移
  (對照表見 `specs/README.md`),SPEC.md 改為概覽;技術參考移至
  `docs/ARCHITECTURE.md`、`docs/FORMAT-MATRIX.md`
- **ADR-002:格式支援路線** — 純 Rust adapter 路線(FDK/libopus/HLS 自建),
  否決 ffmpeg(授權/外部程式);「純 Rust」定義為「無執行期外部程式、無 GPL」

### 授權注意(散佈)
- 內含 FDK AAC(Fraunhofer FDK AAC,BSD 式特別條款)與 libopus(BSD-3):
  散佈 binaries 時保留授權全文並提供原始碼途徑(見 `docs/DECISIONS.md`
  ADR-002 與 `docs/FORMAT-MATRIX.md`)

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