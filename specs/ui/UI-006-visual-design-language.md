---
id: UI-006
title: 視覺設計語言
domain: ui
status: accepted
impl: todo
sources: [UI-001 Summary(自繪設計語言原意), 使用者美化發想(參考 Spotify)]
---

# UI-006 視覺設計語言

## Summary

將 UI 從 egui 預設控件提升為自繪設計語言(Spotify 風格深色调):統一
設計令牌(深/淺兩套 palette、圓角、間距)、清單列卡片化、導航選取態與
動效原則。深淺色跟隨系統機制沿用 UI-004.F1;強調色沿用 UI-004.F4 的
preset 機制,本檔不改其語意。播放器封面本身見 UI-007。

## Requirements

### Functional requirements

- **UI-006.F1**(MUST)設計令牌:深色调 palette 對齊 Spotify 式暗色
  (背景 #121212、浮起層 #181818、卡片 #282828、hover #2A2A2A、次要
  文字 #B3B3B3),浅色调為對應清爽版;套用於主視窗、播放列、搜尋
  面板、設定頁與所有對話框,取代散落的硬編碼色彩。
- **UI-006.F2**(MUST)電台清單列卡片化:圓角列、hover 變底色、
  播放中列左緣強調色豎條、codec/位元率以 pill badge 呈現(取代
  `[MP3·128k]` 文字)。
- **UI-006.F3**(MUST)導航選取態:左側強調色豎條 + 高亮底色 +
  粗體標籤(用於 UI-001.F7 側邊欄)。
- **UI-006.F4**(SHOULD)空狀態:置中圖示 + 放大主文案 + 次要說明
  (取代現在單行弱色文字)。
- **UI-006.F5**(SHOULD)動效:播放中等化器動畫(≤4 根竖條、以幀
  時間驅動、僅播放/緩衝中運行);★ 收藏於列 hover 時顯現、切換有
  過渡;hover 底色過渡。
- **UI-006.F6**(MUST)未選擇強調色(config `accent_color` 為空)時,
  預設強調色為 Spotify 綠 #1DB954(深/淺色調性共用);使用者已選
  preset 時照 UI-004.F4 語意覆寫。

### Non-functional requirements

- **UI-006.N1**(MUST)動效不劣化 SY-005.N4(播放中 CPU < 5%):非
  播放狀態不因動畫產生持續重繪;播放中動畫重繪率 ≤ 30fps。

## Acceptance

- [ ] 單元:深/淺兩套 palette 齊備且相異;令牌查詢純函數
      (`ui_006_f1_*`)
- [ ] 單元:非播放狀態無動畫重繪路徑(`ui_006_n1_*`)
- [ ] 手動驗收:深/淺色 × 主清單/播放列/搜尋面板/設定頁/對話框外觀
      一致;hover/選取/播放中三態可辨識;清單列 pill badge 與左豎條
      呈現;未選強調色時顯示 spotify 綠(F6)

## Status & gaps

- Not implemented yet.

## Open questions

- 無(Q1 定案:預設強調色 spotify 綠,已入 F6;Q2 字型路徑為實作層
  事項 — 實作時確認 egui 預設字型 CJK 渲染,必要時內嵌 Noto Sans TC,
  不构成需求變更,非阻塞)。

## Related

- Specs: UI-001(F7 側邊欄)、UI-002(F4 播放列)、UI-004(深淺色與強調色
  機制)、UI-007(封面)、SY-005.N4(CPU 上限)
- Charter: AGENTS.md Hard constraints(UI 字串繁體中文;UI 字體/CJK)
- ADRs: ADR-001