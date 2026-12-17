---
id: LI-001
title: 電台庫管理
domain: library
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-01(legacy), ADR-001]
---

# LI-001 電台庫管理

## Summary

解決使用者自建電台庫的需求:手動新增/編輯/刪除、從搜尋結果入庫、排序。
URL 重複由資料庫 UNIQUE 約束把關。編輯器對話框的欄位與驗證規格見 UI-003。

## Requirements

### Functional requirements

- **LI-001.F1**(MUST)欄位:名稱(必填)、串流 URL(必填)、首頁、Logo URL、標籤、國家、語言、codec、bitrate。
- **LI-001.F2**(MUST)手動新增、從搜尋結果入庫(SR-001)、右鍵選單編輯/刪除/複製 URL。
- **LI-001.F3**(MUST)URL 重複偵測:資料庫 UNIQUE 約束;新增時提示。
- **LI-001.F4**(SHOULD)拖曳排序(`sort_order`);我的最愛分頁內同樣可排序。
- **LI-001.F5**(MUST)以 `stationuuid`/`rb_uuid` 去重(已入庫則提示;手動新增為 NULL)。

### Non-functional requirements

- 無(schema 見 docs/ARCHITECTURE.md §資料庫 Schema)。

## Acceptance

- [x] `repo` CRUD 單元測試(6 項)
- [x] 完整 CRUD;重複 URL 被擋;重啟後資料保留(手動,v0.1.0 驗收)

## Status & gaps

- 已實作(v0.1.0)。
- 2026-12-17:LI-003.F3(v0.3.0)已將 F3/F5 之去重鍵放寬為
  「正規化 URL」(大小寫/預設埠/尾斜線差異),原始 url 欄位保留供播放;
  已實作(schema v2 + repo 正規化去重),見 LI-003。

## Open questions

- 無。

## Related

- Specs: LI-002、SR-001(入庫來源)、UI-003(編輯器)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-01