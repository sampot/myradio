# Changelog

本檔案記錄 MyRadio 的所有重要變更。

格式參考 [Keep a Changelog](https://keepachangelog.com/zh-TW/);
版本號採 [SemVer](https://semver.org/lang/zh-TW/)。

## [Unreleased]

## [0.1.0] - 2026-12-16

首个正式版本。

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
- 全域快捷鍵:播放/暫停、音量±、上/下一台(被占用時僅提示不崩潰)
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