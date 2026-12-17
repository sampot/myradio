---
id: AU-004
title: 緩衝與狀態顯示
domain: audio
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-05(legacy), ADR-001]
---

# AU-004 緩衝與狀態顯示

## Summary

解決播放起始延遲與狀態可感知性:目標緩衝 5–10 秒、未滿不發聲;播放狀態以
圖示+文字+顏色 triple 編碼顯示(不 only 靠顏色)。狀態列視覺規格見 UI-002。

## Requirements

### Functional requirements

- **AU-004.F1**(MUST)目標緩衝 5–10 秒音訊(可設定,`buffer_target_secs`);緩衝未滿時先不發聲。
- **AU-004.F2**(MUST)狀態五態:`停止 / 緩衝中 / 播放中 / 重連中 / 錯誤`,圖示 + 文字 + 顏色 triple 編碼。
- **AU-004.F3**(MUST)buffer 高水位(>30s)丟棄最舊資料;低水位進入「緩衝中」(細節見 docs/ARCHITECTURE.md)。

### Non-functional requirements

- **AU-004.N1**(MUST)啟動播放 1–3 秒內發聲(緩衝目標內;總量指標見 SY-005)。

## Acceptance

- [x] `buffer` 單元測試(高/低水位,3 項)
- [x] 各狀態正確顯示(手動,v0.1.0 驗收)

## Status & gaps

- 已實作(v0.1.0)。

## Open questions

- 無。

## Related

- Specs: UI-002(五態視覺)、SY-005(效能指標)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-05