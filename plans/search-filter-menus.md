# Plan: SR-001.F1(修訂)/F7 搜尋選單 + SR-002.F9 可播格式過濾

> Status: done(GUI 互動驗收待使用者確認)| Spec: [SR-001](../specs/search/SR-001-search.md)、[SR-002](../specs/search/SR-002-local-mirror.md) | ADRs: none
> A plan describes **how**, and adds no requirements; new behavior means
> changing the spec first.

## Scope

Requirements covered by this plan:

| Requirement | Level | This round |
|---|---|---|
| SR-002.F9 | MUST | implement(同步/匯入寫入時過濾不支援格式) |
| SR-001.F7 | MUST | implement(國家/語言選單,選項來自本地鏡像) |
| SR-001.F1(修訂) | MUST | implement(面板移除 codec 輸入欄;結果顯示不變) |
| SR-001.F6 | MUST | 不動(搜尋語義不變;`SearchParams.codec` 保留供 API 對齊/測試) |

## Hard-constraint self-check (AGENTS.md "Hard constraints")

| Clause | Answer |
|---|---|
| 1. Spec 為需求唯一來源 | 先改 SR-001/SR-002 條款(F1 修訂、新增 F7/F9)再實作 |
| 2. 嚴格 TDD | 每個條款先寫 RED 測試;一次一個 ID;不弱化斷言(受影響舊測試因行為變更而更新fixture/期望,並加註 spec ID) |
| 3. ID 永不重編/重用 | F7/F9 為新 ID;F1 就地修訂並附日期註記(沿用 SR-002.F3 修訂慣例) |
| 4. 放寬章程須先立 ADR | 未放寬任何章程條款(無 ADR) |
| 5. 全 repo 繁體中文 | 文件/UI 字串/測試註解繁體中文;tracing 日誌英文 |
| 6. commit 前品質 gate | `cargo test` 全綠 + `cargo clippy -p myradio --all-targets -- -D warnings` 零警告 |
| 7. 語言分工 | UI 字串「國家/語言/全部/…」、文件繁中;log 英文 |

## Design

- **SR-002.F9(格式過濾,寫入時)**
  - 新模組 `src/search/codec_support.rs`:`is_format_supported(codec, hls)`
    + `SearchStation::is_format_supported()`。白名單(MP3/AAC/AAC+/OGG/
    OPUS/FLAC/WAV,不區分大小寫;`hls=1` 一律 true;None/空 + 非 HLS →
    false)。對齊 SY-007/FORMAT-MATRIX;新增解碼支援時只改這一支。
  - `sync.rs::build_staging` 插入前過濾(跳過列 + `SyncSummary.skipped`
    計數、結尾 tracing::info 英文 log)。同步與 seed 匯入共用此路徑
    (`seed::import_snapshot` 走 `sync::sync`),一處過濾兩路徑生效。
  - `examples/gen_rb_seed.rs` **不改**:快照維持原始(F3 語義),過濾是
    app 寫入時的原則;`committed_seed_imports` 測試期望隨之調整。
  - 既有鏡像不做就地 migration:下次同步原子換檔後乾淨(SR-002.F9 已
    載明;開發機可刪 `radio-browser.db` 重新匯入 seed 立即驗證)。
- **SR-001.F7(選單)**
  - `localdb.rs` 新增 `distinct_countries` / `distinct_languages`:
    `SELECT col FROM rb_stations WHERE COALESCE(lastcheckok,1)=1 AND col
    非空 GROUP BY col ORDER BY COUNT(*) DESC, col ASC`(與搜尋同
    hidebroken 語義;7 萬筆 GROUP BY 毫秒級,僅面板開啟/同步完成時執行)。
  - `SearchState`:`codec` 欄位移除;新增 `country_options`/`language_options`
    快取。`app.rs`:`refresh_search_filter_options()`(open_search 與
    `SyncOutcome::Done` 呼叫;目前選值不在新選項時重置為「全部」);
    `params_of` 不再帶 codec。
  - 選單控件:自繪 `src/ui/combo.rs::searchable_combo` — 以
    `egui::ComboBox`(popup 機制/主題令牌沿用 UI-006)內部包過濾
    TextEdit + ScrollArea + `selectable_value` 列表;無新依賴
    (egui 0.38 原生 ComboBox 無搜尋框;egui_extras 不引入)。
    過濾:不區分大小寫子字串;列表上限 300 筆 + 「請輸入以縮小範圍」
    提示(877 語言全渲染的保護)。純滑鼠可完成選擇(過濾框為輔助)。
  - 本地庫未就緒(選項空)→ 降級自由輸入(現行 TextEdit,向後相容)。
- **公開介面/資料格式**:無 schema 變更;`SyncSummary` 加 `skipped` 欄位
  (內部型別);`SearchParams` 不變。無新依賴。

## Test strategy

| Requirement | Test | Type |
|---|---|---|
| SR-002.F9 | `codec_support_whitelist_*`(unit:大小寫/HLS 豁免/空值) | unit |
| SR-002.F9 | `sr_002_f9_sync_skips_unsupported_codecs`(sync:FLV/UNKNOWN 非 HLS 剔除、HLS 保留、skipped 計數) | unit |
| SR-002.F9 | `sr_002_f9_seed_import_filters_unsupported`(seed fixture 同規則) | unit |
| SR-001.F7 | `sr_001_f7_facet_*`(localdb:定序/去空/hidebroken) | unit |
| SR-001.F1/F7 | 面板無 codec 欄、選單純滑鼠可選、選取即搜尋 | manual |

## Tasks

- [x] T1 (SR-002.F9) RED:codec_support 白名單測試 + sync 過濾測試 + seed 過濾測試
- [x] T2 (SR-002.F9) GREEN:`codec_support.rs` + `build_staging` 過濾 + `SyncSummary.skipped`;更新受影響舊測試(加 spec 註記)
- [x] T3 (SR-001.F7) RED:facet 查詢測試
- [x] T4 (SR-001.F7) GREEN:`localdb::distinct_countries/languages`
- [x] T5 (SR-001.F7) app 接線:`SearchState` 選項快取、`refresh_search_filter_options`、open_search/Done 呼叫點、`params_of` 去 codec
- [x] T6 (SR-001.F1/F7) UI:`ui/combo.rs::searchable_combo` + 搜尋面板國家/語言選單(含自由輸入降級)、移除 codec 輸入欄
- [x] T7 手動驗收:資料層已驗(2026-12-18:刪舊鏡像重匯入 → 19,983 入庫/17
      剔除;FLV 與非 HLS UNKNOWN 消失、BBC Radio 4 等 HLS 保留、facet 查詢
      正確、app 啟動冒煙綠);GUI 互動(純滑鼠選單、選取即搜尋、Esc 只關
      選單)待使用者確認
- [x] T8 write-back:spec `impl`/Acceptance/Status & gaps、CHANGELOG、FORMAT-MATRIX 註記、commit(`Spec:`/`Plan:` footers)

## Verify

```bash
cargo test
cargo clippy -p myradio --all-targets -- -D warnings
```

## Risks

- 877 語言選單全量渲染效能 → 列表上限 300 + 過濾框;實測確認。
- 既有鏡像含舊資料(未過濾)→ 下次同步前搜尋仍可能出現不支援電台;
  開發機以刪檔重匯入驗證;一般使用者最長 `rb_sync_days`(7 天)自動乾淨。
- 遠端降級路徑(本地庫未就緒)不過濾(降級模式,現行語義;SR-002.F9
  範圍為鏡像寫入)— 手動驗收時確認降級選單(自由輸入)可用。