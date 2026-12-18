---
id: AU-007
title: 循環片段偵測與自癒
domain: audio
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-14(legacy), ADR-001]
---

# AU-007 循環片段偵測與自癒

## Summary

解決「上游來源失效但 HTTP 層完全正常」的失敗模式 — Radio Browser 條目實測
對 ICRT 提供 11.2 秒宣傳循環片段(teaser loop),播放端看似一切正常。偵測
於解碼路徑統計編碼框雜湊重複率;自癒優先查本地鏡像資料庫(離線可用)。

## Requirements

### Functional requirements

- **AU-007.F1**(MUST)偵測:解碼路徑統計編碼框雜湊(FNV-1a)重複率;≥1024 框且重複率 ≥60% → 疑似循環片段。每 session 回報一次(`Event::StreamSuspectLoop`),非終止性、不中斷播放。
- **AU-007.F2**(MUST)自癒:具 Radio Browser uuid 的電台 → 背景搜尋同名條目(v0.2.0:先查本地鏡像資料庫 SR-002,離線可用;本地無候選才降級遠端 SR-001;排除自身 uuid、當前播放 URL、無 resolved URL),自動切換至 clickcount 最高者並寫回資料庫。
- **AU-007.F3**(MUST)每電台每次執行上限一次自動切換(防「全部來源都壞」時抖動)。
- **AU-007.F4**(SHOULD)狀態列顯示結果(已切換至替代來源/找不到替代來源/非 Radio Browser 來源無法自動處理)。

### Non-functional requirements

- **AU-007.N1**(MUST)正常直播電台永不誤報(閾值 1024 框/60% 即為此設)。

## Acceptance

- [x] `loopcheck` 單元測試(6 項)
- [x] 端對端迴歸測試(ignored):真實 teaser URL 實測 14 秒偵測成功
- [x] 真實失效條目約 1 分鐘內偵測並自動切換(v0.1.1 手動實測 ICRT)

## Status & gaps

- 已實作(v0.1.1);v0.2.0 起自癒先查本地鏡像(SR-002)。
- 2026-12-17:F2 候選過濾移除 HLS 排除(v0.3.0 AU-008.F6,proposal);
  程式碼於 HLS 可播後隨 AU-008 實作生效(`app.rs` 自愈候選 filter)。
- 2026-12-18:UI-008.F1(ADR-003)— 自愈提示文字「請手動確認串流 URL」
  改「請手動確認電台網址」(「URL」屬技術名詞);F4 之狀態語義不變。

## Open questions

- 無。

## Related

- Specs: SR-001/SR-002(替代來源搜尋)、AU-006(錯誤分類)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-14