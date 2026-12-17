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
- **AU-006.F3**(MUST)不支援格式:明確提示「此電台格式暫不支援(見文件)」,不無限重試。

### Non-functional requirements

- **AU-006.N1**(MUST)每類錯誤 app 不崩潰。

## Acceptance

- [x] `stream_err` 分類單元測試(4 項)
- [x] 每類錯誤都有對應提示且不崩潰(手動 + 既有錯誤路徑測試)

## Status & gaps

- 已實作(v0.1.0)。TLS 憑證無效電台的預設拒絕行為:見 docs/ARCHITECTURE.md §ICY(M1 決定,現行:拒絕 + 提示)。

## Open questions

- 無。

## Related

- Specs: AU-003(重連)、AU-007(循環片段)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-13