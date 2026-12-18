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

- **UI-003.F1**(MUST)欄位:名稱*、串流網址*、首頁、圖片網址、標籤、國家、語言(自動從 Radio Browser 帶入者可唯讀顯示)。2026-12-18 修訂:標籤與輸入提示使用日常語言(UI-008.F1/F3;「URL」→「串流網址」、「Logo URL」→「圖片網址」);編輯器不顯示格式支援注意事項(舊「MVP 支援 ICY MP3/AAC…」文字移除 — 與 AU-008.F6/AU-009 現況矛盾,且屬技術名詞)。
- **UI-003.F2**(MUST)驗證:名稱與 URL 必填;URL 格式檢查;重複提示(LI-001.F3)。

### Non-functional requirements

- 無。

## Acceptance

- [x] 手動驗收(v0.1.0:必填/格式/重複提示)
- [x] 手動驗收:標籤為「串流網址」等日常語言、無格式支援注意事項 — UI-003.F1(UI-008.F3)(2026-12-18 使用者確認通過)

## Status & gaps

- 已實作。
- 2026-12-18:F1 修訂落地(UI-008.F1/F3,ADR-003)— 標籤日常化
  (「URL」→「串流網址」);移除過時格式注意事項文字(與 AU-008.F6/
  AU-009 現況矛盾)。手動驗收通過(2026-12-18,使用者確認)。

## Open questions

- 無。

## Related

- Specs: LI-001(資料規則)、UI-008(用戶友善文字)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001、ADR-003(不顯示技術名詞)
- Legacy: SPEC.md v0.2 §6.3