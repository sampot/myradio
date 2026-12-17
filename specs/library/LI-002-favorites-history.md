---
id: LI-002
title: 我的最愛與最近收聽
domain: library
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-08(legacy), ADR-001]
---

# LI-002 我的最愛與最近收聽

## Summary

解決快速找回常聽電台的需求:我的最愛標記與「最近收聽」自動記錄(由播放
歷史推導)。播放歷史視覺化為 P1,不在本規格。

## Requirements

### Functional requirements

- **LI-002.F1**(MUST)starred 切換;分頁:`全部 / 我的最愛 / 最近收聽`。
- **LI-002.F2**(MUST)最近收聽自動記錄(前 20 筆,去重、最新在前;由 `play_history` 推導)。
- **LI-002.F3**(MUST)播放時記錄歷史(起訖時間;記錄時機見 AU-001.F3)。

### Non-functional requirements

- 無。

## Acceptance

- [x] `repo` 分頁/歷史單元測試
- [x] 分頁過濾正確;最近收聽隨播放更新(手動,v0.1.0 驗收)

## Status & gaps

- 已實作(v0.1.0)。

## Open questions

- 無。

## Related

- Specs: AU-001(播放記錄時機)、UI-001(分頁)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-08