---
id: SY-001
title: 系統匣
domain: system
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-09(legacy), ADR-001]
---

# SY-001 系統匣

## Summary

背景播放的常駐入口:圖示隨播放狀態切換、quick-control 選單、關閉視窗
最小化到系統匣(可改直接結束)。

## Requirements

### Functional requirements

- **SY-001.F1**(MUST)圖示依狀態切換(播放中/暫停/停止)。
- **SY-001.F2**(MUST)選單:現在播放 `<station> — <track>`(disabled)、▶ 播放/⏸ 暫停(toggle)、⏮ 上一台/⏭ 下一台、顯示/隱藏視窗、結束。
- **SY-001.F3**(MUST)關閉視窗 = 最小化到系統匣(設定可改為直接結束,見 SY-004)。

### Non-functional requirements

- **SY-001.N1**(MUST)最小化後播放不中斷。

## Acceptance

- [x] 三平台 tray 圖示與選單正常(macOS 手動必驗;Win/Linux 隨發布流程抽驗)
- [x] 最小化後播放不中斷(手動)

## Status & gaps

- 已實作(v0.1.0);Windows/Linux 手動抽驗待發布流程覆蓋。

## Open questions

- 無。

## Related

- Specs: AU-001(播放控制)、SY-004(關閉行為設定)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-09