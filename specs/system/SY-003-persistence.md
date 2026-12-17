---
id: SY-003
title: 資料持久化
domain: system
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-11(legacy), ADR-001]
---

# SY-003 資料持久化

## Summary

所有使用者狀態跨重啟保留:電台庫與歷史(SQLite)、電台目錄鏡像庫(獨立
SQLite)、JSON 設定檔。資料庫損壞時重建並提示,不崩潰。Schema 與設定檔
格式見 docs/ARCHITECTURE.md。

## Requirements

### Functional requirements

- **SY-003.F1**(MUST)SQLite 電台庫 `<app_dir>/myradio.db`:stations、play_history(schema 見 docs/ARCHITECTURE.md §資料庫 Schema)。
- **SY-003.F2**(MUST)電台目錄鏡像庫 `<app_dir>/radio-browser.db`(SR-002):由內建初始資料或批次同步填充;與電台庫互不影響,損壞時各自重建。
- **SY-003.F3**(MUST)JSON 設定檔:音量、靜音、主題、語言、視窗大小/位置、關閉行為、最後播放電台、資料庫自動同步(見 docs/ARCHITECTURE.md §設定檔)。
- **SY-003.F4**(MUST)資料庫損壞:重建並提示(不崩潰)。

### Non-functional requirements

- 無。

## Acceptance

- [x] `db`/`config` 單元測試
- [x] 重啟後所有狀態還原(手動,v0.1.0 驗收)
- [x] 鏡像庫損毀 → 降級遠端搜尋 + 提示重新同步(SR-002 原子換檔 + 失敗路徑測試)

## Status & gaps

- 已實作(v0.1.0;鏡像庫 v0.2.0)。

## Open questions

- 無。

## Related

- Specs: SR-002(鏡像庫)、SY-004(設定頁)、LI-001(電台庫)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-11