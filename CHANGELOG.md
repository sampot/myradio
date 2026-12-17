# Changelog

本檔案記錄 MyRadio 的所有重要變更。

格式參考 [Keep a Changelog](https://keepachangelog.com/zh-TW/);
版本號採 [SemVer](https://semver.org/lang/zh-TW/)。

## [Unreleased]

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

[Unreleased]: https://github.com/sampot/myradio/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/sampot/myradio/releases/tag/v0.1.0