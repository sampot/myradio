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

深淺色調性:跟隨系統(P0)、手動切換與強調色 presets(v0.3.0)。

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
- [x] 主題三態 UI(跟隨系統/深色/淺色)立即生效並持久化(v0.3.0 手動驗收)
- [x] 強調色 presets(6 色)選擇、立即生效並持久化(v0.3.0 手動驗收)

## Status & gaps

- 已實作。v0.1.0:F1(跟隨系統);v0.3.0(T8):F3(設定頁主題三態)、
  F4(強調色 6 色預置色盤 + 預設,施加於 selection/active/open;
  config `accent_color`,未知 key 清空;每幀補回防 visuals 重建)。
- F4 施加點限 selection/active/open 背景;細部 widget 色彩(如滑桿)
  未覆寫 — 維持 egui 預設,必要時再擴。
- 2026-12-18:空/未知 accent key 的回落語意由「egui 預設」變更為
  「spotify 綠 #1DB954」(UI-006.F6);施加點已擴為全套設計令牌
  (UI-006.F1 apply_tokens)。

## Open questions

- 無。

## Related

- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 §6.7