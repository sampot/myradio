---
id: UI-003
title: 電台編輯器(dialog)
domain: ui
status: accepted
impl: done
sources: [SPEC.md v0.2 §6.3(legacy), ADR-001]
---

# UI-003 電台編輯器(dialog)

## Summary

手動新增/編輯電台的表單對話框;欄位與驗證對應 LI-001 的資料規則。從搜尋
入庫路徑(SR-001)不經此對話框。

## Requirements

### Functional requirements

- **UI-003.F1**(MUST)欄位:名稱*、URL*、首頁、Logo URL、標籤、國家、語言(自動從 Radio Browser 帶入者可唯讀顯示)。
- **UI-003.F2**(MUST)驗證:名稱與 URL 必填;URL 格式檢查;重複提示(LI-001.F3)。

### Non-functional requirements

- 無。

## Acceptance

- [x] 手動驗收(v0.1.0:必填/格式/重複提示)

## Status & gaps

- 已實作。

## Open questions

- 無。

## Related

- Specs: LI-001(資料規則)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 §6.3