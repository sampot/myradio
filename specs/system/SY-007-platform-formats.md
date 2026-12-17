---
id: SY-007
title: 平台與格式相容性
domain: system
status: accepted
impl: done
sources: [SPEC.md v0.2 NFR-03(legacy)+ §7, ADR-001]
---

# SY-007 平台與格式相容性

## Summary

音訊格式支援矩陣與平台最低版本。完整矩陣(M0 實測回填)見
docs/FORMAT-MATRIX.md;不支援格式於 v0.2 池以 ffmpeg fallback 處理(P1)。

## Requirements

### Non-functional requirements

- **SY-007.N1**(MUST)必支援格式:MP3(MPEG-1/2 Layer III)、AAC-LC(ADTS 與 MP4 容器)。
- **SY-007.N2**(SHOULD)附加支援:FLAC、WAV、Vorbis(非廣播主流,有則支援)。
- **SY-007.N3**(MUST)平台:macOS 11+(P0)、Windows 10(P0)、Linux pipewire/pulseaudio(P1)。
- **SY-007.N4**(SHOULD)不支援格式(AC-3 等罕見格式):UI 明確標註,不無限重試(AU-006.F3)。v0.3.0 修訂:HLS/Opus/HE-AAC 改為支援(AU-008/AU-009);ffmpeg fallback 不採用(ADR-002:寬容授權純 Rust 路線,無外部程式/無 GPL)。

### Functional requirements

- 無(本檔僅 NFR)。

## Acceptance

- [x] N1:M0 實測通過(MP3 320k/48kHz、128k/44.1kHz;AAC-ADTS 128k/44.1kHz,見 docs/M0-RESULTS.md)
- [x] N2:symphonia features 已啟用(`mp3 aac isomp4 flac vorbis ogg wav`)
- [x] N3:macOS build/發布通過;三平台 CI build
- [x] N4:HLS/Opus/HE-AAC 已支援(v0.3.0,AU-008/AU-009;HE-AAC 遇台
      實測 = BBC Radio 4 e2e,2026-12-17);ffmpeg fallback 不採用(ADR-002)

## Status & gaps

- v0.3.0(2026-12-17):N4 修訂落地 — HLS(AU-008)、Opus/HE-AAC(AU-009)
  全部實作;矩陣更新見 docs/FORMAT-MATRIX.md。剩 AC-3 等罕見格式為
  明確「不支援」提示(設計如此,非缺口)。

## Open questions

- 無。

## Related

- Specs: AU-006(不支援格式提示)
- Charter: AGENTS.md Hard constraints
- ADRs: ADR-001
- Legacy: SPEC.md v0.2 NFR-03/§7;矩陣:docs/FORMAT-MATRIX.md