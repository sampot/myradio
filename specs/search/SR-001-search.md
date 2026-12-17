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

- **SR-001.F1**(MUST)搜尋面板:關鍵字 + 篩選器(國家、語言、標籤、codec)。
- **SR-001.F2**(MUST)結果欄位:名稱、favicon、標籤(截斷顯示)、codec、bitrate、clickcount。
- **SR-001.F3**(MUST)本地優先:本地鏡像庫存在即直接查本地 SQL,不因搜尋連網;未就緒時降級遠端搜尋,就緒後無縫切回。
- **SR-001.F4**(MUST)一鍵入庫(LI-001);以 `stationuuid` 去重(已入庫則提示)。
- **SR-001.F5**(SHOULD)搜尋 debounce 300ms;單頁 50 筆;分頁載入更多。
- **SR-001.F6**(MUST)本地搜尋語義對齊遠端:hidebroken(`COALESCE(lastcheckok,1)=1`)、clickcount 遞減 + 名稱/uuid 穩定定序、name 子字串(不區分大小寫、LIKE 萬用字元跳脫)、國家比對名稱或 ISO 代碼、語言子字串、標籤整段精確比對、codec 不區分大小寫精確比對。

### Non-functional requirements

- **SR-001.N1**(MUST)本地搜尋回應 < 100ms(≈7 萬筆 LIKE 掃描;實測毫秒級)。

## Acceptance

- [x] `localdb::search` 單元測試(13 項:子字串/國家/語言/標籤/codec/hidebroken/定序/分頁)
- [x] 端對端(ignored):真實同步後本地搜尋 jazz 成功
- [x] 可搜到並播放至少 3 個不同國家/類型的電台(手動,v0.1.0 驗收)
- [x] 中斷網路後搜尋仍可用(本地庫已同步或已匯入初始資料時;冒煙實測)

## Status & gaps

- 已實作(v0.2.0)。篩選選項清單(國家/語言下拉)現為自由輸入;遠端路徑
  之 countries/languages 端點未使用。

## Open questions

- 無。

## Related

- Specs: SR-002(本地鏡像)、AU-007(自愈借用搜尋)、UI-001(搜尋面板)
- Charter: AGENTS.md Hard constraints;SY-010(搜尋不連網)
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-07;API 細節:docs/ARCHITECTURE.md §Radio Browser API