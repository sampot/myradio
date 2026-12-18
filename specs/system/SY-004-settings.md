---
id: SY-004
title: 設定頁
domain: system
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-12(legacy), ADR-001]
---

# SY-004 設定頁

## Summary

使用者可調整的偏好集中處:P0 含一般/播放/電台資料庫/關於;P1(快捷鍵
自訂、語言、主題、開機啟動)未實作。

## Requirements

### Functional requirements

- **SY-004.F1**(MUST)P0:一般(關閉行為 tray/quit)、播放(緩衝目標秒數)、**電台資料庫(v0.2.0:自動同步開關 `rb_auto_sync`、上次同步日期/筆數、同步/匯入進度、手動「立即更新」)**、關於(版本、授權、radio-browser.info 致謝)。
- **SY-004.F2**(SHOULD,P1)快捷鍵自訂、語言、主題手動切換、開機啟動。

### Non-functional requirements

- **SY-004.N1**(MUST)設定立即生效並持久化(見 SY-003.F3)。
- **SY-004.N2**(MUST)開啟自動同步且資料庫已過期時立即觸發同步。

## Acceptance

- [x] `config` 單元測試(預設值/clamp)
- [x] 設定立即生效並持久化(手動,v0.1.0 驗收)
- [x] 過期自動同步觸發(v0.2.0 冒煙:快照過期接續完整同步路徑)

## Status & gaps

- P0 已實作;F2(P1)未實作。
- 2026-12-17:F2 項目分工與時程 — 快捷鍵自訂 → SY-002.F4/F5、主題手動切換
  → UI-004.F3/F4、開機啟動 → SY-011(均為 v0.3.0 計畫,proposal 批次);
  語言/i18n 英文 UI 延後至 backlog(2026-12-17 產品決策:個人自用、章程
  第 7 條 UI 為繁中)。
- 2026-12-18:UI-008.F1(ADR-003)— 「關於」區移除技術棧行(「純
  Rust(egui/eframe + symphonia + cpal)」,非 F1 條款內容);F1 條款
  (版本、授權、radio-browser.info 致謝)不變;radio-browser.info 為資料
  來源專有名詞,不在 UI-008.F1 禁詞範圍。

## Open questions

- 無。

## Related

- Specs: SR-002(同步設定語義)、SY-003(持久化)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-12