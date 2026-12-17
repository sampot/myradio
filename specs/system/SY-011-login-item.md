---
id: SY-011
title: 開機啟動(登入時執行)
domain: system
status: accepted
impl: todo
sources: [v0.3.0 產品規劃(2026-12-17), SY-004.F2(P1), ADR-001]
---

# SY-011 開機啟動(登入時執行)

## Summary

設定頁開關控制 app 隨使用者登入自動啟動。實作採各平台 per-user 原生機制
(不要求管理員權限);機制不可用時降級提示、不崩潰。是 SY-004.F2(P1 項)
的明細規格。

## Requirements

### Functional requirements

- **SY-011.F1**(MUST)設定開關 `autostart`(預設關;設定頁「一般」節);
  開/關立即套用到系統並持久化(SY-004.N1)。
- **SY-011.F2**(MUST)平台實作(per-user、無管理員權限):
  - macOS 13+:`SMAppService.mainApp` register/unregister;
  - macOS 11–12:寫入/移除 `~/Library/LaunchAgents/<bundle-id>.plist`;
  - Windows:寫入/移除 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
    值(executable 路徑);
  - Linux:XDG autostart `~/.config/autostart/<app>.desktop` 寫入/移除。
- **SY-011.F3**(SHOULD)平台機制不可用(API 失敗/權限/不支援):狀態列提示、
  開關回落為關閉狀態、不崩潰(同 SY-002.F3 降級哲學)。
- **SY-011.F4**(MUST)隨登入啟動之後續行為與手動啟動一致(顯示主視窗、
  還原最後播放狀態);不新增「隱藏啟動」行為。

### Non-functional requirements

- **SY-011.N1**(MUST)不引入高維護成本依賴:優先平台原生 API/檔案操作;
  若用 crate 須寬容授權且三平台可建置(AU-009.N1 紀律適用)。

## Acceptance

- [ ] macOS 手動驗收:開啟後「系統設定→一般→登入項」出現 MyRadio;關閉後消失;
      重新登入後 app 自動啟動
- [ ] 平台特定邏輯單元測試:plist/registry 路徑/desktop 檔案內容產生與移除
- [ ] 機制失敗路徑:提示且開關回落(可注入失敗)
- [ ] 設定持久化:重啟 app 後開關狀態與系統實際註冊一致

## Status & gaps

- 未實作。

## Open questions

- Q1:實作途徑:原生 API 手刻 vs crate(如 auto-launch)?→ **定案(2026-12-17,
  registry 調查)**:走 crate — `auto-launch` 0.6.1(MIT、30 日下載 413 萬、
  2026-12 仍活躍更新、支援 Windows/macOS/Linux)。M2 實作時三平台實測
  (macOS login item 行為差異最大);不可行再回頭手刻並記新問題。

## Related

- Specs: SY-004(設定頁入口)、SY-003(持久化)、SY-002.F3(降級哲學)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
