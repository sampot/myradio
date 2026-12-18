---
id: UI-002
title: 播放列與狀態顯示
domain: ui
status: accepted
impl: done
sources: [SPEC.md v0.2 §6.2/§6.4(legacy), ADR-001]
---

# UI-002 播放列與狀態顯示

## Summary

解決播放狀態的可感知性:播放列(圖示按鈕、音量、marquee 曲目)與五態狀態
指示。狀態來源見 AU-004,曲目來源見 AU-005。

## Requirements

### Functional requirements

- **UI-002.F1**(MUST)播放列:Logo、電台名稱、⏮ ⏯/⏸ ⏭ 圖示按鈕(大點擊區域)、音量滑桿(見 AU-002)、狀態指示。[retired; see UI-002.F4]
- **UI-002.F4**(MUST)播放列新版面(高 ~72px):左段 = 封面
  (UI-007)+ 電台名稱(粗體)+ codec/位元率(次要色);中段 = ⏮ /
  大圓形播放鍵(強調色圓底、大點擊區域)/ ⏭;右段 = 細款式音量滑桿
  (見 AU-002)+ 靜音按鈕。播放中顯示 LIVE 徽章與等化器動畫
  (UI-006.F5);五態指示(F3)維持於電台名稱旁,造型隨新設計但保留
  三態編碼(圖示+文字+顏色)。
- **UI-002.F2**(MUST)「現在播放:Artist - Track Title」marquee 捲動顯示。
- **UI-002.F3**(MUST)狀態五態 triple 編碼(圖示 + 文字 + 顏色,不 only 靠顏色):

| 狀態 | 圖示 | 文字 | 顏色語意 |
|---|---|---|---|
| 停止 | ⏹ | 停止 | 灰 |
| 緩衝中 | ◌(旋轉) | 緩衝中… | 藍 |
| 播放中 | ▶ | 播放中 | 綠 |
| 重連中 | ↻ | 重連中(第 n 次) | 橘 |
| 錯誤 | ⚠ | <錯誤摘要> + [重試] | 紅 |

### Non-functional requirements

- 無。

## Acceptance

- [x] 手動驗收(v0.1.0:五態顯示、marquee、音量滑桿即時生效)

## Status & gaps

- F2/F3 已實作。F4(新版面)已實作(2026-12-18,src/ui/player_bar.rs;
  手動驗收通過);F1 已退役。

## Open questions

- 無。

## Related

- Specs: AU-004(狀態來源)、AU-005(曲目)、AU-002(音量)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 §6.2/§6.4