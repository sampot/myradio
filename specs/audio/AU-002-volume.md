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

解決使用者調整音量與靜音的需求;音量以增益套用於輸出端 PCM(每個輸出
區塊讀取最新增益),並跨重啟持久化。不含等化器(P2)。

## Requirements

### Functional requirements

- **AU-002.F1**(MUST)0–100% 音量滑桿 + 靜音切換;音量以增益套用於輸出端
  PCM(f32),緩衝區儲存未加權的原始取樣。
- **AU-002.F2**(MUST)最後音量與靜音狀態持久化(見 SY-003/SY-004)。

### Non-functional requirements

- **AU-002.N1**(MUST)調整即時生效:音量/靜音變更後,緩衝中與後續音訊皆
  以最新增益輸出;audible 變化於一個輸出區塊內(≤100 ms)發生,與緩衝
  水位無關。

## Acceptance

- [x] 調整即時生效(手動,v0.1.0 驗收;當時的實作未達 N1 修訂後的標準,見 Status & gaps)
- [x] 重啟後保留(單元測試 `config`/`engine` + 手動)
- [x] 輸出端增益單元測試 `au_002_n1_output_gain_applied_per_callback`:預填
      緩衝 → 靜音/降音量 → 下個輸出區塊即反映(與緩衝水位無關)
- [x] 手動:播放中拖曳音量滑桿/點靜音立即 audible(2026-12-17 使用者
      實機驗收通過;輸出端增益與串流類型無關,ICY/HLS 同一 callback 路徑)

## Status & gaps

- 已實作(v0.1.0)。
- 2026-12-17 修正(使用者回報「靜音與音量滑桿沒有作用」):增益原於解碼端
  套用,已緩衝取樣(ICY ~2–3 s;HLS 因 AU-008.F3 高水位節流可常駐 ~20 s)
  以舊增益播放,調整延遲生效、感受上失效。修正:增益套用移至輸出端
  (cpal callback)——緩衝區存原始取樣,每個輸出區塊讀取最新增益,
  ≤100 ms 內生效。F1 的「解碼後 PCM」修訂為「輸出端 PCM」;N1 釐清為
  與緩衝水位無關、可量測(≤100 ms)。計畫:`plans/output-gain.md`。
- 2026-12-17 使用者實機驗收通過(調整立即生效)。

## Open questions

- 無。

## Related

- Specs: SY-003(持久化)、UI-002(音量滑桿)、AU-008(HLS 高水位節流 —
  緩衝延遲最嚴重的情境)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-03