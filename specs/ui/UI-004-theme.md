---
id: UI-004
title: 主題
domain: ui
status: accepted
impl: done
sources: [SPEC.md v0.2 §6.7(legacy), ADR-001]
---

# UI-004 主題

## Summary

深淺色調性:P0 跟隨系統;手動切換與自訂強調色為 P1(未實作)。

## Requirements

### Functional requirements

- **UI-004.F1**(MUST)P0:跟隨系統深/淺(egui `Visuals::dark()` / `light()`)。
- **UI-004.F2**(SHOULD,P1)手動切換、自訂強調色。

### Non-functional requirements

- 無。

## Acceptance

- [x] 手動驗收(v0.1.0:系統深淺切換跟隨)

## Status & gaps

- P0 已實作;F2(P1)未實作 — `impl: done` 僅涵蓋 F1,P1 項目實作時更新本檔。

## Open questions

- 無。

## Related

- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 §6.7