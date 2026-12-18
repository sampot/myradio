# 串流格式支援矩陣(Format Matrix)

> 自 `SPEC.md` v0.2 §7 遷移(ADR-001);需求見 `specs/system/SY-007-platform-formats.md`。
>
> M0 spike 實測回填(2026-12-16,詳見 `docs/M0-RESULTS.md`);
> v0.3.0 更新(2026-12-17):HLS/Opus/HE-AAC 改由純 Rust 途徑支援
> (ADR-002 路線;ffmpeg fallback 不採用)。

| 格式 | 典型場景 | v0.3.0 支援 | 途徑/備註 |
|---|---|---|---|
| MP3(MPEG-1/2 Layer III) | Icecast/Shoutcast 主流 | ✅ **M0 實測通過** | symphonia `mp3`(walmradio 320k/48kHz、KEXP 128k/44.1kHz) |
| AAC-LC(ADTS 封框) | Icecast AAC 串流 | ✅ **M0 實測通過** | symphonia 原生 `aac`(僅 LC);Christmas FM 128k/44.1kHz |
| AAC(MP4/fMP4 容器) | 部分串流/分段 | ✅ | symphonia `isomp4`;fMP4 init+media 串接(HLS) |
| HE-AAC / AAC+(SBR) | 商業電台高比率 | ✅ **v0.3.0** | `symphonia-adapter-fdk-aac`(Preferred tier 接管全部 AAC;SBR 輸出率 2× 核心率自動修正);BBC Radio 4 實測(BBC e2e) |
| Opus(Ogg) | 較新電台 | ✅ **v0.3.0** | `symphonia-adapter-libopus`(OGG demuxer 自帶 mapping);walmradio 實測 |
| FLAC / WAV / Vorbis | 罕見 | ✅ | 附加支援 |
| HLS(m3u8 + TS/fMP4) | 大型 broadcaster | ✅ **v0.3.0** | 自建解析/demux(`src/audio/hls/`);TS audio-only 解多工 + fMP4 init 串接;BBC/FIP e2e |
| AC-3 等其他 | 極罕見 | ❌ | 明確「不支援格式」提示、不無限重試(AU-006) |
| HLS AES-128 加密 | 部分 broadcaster | ❌ | 明確提示不支援、不重試(AU-008.F7);LL-HLS/DASH 不在本版 |

> 本地電台資料庫鏡像(SR-002.F9):同步/初始匯入只收錄本矩陣可播的格式
> (`hls=1` 豁免 — HLS 容器由 AU-008 支援、codec 欄位不可靠);不支援者
> 不入庫、不出現在搜尋結果。白名單實作:`src/search/codec_support.rs`。

## 授權備註(散佈義務,M4)

- `symphonia-adapter-fdk-aac`:vendored fdk-aac(Fraunhofer FDK AAC,
  BSD 式特別條款,**非 GPL、無專利授權**)。二元散佈須:保留授權全文
  + 提供原始碼途徑(fdk-aac-sys crate 公開原始碼可滿足)。見 ADR-002。
- `symphonia-adapter-libopus`:BSD-3 歸屬(libopus)。
- 其餘依賴:MIT/Apache-2.0/BSD 或更寬容;無執行期外部程式。

## 7.1 M0 實測要點(M1 必須吸收)

1. **ICY metadata 長度位元組以 16-byte 為單位**(非 bytes):length byte `L` 後面是 `L×16` bytes 的 metadata 區塊(通常 null padding 補齊)。兩個主流 server(Icecast/nginx、Shoutcast)皆實測確認。剝離器已實作並含單元測試。
2. **部分伺服器 HTTP/2 下回應空白**(walmradio:curl/reqwest 預設 h2 → empty reply):M1 需要 h2 失敗自動降級 HTTP/1.1 重試(spike 以 `--http1-only` 手動通過)。
3. **metadata 標題可能含未跳脫的單引號**(如 `The Day Isn't Long Enough`):解析器以「引號後緊隨 `;` 或結尾」為閉合條件,不可天真掃描。
4. **非 seekable 串流可行**:symphonia `ReadOnlySource` + `MediaSourceStream`(64KB ring buffer)對 MP3 與 ADTS 均正常 probe/解碼。
5. **TLS**:rustls 對測試電台(含自簽憑證鏈之外之主流憑證)通過;遇到憑證無效電台的降級行為留待 M1 決定(預設拒絕、UI 提示)。