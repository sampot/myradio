---
id: LI-003
title: 電台清單匯入/匯出與去重強化
domain: library
status: accepted
impl: todo
sources: [v0.3.0 產品規劃(2026-12-17), ADR-001]
---

# LI-003 電台清單匯入/匯出與去重強化

## Summary

解決兩個庫管理痛點:(1) 電台庫無法備份/遷移 → JSON 匯出匯入;(2) 去重
只看原始 URL 精確比對,大小寫/預設埠/尾斜線差異即漏判 → 以「正規化 URL」
作為去重鍵,手動新增、搜尋入庫、匯入三條路徑統一適用。

## Requirements

### Functional requirements

- **LI-003.F1**(MUST)匯出:設定頁/選單動作「匯出清單…」→ 檔案保存對話框
  → 全部電台寫入 JSON(schema:version、exported_at、stations[];欄位:name、
  url、homepage、favicon、tags、country、countrycode、language、codec、
  bitrate、is_favorite、sort_order、play_count、last_played_at、rb_uuid)。
  不含內部 id 與時間戳欄位(created_at/updated_at)。
- **LI-003.F2**(MUST)匯入:「匯入清單…」→ 檔案開啟對話框 → 衝突策略
  選擇(**跳過重複**(預設)/ **覆蓋既有**)→ 逐筆驗證(name、url 必填;
  型別正確)→ 去重檢查(F3)→ 新筆入庫(依檔案順序 append);覆蓋模式下
  正規化鍵/rb_uuid 相同者更新內容欄位(name、url、homepage、favicon、
  tags、country、countrycode、language、codec、bitrate、rb_uuid),
  **保留本地行為欄位**(is_favorite、sort_order、play_count、
  last_played_at)→ 結果摘要提示:新增 N 筆、跳過重複 M 筆(或覆蓋 O 筆)、
  驗證失敗 K 筆(含原因)。部分失敗不回滾已入庫部分(逐筆交易)。
- **LI-003.F3**(MUST)URL 正規化去重:正規化規則 = trim、scheme 與 host
  小寫、移除預設埠(http:80/https:443)、移除路徑尾斜線;正規化後 URL 或
  rb_uuid 與既有筆相同 → 跳過。入庫時寫入正規化鍵欄位並以其作唯一性檢查;
  手動新增、搜尋入庫、匯入三條路徑一致適用(放寬 LI-001.F3 之原始 URL
  UNIQUE 語意為正規化鍵 UNIQUE,原 url 欄位保留原樣供播放)。
- **LI-003.F4**(SHOULD)近重複提示:正規化鍵不同但 host+path 相同(query
  異)或名稱相同 → 匯入摘要列為「疑似重複」清單(不阻擋入庫)。

### Non-functional requirements

- **LI-003.N1**(SHOULD)1,000 筆匯入 < 5 秒、UI 不凍結(背景執行或單交易批次)。
- **LI-003.N2**(MUST)匯出/匯入內容可 round-trip:匯出→(清空庫)→匯入後
  清單等價(名稱/URL/最愛/排序)。

## Acceptance

- [ ] export→import round-trip 單元測試(LI-003.N2)
- [ ] 正規化去重單元測試(大小寫/預設埠/尾斜線/query 差異;rb_uuid 相同)
- [ ] 匯入摘要計數正確(新增/跳過/覆蓋/失敗各計)
- [ ] 覆蓋模式:內容欄位更新、本地行為欄位(最愛/排序/播放統計)保留
- [ ] 驗證失敗筆示原因且不中斷其餘匯入
- [ ] 手動新增與搜尋入庫走同一正規化檢查(回歸:既有重複提示測試調整)

## Status & gaps

- 未實作。DB schema 需新增正規化鍵欄位(migration;詳見 docs/ARCHITECTURE.md
  與 plans/v0.3.0.md);舊庫資料於 migration 時回填正規化鍵。

## Open questions

- Q1:匯入衝突策略要不要「覆蓋既有」選項?→ **已定案(2026-12-17,使用者
  決策)**:提供覆蓋選項 — 匯入時可選「跳過重複」(預設)或「覆蓋既有」;
  覆蓋語義見 F2(內容欄位更新、本地行為欄位保留)。

## Related

- Specs: LI-001(CRUD 與原始去重)、SR-001.F4(搜尋入庫)、UI-003(編輯器)、
  SY-004(設定頁放入口)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
