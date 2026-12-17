---
id: UI-007
title: 電台封面
domain: ui
status: accepted
impl: partial
sources: [LI-001(favicon 欄位既有), SR-002(鏡像含 favicon), SY-010.N2(3)(網路紀律已允許)]
---

# UI-007 電台封面

## Summary

為每個電台顯示封面圖(favicon):清單列與播放列各一處。favicon URL
已存在電台庫與 RB 本地鏡像的 schema 中;本檔新增「背景下載 → 磁碟
快取 → 解碼顯示」與無圖時自動生成字母頭像的 fallback。網路紀律依據
SY-010.N2(3)(favicon/Logo 圖片下載、可離線快取),不構成新連線類別。

## Requirements

### Functional requirements

- **UI-007.F1**(MUST)電台清單列與播放列顯示封面(清單列約 40px;
  播放列 larger,約 48–56px),圓角裁切。
- **UI-007.F2**(MUST)電台有 favicon URL 時:背景下載 → 解碼 →
  磁碟快取(資料目錄下快取子目錄、以 URL hash 命名);其後顯示優先
  使用快取,不重複下載。
- **UI-007.F3**(MUST)無 favicon URL、或下載/解碼失敗 → 自動生成
  頭像:以電台名稱 hash 導出底色 + 名稱首字;全程無網路請求。
- **UI-007.F4**(MUST)下載與解碼於背景執行,不阻塞 UI 互動、啟動
  與播放起始(不劣化 SY-005.N1/N6)。

### Non-functional requirements

- **UI-007.N1**(MUST)磁碟快取總量上限 50 MB(以最近使用時間 LRU
  淘汰);行程內 texture 快取 LRU ≤ 200 張。
- **UI-007.N2**(SHOULD)單次下載逾時 ≤ 10 秒;逾時即視為失敗,改走
  F3 fallback,不呈現錯誤給使用者。

## Acceptance

- [x] 單元:無 favicon/失敗路徑 → 字母頭像的純函式(hash → 底色、
      首字)`ui_007_f3_*` — `ui_007_f3_avatar_style_deterministic`
- [x] 單元:磁碟快取 LRU 淘汰與上限判定 `ui_007_n1_*` —
      `ui_007_n1_evict_plan_lru`、`ui_007_n1_texture_lru_cap`
- [ ] 手動驗收:入庫有 favicon 的電台後封面顯示、重啟後走快取;
      離線時既有快取仍顯示;無 favicon 電台顯示字母頭像

## Status & gaps

- 實作完成(2026-12-18,plans/ui-refresh.md T4):F1–F4、N1–N2 全數
  落地(src/ui/covers.rs;清單列+播放列顯示;圓角裁切於解碼像素層
  實作)。測試另有 `ui_007_f2_cache_key_stable`、
  `ui_007_n2_decode_png_ok_garbage_none`。
- 缺口:手動驗收(實際favicon下載/離線快取)待跑;SVG favicon 不解
  碼(image crate 無 svg feature)→ 走 fallback,符合 N2 語意。

## Open questions

- 無(快取上限 50 MB / 200 張為初始值,如需調整走修訂)。

## Related

- Specs: UI-006(封面在卡片/播放列的外觀)、SY-010.N2(3)(下載授權)、
  SY-005.N1/N6(不阻塞)、LI-001/SR-002(favicon 欄位來源)
- Charter: AGENTS.md Hard constraints(網路紀律見 SY-010,已涵蓋)
- ADRs: ADR-001