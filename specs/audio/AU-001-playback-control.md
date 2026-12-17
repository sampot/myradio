---
id: AU-001
title: 播放控制與暫停語義
domain: audio
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-02(legacy), ADR-001]
---

# AU-001 播放控制與暫停語義

## Summary

解決使用者對單一電台的播放控制:播放/暫停/停止與上/下一台。暫停採 MVP 語義
(斷線丟棄緩衝,resume 接回 live),明確不做 time-shift(列 P2)。換台時
必須完全終止舊串流,不得殘留聲音。

## Requirements

### Functional requirements

- **AU-001.F1**(MUST)播放/暫停/停止單一電台;上一台/下一台依目前清單順序切換。
- **AU-001.F2**(MUST)暫停語義:中斷串流連線並丟棄緩衝;繼續播放 = 重新連線,接回最新直播位置(無 time-shift)。
- **AU-001.F3**(MUST)收聽時自動記錄播放歷史(起訖時間;細節見 LI-002)。
- **AU-001.F4**(MUST)切換電台終止舊串流與緩衝,無殘留聲音。

### Non-functional requirements

- 無(整體效能指標見 SY-005)。

## Acceptance

- [x] 切換電台無殘留聲音(單元測試 + 手動)
- [x] 暫停後 resume 接到 live 音訊(手動,v0.1.0 驗收)
- [x] 歷史正確入庫(`library` 測試 + 手動)

## Status & gaps

- 已實作(v0.1.0)。Windows/Linux 手動抽驗隨 SY-008 發布流程。

## Open questions

- 無。

## Related

- Specs: LI-002(歷史記錄)、AU-003(重連)、UI-002(播放列)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-02