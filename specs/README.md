# specs/ — 需求來源 of truth

> 流程見 [PROCESS.md](PROCESS.md);章程見根目錄 [`AGENTS.md`](../AGENTS.md);
> 決策記錄見 [`docs/DECISIONS.md`](../docs/DECISIONS.md)。

## 領域

| 目錄 | 前綴 | 範圍 |
|---|---|---|
| `audio/` | AU | 串流管線:連線/重連、解碼/緩衝、ICY、循環自癒、音量、播放錯誤 |
| `library/` | LI | 電台庫:CRUD、我的最愛、最近收聽、排序 |
| `search/` | SR | 電台目錄:Radio Browser 搜尋、本地鏡像同步、內建初始資料 |
| `ui/` | UI | 介面:主視窗、清單、播放列、編輯器、主題 |
| `system/` | SY | 系統整合與橫切 NFR:系統匣、快捷鍵、設定、持久化、效能/可靠/隱私 |

## 規格索引

| ID | 標題 | 領域 | Status | impl |
|---|---|---|---|---|
| [AU-001](audio/AU-001-playback-control.md) | 播放控制與暫停語義 | audio | accepted | done |
| [AU-002](audio/AU-002-volume.md) | 音量控制 | audio | accepted | done |
| [AU-003](audio/AU-003-reconnect.md) | 串流重連 | audio | accepted | done |
| [AU-004](audio/AU-004-buffering.md) | 緩衝與狀態顯示 | audio | accepted | done |
| [AU-005](audio/AU-005-icy-metadata.md) | ICY 中繼資料 | audio | accepted | done |
| [AU-006](audio/AU-006-error-handling.md) | 播放錯誤分類與處理 | audio | accepted | done |
| [AU-007](audio/AU-007-loop-healing.md) | 循環片段偵測與自癒 | audio | accepted | done |
| [AU-008](audio/AU-008-hls-playback.md) | HLS 串流播放 | audio | accepted | done |
| [AU-009](audio/AU-009-extended-codecs.md) | 擴充解碼支援(Opus / HE-AAC) | audio | accepted | done |
| [LI-001](library/LI-001-station-management.md) | 電台庫管理 | library | accepted | done |
| [LI-002](library/LI-002-favorites-history.md) | 我的最愛與最近收聽 | library | accepted | done |
| [LI-003](library/LI-003-import-export.md) | 電台清單匯入/匯出與去重強化 | library | accepted | done |
| [SR-001](search/SR-001-search.md) | 電台搜尋(本地優先) | search | accepted | done |
| [SR-002](search/SR-002-local-mirror.md) | 本地目錄鏡像與內建初始資料庫 | search | accepted | done |
| [UI-001](ui/UI-001-main-window.md) | 主視窗與電台清單 | ui | accepted | done |
| [UI-002](ui/UI-002-player-bar.md) | 播放列與狀態顯示 | ui | accepted | done |
| [UI-003](ui/UI-003-station-editor.md) | 電台編輯器(dialog) | ui | accepted | done |
| [UI-004](ui/UI-004-theme.md) | 主題 | ui | accepted | done(F1;F2 為 P1) |
| [UI-005](ui/UI-005-dialog-close.md) | 對話框關閉互動(ESC 與視覺點擊) | ui | accepted | done |
| [UI-006](ui/UI-006-visual-design-language.md) | 視覺設計語言 | ui | accepted | done |
| [UI-007](ui/UI-007-station-covers.md) | 電台封面 | ui | accepted | done |
| [UI-008](ui/UI-008-friendly-wording.md) | 用戶友善文字(不顯示技術名詞) | ui | accepted | done |
| [UI-009](ui/UI-009-compact-player-panel.md) | 小型播放器面板 | ui | accepted | done(待手動驗收) |
| [SY-001](system/SY-001-tray.md) | 系統匣 | system | accepted | done |
| [SY-002](system/SY-002-hotkeys.md) | 全域快捷鍵 | system | accepted | done |
| [SY-003](system/SY-003-persistence.md) | 資料持久化 | system | accepted | done |
| [SY-004](system/SY-004-settings.md) | 設定頁 | system | accepted | done(P0;P1 項未實作) |
| [SY-005](system/SY-005-performance.md) | 效能指標 | system | accepted | done |
| [SY-006](system/SY-006-reliability.md) | 可靠性 | system | accepted | partial(24h SHOULD 觀察) |
| [SY-007](system/SY-007-platform-formats.md) | 平台與格式相容性 | system | accepted | done |
| [SY-008](system/SY-008-packaging.md) | 打包與發布 | system | accepted | partial(Win/Linux 實機抽驗) |
| [SY-009](system/SY-009-maintainability.md) | 可維護性 | system | accepted | done |
| [SY-010](system/SY-010-privacy.md) | 隱私與網路紀律 | system | accepted | done |
| [SY-011](system/SY-011-login-item.md) | 開機啟動(登入時執行) | system | accepted | done |

## 舊 ID 對照(SPEC.md v0.2 → specs/,ADR-001)

舊 `FR-NN`/`NFR-NN` 永久退役,**永不重用**;對照如下:

| Legacy | 新 ID | | Legacy | 新 ID |
|---|---|---|---|---|
| FR-01 | LI-001 | | FR-08 | LI-002 |
| FR-02 | AU-001 | | FR-09 | SY-001 |
| FR-03 | AU-002 | | FR-10 | SY-002 |
| FR-04 | AU-003 | | FR-11 | SY-003 |
| FR-05 | AU-004 | | FR-12 | SY-004 |
| FR-06 | AU-005 | | NFR-01 | SY-005 |
| FR-07 | SR-001 + SR-002 | | NFR-02 | SY-006 |
| FR-13 | AU-006 | | NFR-03 | SY-007 |
| FR-14 | AU-007 | | NFR-04 | SY-008 |
| §6.1/§6.2 | UI-001(+SR-001.F5) | | NFR-05 | SY-009 |
| §6.3 | UI-003 | | NFR-06 | SY-010 |
| §6.4 | UI-002 | | §6.7 | UI-004 |
| §6.6 | SY-002.F1 | | | |