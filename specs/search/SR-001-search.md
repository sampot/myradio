---
id: SR-001
title: 電台搜尋(本地優先)
domain: search
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-07(legacy,搜尋部分), ADR-001]
---

# SR-001 電台搜尋(本地優先)

## Summary

解決使用者尋找並加入電台的需求:關鍵字 + 篩選器搜尋 Radio Browser 目錄。
v0.2.0 起搜尋查本地鏡像資料庫、不連網;本地庫未就緒(首次匯入中/損毀)時
降級走遠端。目錄如何落地本地見 SR-002。

## Requirements

### Functional requirements

- **SR-001.F1**(MUST)搜尋面板:關鍵字 + 篩選器(國家、語言、標籤)。
  2026-12-18 修訂:國家/語言改為選單(F7,不要求打字);codec 篩選輸入
  移除 — 鏡像僅含可播格式(SR-002.F9),使用者不在意 codec;結果欄位
  亦不顯示 codec(F8,2026-12-18 修訂;原「仍顯示 codec(F2 不變)」
  隨 UI-008.F1 失效)。
- **SR-001.F2**(MUST)結果欄位:名稱、favicon、標籤(截斷顯示)、codec、bitrate、clickcount。[retired; see SR-001.F8]
- **SR-001.F3**(MUST)本地優先:本地鏡像庫存在即直接查本地 SQL,不因搜尋連網;未就緒時降級遠端搜尋,就緒後無縫切回。
- **SR-001.F4**(MUST)一鍵入庫(LI-001);以 `stationuuid` 去重(已入庫則提示)。
- **SR-001.F5**(SHOULD)搜尋 debounce 300ms;單頁 50 筆;分頁載入更多。
- **SR-001.F6**(MUST)本地搜尋語義對齊遠端:hidebroken(`COALESCE(lastcheckok,1)=1`)、clickcount 遞減 + 名稱/uuid 穩定定序、name 子字串(不區分大小寫、LIKE 萬用字元跳脫)、國家比對名稱或 ISO 代碼、語言子字串、標籤整段精確比對、codec 不區分大小寫精確比對。
- **SR-001.F7**(MUST)國家/語言選單(2026-12-18):選項來自本地鏡像庫
  的非空 DISTINCT 值(僅 hidebroken 語義內之車站,同 F6),依站數遞減、
  同數按名稱排序;首項「全部」= 不篩選;選單內附過濾輸入框(純滑鼠
  瀏覽即可完成選擇,打字僅為輔助)。選項載入:搜尋面板開啟時 + 同步/匯入
  完成後;本地庫未就緒(無選項)時降級為自由輸入(現行行為)。選取變更
  觸發 debounce 搜尋(F5)。搜尋全程不連網(SY-010;不使用遠端
  countries/languages 端點)。
- **SR-001.F8**(MUST)結果欄位:名稱、標籤(截斷顯示 — 逗號分隔取前
  3 個以「/」連接);**不顯示 codec、bitrate、點擊數**(UI-008.F1;
  取代 F2)。搜尋語義不變(F6);「入庫」按鈕與「已入庫」狀態不變
  (F4)。

### Non-functional requirements

- **SR-001.N1**(MUST)本地搜尋回應 < 100ms(≈7 萬筆 LIKE 掃描;實測毫秒級)。

## Acceptance

- [x] `localdb::search` 單元測試(13 項:子字串/國家/語言/標籤/codec/hidebroken/定序/分頁)
- [x] 端對端(ignored):真實同步後本地搜尋 jazz 成功
- [x] 可搜到並播放至少 3 個不同國家/類型的電台(手動,v0.1.0 驗收)
- [x] 中斷網路後搜尋仍可用(本地庫已同步或已匯入初始資料時;冒煙實測)
- [x] facet 選項查詢單元測試(定序/去空/hidebroken;SR-001.F7)—
      `sr_001_f7_facet_options_frequency_ordered`
- [x] 手動驗收:國家/語言選單可純滑鼠選擇、選取即搜尋、面板無 codec
      輸入欄且結果列仍顯示 codec(SR-001.F1/F7)— 2026-12-18 使用者
      確認通過(含 ▾ 字形、Esc 只關選單)
- [x] 單元:結果中繼資料僅含標籤、無 codec/bitrate/點擊數
      (`sr_001_f8_*`)— SR-001.F8
- [x] 手動驗收:結果列不再顯示 codec/位元率/點擊數 — SR-001.F8
      (2026-12-18 使用者確認通過)

## Status & gaps

- 已實作(v0.2.0)。2026-12-18:F1 修訂 + F7 落地 — 國家/語言改為可搜尋
  選單(`ui/combo.rs`,選項來自本地鏡像庫、不連網;遠端 countries/languages
  端點續未使用),codec 篩選輸入移除;本地庫未就緒時降級自由輸入。
  GUI 手動驗收通過(2026-12-18)。
- 2026-12-18:F2 退役、F8 落地(ADR-003,使用者要求 UI 不顯示技術名詞)
  — 結果列移除 codec/bitrate/點擊數,僅留名稱+標籤(`result_meta` 純函數
  + 單元測試綠);原 F2 之 favicon 顯示項目未曾實作(結果列為純文字列),
  本輪未補,如需另立條款。手動驗收通過(2026-12-18,使用者確認)。

## Open questions

- 無。

## Related

- Specs: SR-002(本地鏡像)、AU-007(自愈借用搜尋)、UI-001(搜尋面板)、
  UI-008.F1(用戶友善文字)
- Charter: AGENTS.md Hard constraints;SY-010(搜尋不連網)
- ADRs: ADR-001、ADR-003(不顯示技術名詞)
- Legacy: SPEC.md v0.2 FR-07;API 細節:docs/ARCHITECTURE.md §Radio Browser API