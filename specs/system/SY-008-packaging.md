---
id: SY-008
title: 打包與發布
domain: system
status: accepted
impl: partial
sources: [SPEC.md v0.2 NFR-04(legacy), ADR-001]
---

# SY-008 打包與發布

## Summary

三平台發布產物與簽章策略。流程文件見 docs/packaging.md 與
docs/release-checklist-v0.1.0.md;CI 於 `.github/workflows/`。

## Requirements

### Non-functional requirements

| 平台 | 格式 | 備註 |
|---|---|---|
| **SY-008.N1** macOS | `.dmg` | 公證(notarization)需 Apple Developer 帳號;個人 unasigned build 可先執行但需手動放行 |
| **SY-008.N2** Windows | NSIS `.exe` 安裝程式 | 程式碼簽章可選 |
| **SY-008.N3** Linux | AppImage + `.deb` | |

### Functional requirements

- 無(本檔僅 NFR)。

## Acceptance

- [x] macOS .dmg 產出(v0.1.0 發布)
- [x] Windows NSIS 安裝程式本地 makensis 編譯通過
- [x] Linux 打包腳本存在(`scripts/package-linux.sh`);CI 三平台 build

## Status & gaps

- `impl: partial`:Windows/Linux 實機安裝抽驗未完成(macOS 已發布)。

## Open questions

- 無。

## Related

- Specs: SY-007(平台)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 NFR-04