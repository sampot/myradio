---
id: AU-002
title: 音量控制
domain: audio
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-03(legacy), ADR-001]
---

# AU-002 音量控制

## Summary

解決使用者 adjusts 音量與靜音的需求;音量以增益套用於解碼後 PCM,並跨
重啟持久化。不含等化器(P2)。

## Requirements

### Functional requirements

- **AU-002.F1**(MUST)0–100% 音量滑桿 + 靜音切換;音量以增益套用於解碼後
  PCM(f32)。
- **AU-002.F2**(MUST)最後音量與靜音狀態持久化(見 SY-003/SY-004)。

### Non-functional requirements

- **AU-002.N1**(MUST)調整即時生效(下一個音訊區塊即反映)。

## Acceptance

- [x] 調整即時生效(手動,v0.1.0 驗收)
- [x] 重啟後保留(單元測試 `config`/`engine` + 手動)

## Status & gaps

- 已實作(v0.1.0)。

## Open questions

- 無。

## Related

- Specs: SY-003(持久化)、UI-002(音量滑桿)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-03