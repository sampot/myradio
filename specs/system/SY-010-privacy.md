---
id: SY-010
title: 隱私與網路紀律
domain: system
status: accepted
impl: done
sources: [SPEC.md v0.2 NFR-06(legacy), ADR-001]
---

# SY-010 隱私與網路紀律

## Summary

無帳號、無遙測、隱私優先:網路請求嚴格限於三類;Radio Browser 僅目錄
同步時連線(v0.2.0 起播放不回報 clickcount、搜尋查本地)。

## Requirements

### Non-functional requirements

- **SY-010.N1**(MUST)無遙測、無當機回報(除非使用者主動)。
- **SY-010.N2**(MUST)網路請求僅限:(1) 使用者選擇的電台串流;(2) Radio Browser **目錄同步**(使用者觸發或自動週期,一次性批量;搜尋不連網、播放不回報 clickcount);(3) favicon/Logo 圖片下載(可離線快取)。
- **SY-010.N3**(MUST)Radio Browser 請求帶識別 User-Agent(如 `MyRadio/<version> (pure-rust desktop radio player)`)。

### Functional requirements

- 無(本檔僅 NFR)。

## Acceptance

- [x] N2:程式碼路徑 — 除 `search/sync.rs`(批量同步)與降級搜尋路徑外,無任何 Radio Browser 連線(grep 驗證);clickcount 回報已移除
- [x] N3:client UA 標頭(單元測試)

## Status & gaps

- 已實作(v0.2.0)。

## Open questions

- 無。

## Related

- Specs: SR-001(搜尋不連網)、SR-002(同步紀律)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 NFR-06