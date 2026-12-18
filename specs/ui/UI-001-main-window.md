---
id: UI-001
title: 主視窗與電台清單
domain: ui
status: accepted
impl: done
sources: [SPEC.md v0.2 §6.1/§6.2(legacy), ADR-001]
---

# UI-001 主視窗與電台清單

## Summary

解決主視窗的資訊架構:選單列、分頁清單(全部/我的最愛/最近收聽/搜尋結果)、
右鍵選單、搜尋面板與其資料庫狀態列。自繪設計語言(參考 Spotify/ncspot 風格),
非 OS 原生控件。

## Requirements

### Functional requirements

- **UI-001.F1**(MUST)預設 900×600,可縮放,最小 720×480;大小/位置持久化(見 SY-003)。
  小型面板模式不受本條最小尺寸限制(2026-12-18 修訂;見 UI-009.F1)。
- **UI-001.F2**(MUST)分頁:`全部 / 我的最愛 / 最近收聽 / 搜尋結果`(LI-002、SR-001)。[retired; see UI-001.F7]
- **UI-001.F7**(MUST)左側導航邊欄取代分頁列:`全部 / 我的最愛 /
  最近收聽` 三項單選,選取語意同舊 F2(資料來源 LI-002);選取態外觀
  見 UI-006.F3。搜尋結果維持獨立視窗(F4),不佔用導航。邊欄固定寬
  (~200px),於最小視窗 720×480(F1)下仍完整顯示。
- **UI-001.F3**(MUST)清單互動:單擊選取、雙擊播放;右鍵選單(播放/我的最愛/編輯/複製 URL/刪除)。
- **UI-001.F4**(MUST)搜尋:輸入框 debounce 300ms;結果列帶「RB」來源 badge;入庫後自動切回「全部」並高亮新項目。
- **UI-001.F5**(MUST)搜尋面板底部資料庫狀態列(v0.2.0):同步日期/筆數、同步/匯入進度(已下載/已匯入 N 筆)、「立即下載/更新」按鈕;本地庫未就緒時標示「搜尋暫用遠端」。
- **UI-001.F6**(MUST)選單列:File(新增電台…/結束)、說明(關於,含 radio-browser.info 致謝)。

### Non-functional requirements

- 無(UI 更新流暢度指標見 SY-005)。

## Acceptance

- [x] 手動驗收(v0.1.0:分頁/右鍵選單/入庫高亮);v0.2.0:狀態列四態(同步中/匯入中/錯誤/閒置)冒煙實測

## Status & gaps

- F1/F3–F6 已實作。F7(側邊導航)已實作(2026-12-18,src/ui/nav.rs;
  手動驗收通過);清單列卡片化見 UI-006.F2。
- 2026-12-18:F1 交叉引用修訂(UI-009)— 小型面板模式下最小 720×480
  不適用;完整 UI 模式語義不變。

## Open questions

- 無。

## Related

- Specs: LI-001/LI-002、SR-001、UI-002
- Charter: AGENTS.md Hard constraints(UI 字串繁體中文)
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 §6.1/§6.2