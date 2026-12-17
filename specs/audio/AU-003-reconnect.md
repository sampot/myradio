---
id: AU-003
title: 串流重連
domain: audio
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-04(legacy), ADR-001]
---

# AU-003 串流重連

## Summary

解決網路瞬斷/串流結束導致的播放中斷:以指數退避持續重試,且 UI 不凍結、
使用者操作可取消。不含播放錯誤的分類提示(見 AU-006)。

## Requirements

### Functional requirements

- **AU-003.F1**(MUST)連線中斷/串流結束時,以指數退避重試:1s → 2s → 4s → 8s → 16s → 30s(上限),持續重試。
- **AU-003.F2**(MUST)狀態列顯示「重連中(第 n 次)」。
- **AU-003.F3**(MUST)使用者任何操作(換台/停止)即取消重連。
- **AU-003.F4**(MUST)重連成功後清空緩衝重新緩衝(見 AU-004、docs/ARCHITECTURE.md §ICY 流程)。

### Non-functional requirements

- **AU-003.N1**(MUST)重連期間 UI 不凍結(重連狀態機在音訊執行緒,UI 僅收事件)。

## Acceptance

- [x] `reconnect` 退避狀態機單元測試(3 項)
- [x] 拔除網路再恢復,播放自動繼續(手動,v0.1.0 驗收)
- [x] 重連期間 UI 不凍結(手動)

## Status & gaps

- 已實作(v0.1.0)。

## Open questions

- 無。

## Related

- Specs: AU-004(狀態顯示)、AU-006(錯誤分類)、UI-002
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-04