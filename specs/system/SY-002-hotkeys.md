---
id: SY-002
title: 全域快捷鍵
domain: system
status: accepted
impl: done
sources: [SPEC.md v0.2 FR-10+§6.6(legacy), ADR-001]
---

# SY-002 全域快捷鍵

## Summary

背景控制:視窗隱藏時仍可控制播放。快捷鍵與 OS/其他 app 衝突時降級為
log + 提示,不崩潰。自訂 UI 為 P1。

## Requirements

### Functional requirements

- **SY-002.F1**(MUST)預設按鍵(P1 可自訂):

| 動作 | macOS | Windows / Linux |
|---|---|---|
| 播放/暫停 | `Cmd+Alt+P` | `Ctrl+Alt+P` |
| 音量+ | `Cmd+Alt+↑` | `Ctrl+Alt+↑` |
| 音量- | `Cmd+Alt+↓` | `Ctrl+Alt+↓` |
| 下一台 | `Cmd+Alt+→` | `Ctrl+Alt+→` |
| 上一台 | `Cmd+Alt+←` | `Ctrl+Alt+←` |

- **SY-002.F2**(MUST)視窗隱藏時快捷鍵仍有效(背景控制)。
- **SY-002.F3**(MUST)登記失敗:僅 log + 狀態列提示,不崩潰。
- **SY-002.F4**(MUST)自訂:設定頁提供各動作(播放/暫停、音量+、音量−、
  下一台、上一台)的重新綁定 UI — 點擊動作列 → 擷取下一個按鍵組合 →
  驗證(至少含一個修飾鍵(modifier);與系統/其他 app 衝突而登記失敗 → 依 F3
  提示並保留舊值)→ 持久化並立即重登記生效。
- **SY-002.F5**(SHOULD)「恢復預設」動作;自訂映射存於 config(未設定 =
  使用 F1 預設值)。

> 註:播放/暫停原為 `Cmd+Alt+Space`,與 macOS 系統/常用程式(輸入法、
> Spotlight 系列)衝突機率高,2026-12 改為 `P`。

### Non-functional requirements

- 無。

## Acceptance

- [x] 其他 app 在前景時快捷鍵仍可控制播放(macOS 手動,v0.1.0 驗收)
- [x] 重綁 UI:綁定→驗證(至少一個修飾鍵)→持久化→立即重登記
      (v0.3.0,登記失敗保留舊值並提示)
- [x] 恢復預設動作;自訂映射存 config(未設定=預設)(v0.3.0)

## Status & gaps

- F1–F5 已實作。F4/F5(v0.3.0,T9):設定頁「快捷鍵」各動作重新綁定
  (擷取期間暫停全域登記以免攔截自身按鍵;Esc 取消)、binding 字串存
  config `hotkeys`(sanitize:未知動作/無修飾鍵/無法解析移除)、
  登記失敗還原舊值 + 提示;「恢復預設」清空自訂映射。
- 按鍵子集:字母/數字/方向鍵/F1–F12/常用符號(未映射鍵提示不支援);
  重綁後立即生效,跨 re-launch 由 config 承載。

## Open questions

- 無。

## Related

- Specs: AU-001(控制動作)、AU-002(音量)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 FR-10/§6.6