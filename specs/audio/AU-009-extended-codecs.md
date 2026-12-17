---
id: AU-009
title: 擴充解碼支援(Opus / HE-AAC)
domain: audio
status: proposal
impl: todo
sources: [v0.3.0 產品規劃(2026-12-17 路線 A 決策), ADR-001]
---

# AU-009 擴充解碼支援(Opus / HE-AAC)

## Summary

補齊 symphonia 原生缺口:Opus(Ogg 串流)與 HE-AAC/AAC+(SBR,商業電台
高比率主流)。途徑為 symphonia 第三方 adapter(libopus=BSD、fdk-aac=
Fraunhofer 授權,皆非 GPL、靜態編入、無執行期外部程式);授權可用性與
三平台 vendored 建置以 spike 驗證、ADR-002 定案。不支援矩陣剩 AC-3 等
罕見格式(SY-007.N4)。

## Requirements

### Functional requirements

- **AU-009.F1**(MUST)Opus:Ogg Opus 串流經 opus adapter 解碼;容器/編解
  偵測自動路由,MP3/AAC-LC/Vorbis 等既有路徑行為不變(回歸見 N3)。
- **AU-009.F2**(MUST, contingent on ADR-002)HE-AAC/AAC+(SBR):AAC 串流
  之 AudioSpecificConfig profile 偵測 → HE-AAC 走 fdk-aac adapter、AAC-LC
  仍走 symphonia 原生;若 ADR-002 判定 fdk-aac 授權不可接受 → 本條款標
  `[retired]`,HE-AAC 移回 backlog(SY-007 同步修訂)。
- **AU-009.F3**(MUST)格式探測與路由:既有 `decode.rs` 探測鏈擴充;探測
  失敗維持 AU-006「不支援格式」提示,不無限重試。
- **AU-009.F4**(SHOULD)codec 顯示:播放列/狀態列顯示新 codec 名稱
  (Opus、AAC+ 等,來源 metadata 或探測結果)。

### Non-functional requirements

- **AU-009.N1**(MUST)授權紀律:新依賴僅寬容授權(BSD/MIT/Apache-2.0 等),
  無 GPL、無執行期外部程式;C 函式庫靜態編入單一 executable(決策記錄:ADR-002)。
- **AU-009.N2**(MUST)三平台(macOS/Windows/Linux)建置通過,含 CI 綠。
- **AU-009.N3**(MUST)回歸:M0 測試電台(MP3 320k/48k、AAC-ADTS 128k/44.1k)
  與既有單元測試全數通過,音質無退化。

## Acceptance

- [ ] Opus 解碼單元測試(樣本檔或合成ogg)
- [ ] HE-AAC 解碼單元測試(樣本檔;若 F2 retired 則不適用)
- [ ] 探測路由單元測試(Ogg Opus / AAC+ ASC / 既有 MP3、AAC-LC 不受影響)
- [ ] e2e(ignored):真實 AAC+ 電台、真實 Opus 電台各一
- [ ] 三平台 CI build 綠(含 vendored C 依賴)
- [ ] M0 回歸測試通過

## Status & gaps

- 未實作。待 spike 驗證:adapter crate 可用性、libopus/fdk-aac 原始碼
  vendored 三平台建置、fdk-aac 授權條款研讀;結果回填 ADR-002 與本檔。

## Open questions

- Q1:fdk-aac(Fraunhofer)授權是否允許個人使用與隨 app 散布?Options:
  可(讀條款確認附署名/來源声明义务)/ 不可(→ F2 retired)。Leaning:讀完
  條款由 ADR-002 定案;不可接受時 HE-AAC 延後、不卡 Opus/HLS。
- Q2:TS 內封裝 Opus(罕見 stream_type)是否支援?Options:不支援 / 支援。
  Leaning:不支援(極罕見,遇台再議)。

## Related

- Specs: SY-007(格式矩陣)、AU-006(不支援格式提示)、AU-008(HLS 內之 AAC/MP3
  路徑共用本管線)
- Charter: AGENTS.md Hard constraints(第 4 條:ADR-002)
- ADRs: ADR-002(待立)
