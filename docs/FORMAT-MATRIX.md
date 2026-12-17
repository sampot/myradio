# 串流格式支援矩陣(Format Matrix)

> 自 `SPEC.md` v0.2 §7 遷移(ADR-001);需求見 `specs/system/SY-007-platform-formats.md`。

> 已於 M0 spike 實測回填(2026-12-16,詳見 `docs/M0-RESULTS.md`);不支援者於 v0.2 以 ffmpeg fallback 處理。

| 格式 | 典型場景 | MVP 支援 | 途徑/備註 |
|---|---|---|---|
| MP3(MPEG-1/2 Layer III) | Icecast/Shoutcast 主流 | ✅ **M0 實測通過** | symphonia `mp3`(walmradio 320k/48kHz、KEXP 128k/44.1kHz) |
| AAC-LC(ADTS 封框) | Icecast AAC 串流 | ✅ **M0 實測通過** | symphonia `aac`(Christmas FM 128k/44.1kHz,AdtsReader) |
| AAC(MP4/fMP4 容器) | 部分串流/分段 | ✅(未遇實際電台,依賴完備) | symphonia `isomp4` |
| HE-AAC / AAC+(SBR) | 商業電台高比率 | ⚠️ 待 M1 遇台實測 | 不支援則提示;v0.2 ffmpeg |
| Opus(Ogg) | 較新電台 | ❌ MVP | symphonia 無 Opus;v0.2 ffmpeg |
| FLAC / WAV / Vorbis | 罕見 | ✅ | 附加支援 |
| HLS(m3u8 + TS/fMP4) | 大型 broadcaster | ❌ MVP | UI 標註「暫不支援」;v0.2 ffmpeg |
| AC-3 等其他 | 極罕見 | ❌ | v0.2 ffmpeg |

## 7.1 M0 實測要點(M1 必須吸收)

1. **ICY metadata 長度位元組以 16-byte 為單位**(非 bytes):length byte `L` 後面是 `L×16` bytes 的 metadata 區塊(通常 null padding 補齊)。兩個主流 server(Icecast/nginx、Shoutcast)皆實測確認。剝離器已實作並含單元測試。
2. **部分伺服器 HTTP/2 下回應空白**(walmradio:curl/reqwest 預設 h2 → empty reply):M1 需要 h2 失敗自動降級 HTTP/1.1 重試(spike 以 `--http1-only` 手動通過)。
3. **metadata 標題可能含未跳脫的單引號**(如 `The Day Isn't Long Enough`):解析器以「引號後緊隨 `;` 或結尾」為閉合條件,不可天真掃描。
4. **非 seekable 串流可行**:symphonia `ReadOnlySource` + `MediaSourceStream`(64KB ring buffer)對 MP3 與 ADTS 均正常 probe/解碼。
5. **TLS**:rustls 對測試電台(含自簽憑證鏈之外之主流憑證)通過;遇到憑證無效電台的降級行為留待 M1 決定(預設拒絕、UI 提示)。

---
