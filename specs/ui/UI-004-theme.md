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
- **UI-004.F3**(MUST)手動切換明細:設定頁「外觀」提供主題三態
  (跟隨系統/深色/淺色),立即生效並持久化(config `theme` 欄位已存在,
  現僅能改設定檔;本條款補 UI 入口)。
- **UI-004.F4**(SHOULD)強調色:預置色盤(≥4 色)於設定頁選擇,立即生效
  並持久化;施加於 egui visuals 之選取/作用中元素。

### Non-functional requirements

- 無。

## Acceptance

- [x] 手動驗收(v0.1.0:系統深淺切換跟隨)

## Status & gaps

- P0 已實作;F2(P1)未實作 — `impl: done` 僅涵蓋 F1,P1 項目實作時更新本檔。
- 2026-12-17:F2 明細化為 F3(主題三態 UI)/F4(強調色 presets),v0.3.0
  新增條款(proposal),未實作。現況:主題覆寫僅能改 config.json
  (`theme` 欄位 system|dark|light,app.rs 已消費)。

## Open questions

- 無。

## Related

- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 §6.7