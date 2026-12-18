---
id: AU-005
title: ICY 中繼資料
domain: audio
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-06(legacy), ADR-001]
---

# AU-005 ICY 中繼資料

## Summary

解決「現在播放的曲目」顯示:從 Shoutcast/Icecast 串流交錯注入的 metadata
區塊解析 `StreamTitle`。無 ICY 的電台正常降級(僅顯示電台名,不報錯)。
剝離器位元組規則等實測細節見 docs/ARCHITECTURE.md 與 docs/M0-RESULTS.md。

## Requirements

### Functional requirements

- **AU-005.F1**(MUST)播放時請求串流帶 `Icy-MetaData: 1`;回應含 `ICY-Meta-Interval` 時,解析交錯注入的 metadata 區塊,取出 `StreamTitle` 並發 `Event::Metadata`。
- **AU-005.F2**(MUST)顯示格式:有曲目時「Station name — Track title」;無曲目時顯示電台名(+codec/bitrate,若已知)。[retired; see AU-005.F6]
- **AU-005.F3**(SHOULD)過長文字以 marquee 捲動顯示。
- **AU-005.F4**(MUST)無 ICY metadata 的電台:正常播放,僅顯示電台名(不報錯)。
- **AU-005.F5**(MUST)metadata 標題可含未跳脫單引號:以「引號後緊隨 `;` 或結尾」為閉合條件(M0 實測)。
- **AU-005.F6**(MUST)顯示格式:有曲目時「Station name — Track title」;無曲目時僅顯示電台名 — **不顯示 codec/bitrate**(UI-008.F1;取代 F2 之降級顯示)。

### Non-functional requirements

- 無。

## Acceptance

- [x] `icy` 解析單元測試(6 項,含單引號閉合、16-byte 單位)
- [x] 支援 ICY 的電台可看到曲目名稱(手動,M0/M1 實測)
- [x] 不支援的電台不受影響(手動)
- [x] 單元:無曲目時僅顯示電台名、無 codec/bitrate(`au_005_f6_*`)— AU-005.F6

## Status & gaps

- 已實作(v0.1.0;M0 spike 已驗證 16-byte 單位與 h2 降級)。
- 2026-12-18:F2 退役、F6 落地(ADR-003,使用者要求 UI 不顯示技術名詞)
  — 無曲目時僅顯示電台名(`player_titles_of`/`now_playing_text_of`);
  手動驗收通過(2026-12-18,隨 UI-002.F6 使用者確認)。

## Open questions

- 無。

## Related

- Specs: UI-002(播放列顯示)、UI-008.F1(用戶友善文字)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001、ADR-003(不顯示技術名詞)
- Legacy: SPEC.md v0.2 FR-06;技術細節:docs/ARCHITECTURE.md §ICY、docs/M0-RESULTS.md