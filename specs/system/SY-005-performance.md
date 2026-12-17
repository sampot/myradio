---
id: SY-005
title: 效能指標
domain: system
status: accepted
impl: partial
sources: [SPEC.md v0.2 NFR-01(legacy), ADR-001]
---

# SY-005 效能指標

## Summary

橫切非功能需求:啟動、搜尋、記憶體、CPU、UI 更新、播放起始延遲的量化
目標。各指標量測方式見 Acceptance;分項規格散見 AU-002(即時音量)、
AU-004(緩衝)、SR-001(搜尋延遲)、SR-002(匯入不阻塞)。

## Requirements

### Non-functional requirements

- **SY-005.N1**(MUST)冷啟動 < 2 秒(至視窗可操作);初始資料庫匯入於背景執行緒,不阻塞啟動(實測 2 萬筆 ≈ 67ms)。
- **SY-005.N2**(MUST)搜尋回應(本地庫)< 100ms(≈7 萬筆 LIKE 掃描;實測毫秒級)。
- **SY-005.N3**(MUST)記憶體(idle)< 200 MB。
- **SY-005.N4**(MUST)CPU(播放中、無操作)< 5%(單核)。
- **SY-005.N5**(SHOULD)UI 更新流暢(egui 立即模式,目標 60fps)。
- **SY-005.N6**(MUST)播放起始延遲 < 3 秒(自按下播放至發聲,緩衝目標內)。

### Functional requirements

- 無(本檔僅 NFR)。

## Acceptance

- [x] N1/N2:冒煙實測(啟動至可操作 <2s;本地搜尋毫秒級)
- [ ] N3/N4:Activity Monitor / 取樣量測(idle 記憶體、播放中 CPU)— 待正式量測記錄
- [x] N6:手動實測(v0.1.0 驗收,1–3 秒內發聲)

## Status & gaps

- `impl: partial`:N3/N4 尚未有量測記錄(目標值未變,缺驗證證據)。

## Open questions

- 無。

## Related

- Specs: SR-001.N1、SR-002.N1、AU-004.N1
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 NFR-01