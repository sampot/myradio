---
id: AU-009
title: 擴充解碼支援(Opus / HE-AAC)
domain: audio
status: accepted
impl: done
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
  (Opus、AAC+ 等,來源 metadata 或探測結果)。[retired; see UI-008.F1]

### Non-functional requirements

- **AU-009.N1**(MUST)授權紀律:新依賴僅寬容授權(BSD/MIT/Apache-2.0 等),
  無 GPL、無執行期外部程式;C 函式庫靜態編入單一 executable(決策記錄:ADR-002)。
- **AU-009.N2**(MUST)三平台(macOS/Windows/Linux)建置通過,含 CI 綠。
- **AU-009.N3**(MUST)回歸:M0 測試電台(MP3 320k/48k、AAC-ADTS 128k/44.1k)
  與既有單元測試全數通過,音質無退化。

## Acceptance

- [x] Opus 解碼單元測試(樣本檔或合成ogg)— `tone_opus.ogg` fixture 實解
      (`tests/codec_registry.rs`)+ run() 全路徑 e2e
- [x] HE-AAC 解碼單元測試(樣本檔;若 F2 retired 則不適用)— 本地無 fdk
      編碼器,以手工 HE-AAC ASC(SBR)驗證路由(預設 registry 拒/FDK 接)+
      真實串流 e2e(ignored,本地實測綠)
- [x] 探測路由單元測試(Ogg Opus / AAC+ ASC / 既有 MP3、AAC-LC 不受影響)
- [x] e2e(ignored):真實 AAC+ 電台、真實 Opus 電台各一(2026-12-17 本地綠)
- [x] 三平台 CI build 綠(含 vendored C 依賴)— workspace 含 spike-formats,
      run 50025376092 起三平台綠;T11 推送後再確認
- [x] M0 回歸測試通過(MP3/AAC-LC fixture 回歸 + 全 workspace 172 綠)

## Status & gaps

- 已實作(v0.3.0,T11):`src/audio/codec_registry.rs`(自建 registry:
  FDK AAC Preferred tier + Opus adapter);`decode.rs` 接線 + Ready 延遲至
  首個可解碼封包(SBR 輸出率 2× 核心率 → 裝置配置按實際率;零輸出封包
  上限 32 收束);codec 顯示名(Opus、AAC+ 等,NowPlaying 優先於中繼資料)。
- 2026-12-18:F4 退役(ADR-003,UI-008.F1 — UI 不顯示技術名詞)— 播放列
  不再顯示 codec 顯示名;探測結果僅進日誌(英文,`decode.rs` 既有
  tracing);`codec_display`/`Event::Codec`/`codec_now` 顯示管線隨之移除。
  解碼路由(F1–F3)與授權紀律(N1)不受影響。
- 真實串流 e2e URL 可能失效(電台改版);重取法見測試註解。
- M4 發布前:FDK 授權散佈義務(保留授權全文 + 原始碼提供途徑,見 ADR-002
  附錄)與 libopus BSD-3 歸屬確認。

## Open questions

- Q1:fdk-aac(Fraunhofer)授權是否可接受?→ **已定案(ADR-002,2026-12-17)**:
  BSD 式特別條款、非 GPL;個人使用無障礙;二元散佈須保留授權全文並免費
  提供原始碼(fdk-aac-sys crate 公開原始碼可滿足);無專利授權(個人收聽
  風險低,可單獨回退)。
- Q2:TS 內封裝 Opus(罕見 stream_type)?→ **定案:不支援**(極罕見,
  遇台再議;AU-008 TS 解多工僅 AAC/MP3)。

## Related

- Specs: SY-007(格式矩陣)、AU-006(不支援格式提示)、AU-008(HLS 內之 AAC/MP3
  路徑共用本管線)、UI-008.F1(用戶友善文字 — F4 退役原因)
- Charter: AGENTS.md Hard constraints(第 4 條:ADR-002)
- ADRs: ADR-002(待立)
