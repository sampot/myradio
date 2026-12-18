---
id: AU-006
title: 播放錯誤分類與處理
domain: audio
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-13(legacy), ADR-001]
---

# AU-006 播放錯誤分類與處理

## Summary

解決播放失敗時的可理解回饋:錯誤分類、人類可讀提示、日誌記錄與「重試」
動作。不支援的格式明確提示且不無限重試。循環片段(聽得見但內容壞)另有
AU-007。

## Requirements

### Functional requirements

- **AU-006.F1**(MUST)錯誤分類:DNS 失敗、連線被拒、逾時、SSL 錯誤、不支援的格式、HTTP 非 200。
- **AU-006.F2**(MUST)狀態列顯示人類可讀錯誤 + 日誌記錄(含 URL 與原因);提供「重試」動作。
- **AU-006.F3**(MUST)不支援格式:明確提示「此電台格式暫不支援(見文件)」,不無限重試。[retired; see AU-006.F4]
- **AU-006.F4**(MUST)錯誤之用戶可見文字(日常中文、無技術名詞,UI-008.F1/F2):
  DNS 失敗→「無法連線到電台伺服器」;連線被拒→「電台拒絕連線」;逾時→
  「連線逾時」;TLS/憑證錯誤→「連線安全問題,無法建立安全連線」;404→
  「找不到這個電台」;403→「電台拒絕存取」;其他 HTTP 錯誤→「電台伺服器
  暫時無法使用」;不支援格式→「無法播放這個電台」且不無限重試(承接
  F3 語義);其他→「串流連線失敗」。技術細節(URL、原因、狀態碼)僅
  記錄於日誌(英文)。

### Non-functional requirements

- **AU-006.N1**(MUST)每類錯誤 app 不崩潰。

## Acceptance

- [x] `stream_err` 分類單元測試(4 項)
- [x] 每類錯誤都有對應提示且不崩潰(手動 + 既有錯誤路徑測試)
- [x] 單元:各分類訊息為 F4 定案文字、無技術名詞(`au_006_f4_*`)— AU-006.F4

## Status & gaps

- 已實作(v0.1.0)。TLS 憑證無效電台的預設拒絕行為:見 docs/ARCHITECTURE.md §ICY(M1 決定,現行:拒絕 + 提示)。
- 2026-12-18:F3 退役、F4 落地(ADR-003,使用者要求 UI 不顯示技術名詞)
  — 錯誤提示改日常中文(DNS/TLS/HTTP 等術語移除,技術細節僅進日誌;
  `stream_err::message` + `au_006_f4_messages_are_friendly` 綠);不支援
  格式之「不無限重試」語義由 F4 承接。手動驗收通過(2026-12-18,
  隨 UI-008 使用者確認)。

## Open questions

- 無。

## Related

- Specs: AU-003(重連)、AU-007(循環片段)、UI-008.F1/F2(用戶友善文字)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001、ADR-003(不顯示技術名詞)
- Legacy: SPEC.md v0.2 FR-13