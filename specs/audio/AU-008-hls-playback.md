---
id: AU-008
title: HLS 串流播放
domain: audio
status: accepted
impl: done
sources: [v0.3.0 產品規劃(2026-12-17 路線 A 決策), ADR-001]
---

# AU-008 HLS 串流播放

## Summary

讓 `.m3u8`(HLS)電台可播放:自製播放清單解析與段下載、MPEG-TS
audio-only 解多工餵入現有 symphonia 解碼管線、fMP4/CMAF 段走 symphonia
isomp4。**明確不採用 ffmpeg/外部程式/GPL 函式庫**(路線決策見 ADR-002)。
範圍限 audio-only live/VOD 語義;LL-HLS、DASH、AES-128 解密、多音軌手動
切換、影片、字幕不在本版範圍。

## Requirements

### Functional requirements

- **AU-008.F1**(MUST)清單識別與解析:URL 含 `.m3u8` 或回應 Content-Type 為
  `application/x-mpegURL`/`application/vnd.apple.mpegurl` 即走 HLS 路徑。
  master playlist:有 `EXT-X-MEDIA`(AUDIO 群組)選音訊 rendition,否則選
  `BANDWIDTH` 最高的 variant;media playlist:解析 `#EXTINF`/`#EXT-X-TARGETDURATION`/
  `#EXT-X-MEDIA-SEQUENCE`/段 URI(相對路徑正確解析)。格式錯誤 → AU-006 錯誤分類。
- **AU-008.F2**(MUST)段下載與直播追蹤:依序下載區段(沿用既有 HTTP 紀律:
  逾時、識別 UA);live 清單依 target duration 週期重新整理(滑動窗口、
  MEDIA-SEQUENCE 遞增追蹤);區段失敗以指數退避重試(AU-003 語義),窮盡後
  進入重連狀態,使用者操作可取消。
- **AU-008.F3**(MUST)TS 區段解多工(audio-only):188-byte 封包同步(0x47)、
  PAT/PMT 解析、選出音訊 PID(stream_type 0x0F=AAC ADTS、0x03/0x04=MP3)、
  PES 重組剝出基本流 → 餵現有 symphonia 解碼路徑;影片/其他軌忽略。
  跨區段接縫以訊框自足性對齊(ADTS/MP3 逐訊框);不實作 PCR 時鐘(輸出時序
  由既有緩衝高/低水位吸收)。
- **AU-008.F4**(SHOULD)fMP4/CMAF 區段(`EXT-X-MAP` + `.m4s`):init section +
  media section 串接餵 symphonia isomp4 解碼;不可行時明確錯誤(AU-006),
  不無聲失敗。
- **AU-008.F5**(MUST)播放控制整合:HLS 電台與 ICY 電台共用同一 Command/Event
  協議(播放/暫停/停止/換台/音量/五態狀態/重連);暫停=斷線丟緩衝(AU-001
  語義);HLS 無 ICY metadata → 播放列降級顯示電台名(2026-12-18 修訂:
  降級僅顯示電台名,見 AU-005.F6;UI-008.F1)。
- **AU-008.F6**(MUST)移除「暫不支援」限制:`app.play_station` 的 HLS 攔棄
  gate 移除;搜尋面板「HLS 暫不支援」標籤移除(改為一般顯示);AU-007.F2
  自癒候選過濾解除 HLS 排除(修訂見 AU-007)。
- **AU-008.F7**(SHOULD)加密串流(`EXT-X-KEY` AES-128 等):本版本不支援 →
  明確錯誤提示(AU-006),不無限重試。

### Non-functional requirements

- **AU-008.N1**(SHOULD)起播延遲:按下播放至首次發聲 ≤ 3×#EXT-X-TARGETDURATION
  + 網路時間(實測記錄;既有 NFR 見 SY-005)。
- **AU-008.N2**(MUST)記憶體有界:區段緩衝沿用既有有界 ring buffer 語義,
  長時間播放無無界成長(24h soak 準則見 SY-006)。

## Acceptance

- [x] m3u8 解析單元測試(master 選台、media 解析、relative URI、live 刷新、
      錯誤格式)— playlist 11 測試 + source 滑動窗口/重試 9 測試
- [x] 合成 TS 區段解多工單元測試(AAC ADTS 與 MP3 音軌、影片軌忽略、跨段接縫)
      — fixture 實解 + ES→registry 解碼 + 垃圾拒絕 + 跨段串接完整性
- [x] e2e(ignored):真實 HLS 電台播放(BBC Radio 4 HE-AAC、FIP AAC-LC;
      2026-12-17 本地綠;≥10 分鐘長播留 T18 soak)
- [x] 搜尋入庫之 HLS 電台可直接播放;無「暫不支援」字樣;自癒候選含 HLS
      (gate/標籤移除;heal 候選測試更新)
- [x] 加密串流提示「不支援」且不無限重試(來源回明確錯誤、零重試)

## Status & gaps

- 已實作(v0.3.0,T12–T15):`src/audio/hls/`(playlist 解析、source 區段
  生命週期、demux TS 解多工);engine 依 is_hls_url 分流 + stream.rs
  Content-Type 第二判定;Heartbeat 餵狗維持 stall watchdog 語義;
  fMP4 走 EXT-X-MAP init 串接(前提經 fixture 驗證,真實 fMP4 電台
  覆驗留 soak 期遇台確認)。
- 執行期外部程式:無;依賴:無新增(自建解析/demux,reqwest 沿用)。
- N1(起播延遲)實測記錄留 T18;AES-128(F7)與 LL-HLS/DASH 不在本版。
- 2026-12-18:F5 交叉引用修訂(ADR-003/UI-008.F1)— 降級顯示不再含
  codec/bitrate(見 AU-005.F6);F5 自身語義(共用協議、降級顯示電台名)
  不變。

## Open questions

- Q1:fMP4/CMAF 路徑(F4)本版是否含?→ **已定案(2026-12-17,T4 spike)**:
  含 — symphonia isomp4 可直接吃 init+media 串接(fixture 驗證);
  M3 整合時以真實 fMP4 電台覆驗,不可行再降級明確錯誤(F4 現行文字)。
- Q2:AES-128 解密(F7)延後是否可接受?→ **已定案(2026-12-17)**:延後;
  本版遇加密串流明確提示不支援、不無限重試(F7 現行文字)。

## Related

- Specs: AU-001(暫停語義)、AU-003(重連)、AU-005(metadata 降級)、AU-006(錯誤)、
  AU-007(自癒候選解除 HLS 排除)、SY-007(格式矩陣)、SY-010(網路紀律)
- Charter: AGENTS.md Hard constraints(第 4 條:放寬章程須先立 ADR)
- ADRs: ADR-002(路線與授權決策,2026-12-17 已立)
