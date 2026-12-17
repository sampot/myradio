---
id: SY-006
title: 可靠性
domain: system
status: accepted
impl: partial
sources: [SPEC.md v0.2 NFR-02(legacy), ADR-001]
---

# SY-006 可靠性

## Summary

長時間播放的穩定性與執行緒隔離:串流卡死/當機不影響 UI;所有網路操作有
逾時。

## Requirements

### Non-functional requirements

- **SY-006.N1**(SHOULD)連續播放 24 小時無崩潰、無記憶體洩漏(音訊執行緒與緩衝區有明確生命週期)。
- **SY-006.N2**(MUST)音訊執行緒與 UI 執行緒完全隔離:串流卡死/當機不影響 UI responsiveness。
- **SY-006.N3**(MUST)所有網路操作有逾時:連線 10s、讀取 30s 無資料視為斷線。

### Functional requirements

- 無(本檔僅 NFR)。

## Acceptance

- [x] N2:架構測試(音訊執行緒獨立、僅經 channel 通訊)+ 手動(串流中斷 UI 不凍結)
- [x] N3:程式碼路徑(串流/同步 client 均設 connect/read timeout)
- [ ] N1:24 小時連續播放 — 待長期測試(另見 DoD 之 1 小時門檻,已達)

## Status & gaps

- `impl: partial`:N1(24h)未做正式長期測試。

## Open questions

- 無。

## Related

- Specs: AU-003(重連)、AU-004(緩衝)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 NFR-02