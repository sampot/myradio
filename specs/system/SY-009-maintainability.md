---
id: SY-009
title: 可維護性
domain: system
status: accepted
impl: done
sources: [SPEC.md v0.2 NFR-05(legacy), ADR-001]
---

# SY-009 可維護性

## Summary

模組分層、結構化日誌與測試.coverage 的底線要求;技術棧與模組職責見
docs/ARCHITECTURE.md。

## Requirements

### Non-functional requirements

- **SY-009.N1**(MUST)模組化:ui / audio / library / search / 系統整合 分層(見 docs/ARCHITECTURE.md §模組職責)。
- **SY-009.N2**(MUST)結構化日誌:`tracing`,輸出至終端機 + 滾動日誌檔(設於使用者資料目錄)。
- **SY-009.N3**(MUST)單元測試涵蓋:library CRUD、Radio Browser 解析、本地搜尋/同步/seed、ICY metadata 解析、重連退避狀態機。

### Functional requirements

- 無(本檔僅 NFR)。

## Acceptance

- [x] N2:日誌檔滾動(tracing-appender)
- [x] N3:`cargo test` 82 項全綠(含上述各域)

## Status & gaps

- 已實作。

## Open questions

- 無。

## Related

- Charter: AGENTS.md Hard constraints(commit 前 test+clippy 全綠)
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 NFR-05