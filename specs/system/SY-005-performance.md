---
id: SY-005
title: 效能指標
domain: system
status: accepted
impl: done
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
- [x] N3/N4:量測 2026-12-17(M 系列,release build)— idle RSS 100.7 MB
      (< 200 MB);完整播放管線(串流+解碼+輸出)CPU 1.2–1.6%/核心、
      RSS 34–45 MB(< 5%/單核)。工具:`examples/engine_measure`、
      `examples/soak`。註:GUI 播放中全程序量測受限(合成輸入被系統
      攔截),UI 重繪開銷未獨立計入;app idle 實測 0.0% CPU
- [x] N6:手動實測(v0.1.0 驗收,1–3 秒內發聲)

## Status & gaps

- v0.3.0(2026-12-17):N3/N4 量測記錄落地(見 Acceptance);量測工具
  `examples/engine_measure`(引擎播放)與 `examples/soak`(HLS 管線+RSS
  取樣)保留為長期回歸工具。缺口:GUI 全程序播放中 CPU 未獨立量測
  (環境限制),以音訊管線+idle 數據雙錨定。

## Open questions

- 無。

## Related

- Specs: SR-001.N1、SR-002.N1、AU-004.N1
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 NFR-01