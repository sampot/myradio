---
id: SR-002
title: 本地目錄鏡像與內建初始資料庫
domain: search
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-07(legacy,本地化部分)+ §5.7, ADR-001]
---

# SR-002 本地目錄鏡像與內建初始資料庫

## Summary

讓整個 Radio Browser 目錄落地本地 SQLite,搜尋/自愈離線可用且不再每次
連線 API。首次啟動以編譯進程式的快照(內建初始資料庫)立即提供本地搜尋,
完整目錄由背景批次同步取代;同步採原子換檔,失敗不影響現用資料庫。
2026-12-18 起鏡像僅含程式可播的格式(F9)。

## Requirements

### Functional requirements

- **SR-002.F1**(MUST)整個目錄同步到 `<app_dir>/radio-browser.db`(獨立於電台庫 `myradio.db`);同步來源為批量分頁 `GET /json/stations?hidebroken=true&order=clickcount&reverse=true&limit=5000&offset=N`。
- **SR-002.F2**(MUST)寫入程序:分頁寫入 staging 檔(`radio-browser.db.sync-tmp`)→ 單一次交易 + 索引 → 記錄 `rb_meta(synced_at, row_count)` → 原子 rename 換檔。任何階段失敗都保留原資料庫可繼續使用,暫存檔清除。
- **SR-002.F3**(MUST)首次啟動且本地庫不存在:自動匯入內建初始資料庫 `assets/rb_seed.json`(clickcount 前 2 萬台、有 resolved URL、精簡欄位;產生:`cargo run --example gen_rb_seed [count]`),離線也能立即搜尋。匯入走與網路同步相同的 staging + 原子換檔程序。
  - v0.3.0 修訂(2026-12-17):移除「非 HLS」排除 — AU-008 落地後 HLS 可播,
    初始資料含 HLS 條目(AU-008.F6 可搜尋、可入庫、可播)。
- **SR-002.F4**(MUST)快照 `generated_at` 即鏡像 `synced_at` → 超過 `rb_sync_days` 天時由背景同步自動換成完整資料庫。
- **SR-002.F5**(MUST)同步時機:首次啟動自動、此後超過 `rb_sync_days` 天自動(設定可關,預設 7 天、clamp 1–90)、搜尋面板/設定頁手動「立即更新」。
- **SR-002.F6**(MUST)同步與初始匯入不可並行(共用同一 staging 檔),以 `is_busy()` 守衛。
- **SR-002.F7**(MUST)除同步外 app 不連線 Radio Browser(搜尋查本地 SR-001;播放不回報 clickcount — 已移除)。
- **SR-002.F8**(SHOULD)鏡像庫讀取採每查詢開啟(無長連線,避開 Windows rename 鎖檔問題)。
- **SR-002.F9**(MUST)不支援格式不入鏡像(2026-12-18):同步與初始匯入
  共用同一過濾 — 跳過「`hls=0` 且 codec 不在支援清單」的車站。支援清單
  對齊 SY-007/docs/FORMAT-MATRIX.md:MP3、AAC、AAC+、OGG(Vorbis)、Opus、
  FLAC、WAV(不區分大小寫;codec 遺失/空值之非 HLS 車站無法確認可播,
  同樣排除)。`hls=1` 一律保留 — HLS 為程式支援的容器(AU-008),其 codec
  欄位不可靠(UNKNOWN 含 BBC Radio 4 等已實測可播電台)。FLV、非 HLS 之
  UNKNOWN/AC-3 等由此排除(實測全目錄約 0.05%)。快照資產本身不變(F3 之
  產生器維持原始快照),過濾發生於寫入時;既有鏡像於下次同步原子換檔後
  乾淨(最長 `rb_sync_days` 天,或手動「立即更新」),不做就地 migration。

### Non-functional requirements

- **SR-002.N1**(MUST)初始匯入於背景執行緒、不阻塞啟動(實測 2 萬筆 ≈ 67ms)。
- **SR-002.N2**(SHOULD)完整同步 ≈7 萬筆於 1–2 分鐘內完成(實測 105s)。

## Acceptance

- [x] `sync` 單元測試(4 項)+ `seed` 匯入測試(4 項,含真實快照)
- [x] 端對端(ignored):真實同步 ≈7 萬筆、105 秒 → 本地搜尋成功
- [x] 首啟動冒煙:無本地庫 → 自動匯入 2 萬筆(67ms)→ 搜尋立即本地
- [x] 同步失敗不影響現用資料庫(原子換檔 + 失敗保留原庫測試)
- [x] 格式過濾測試:不支援 codec 不入庫、HLS 一律保留、匯入同過濾
      (SR-002.F9)— `codec_support_*` ×3、`sr_002_f9_sync_skips_unsupported_codecs`、
      `sr_002_f9_seed_import_filters_unsupported` + 真實首啟動冒煙
      (2 萬筆快照 → 19,983 入庫/17 剔除,2026-12-18)

## Status & gaps

- 已實作(v0.2.0)。官方每日 gz 備份(`backups.radio-browser.info`)評估後
  不採用:缺 codec/bitrate/hls/clickcount/url_resolved 欄位。快照需隨版本
  提交,每次發布前重跑產生器。
- 2026-12-18:F9 落地 — `search/codec_support.rs` 白名單 + 同步寫入時過濾
  (sync/seed 共用路徑);真實首啟動冒煙:20,000 筆快照 → 19,983 入庫/17
  剔除(FLV 7 + 非 HLS UNKNOWN 10),HLS(含 BBC Radio 4 等 UNKNOWN)全數
  保留。既有鏡像不做就地清理,下次同步原子換檔後乾淨。

## Open questions

- 無。

## Related

- Specs: SR-001(搜尋消費本地庫)、AU-007(自愈消費本地庫)、SY-010(網路紀律)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-07 + §5.7;schema:docs/ARCHITECTURE.md §資料庫 Schema