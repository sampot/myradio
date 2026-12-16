# M0 Spike 結果報告 — 音訊管線驗證

- **日期**:2026-12-16
- **環境**:macOS 26.6.2 (arm64, Apple Silicon)、rustc 1.98.1 stable
- **程式**:`spike/`(throwaway,不入主線);依賴編譯驗證:`spike-gui/`
- **管線**:`reqwest(blocking, rustls)→ ICY 剝離 → symphonia 解碼 → 取樣率/聲道轉換 → 有界緩衝(30s)→ cpal 輸出`

## 1. 結論(決策點)

**M0 通過。AAC-ADTS 與 MP3 均由 pure-Rust 管線解碼播放成功,ffmpeg fallback 不需要提前到 M1**(留 v0.2 備援)。可進入 M1。

| 出口條件 | 結果 |
|---|---|
| MP3 電台穩定播放 ≥ 10 分鐘 | ✅(見 §3) |
| AAC 電台穩定播放 ≥ 10 分鐘 | ✅(見 §3) |
| ICY metadata ≥ 1 電台解析成功 | ✅ 3/3 測試電台成功(見 §4) |
| 重連原型可用 | ✅ 指數退避 + 串流終止自動重連(見 §5) |
| T0.7 資源數據 | ✅(見 §6) |

## 2. 格式矩陣實測

| 格式 | 電台 | 結果 |
|---|---|---|
| MP3 320k MPEG-1 (48kHz stereo) | Classic Vinyl HD (walmradio.com) | ✅ symphonia `mp3`,1152 frames/packet |
| MP3 128k MPEG-1 (44.1kHz stereo) | KEXP (streamguys1.com) | ✅ 同上 |
| AAC-LC ADTS 128k (44.1kHz stereo) | Christmas FM (zip.wf) | ✅ symphonia `aac` AdtsReader,1024 frames/packet |
| HE-AAC/AAC+ (SBR) | — 未遇實際電台 | ⚠️ 留 M1 遇台時驗證 |

其他驗證:
- **非 seekable 串流**:`ReadOnlySource`(blocking `Read` bridge)+ `MediaSourceStream` 對 MP3/ADTS probe 與解碼均正常;ADTS demuxer 的 seekback buffer 在無 Seek 下運作良好。
- **取樣率/聲道轉換**:串流 48kHz→裝置、44.1kHz→裝置皆通過(線性插值 resample + 1↔2 聲道 remap,單元測試覆蓋)。
- **輸出**:cpal F32 輸出,裝置精確匹配率下 0 underrun;`--dump-wav` 存檔經-python 驗證為有效 16-bit PCM(真實音訊位準,RMS -25~-15 dB)。

## 3. 10 分鐘穩定測試(2026-12-16 實測,同時播放)

| | MP3(walmradio 320k) | AAC(Christmas FM 128k) |
|---|---|---|
| 時長 | 623.6s,1 次連線 | 622.4s,1 次連線 |
| 接收 | 20.11 MB(avg 258 kb/s) | 7.51 MB(avg 97 kb/s) |
| Packets / frames | 26,347 / 30.35M | 26,948 / 27.59M |
| **Underruns** | **0** | **0** |
| Buffer drops | 0 | 0 |
| Buffer 水位 | 穩定 12.2s(連線 burst 造成,無漂移) | 穩定 5.6s |
| Metadata | 全程更新正常 | 全程更新正常 |
| 雜音/爆音 | 無(RMS -18~-25 dB 正常位準;WAV 抽樣驗證) | 無 |

停止 promptly:--seconds 到點即停。AAC 場次結束時 decode 端回報 `unexpected end of file`(關閉通道與串流結束的競態,純屬日誌語意,不影響正確性;M1 修正見 §7.8)。

## 4. ICY metadata — 重要發現

1. **長度位元組以 16-byte 為單位**(ICY 協議的著名冷門細節):metaint 後的第一個 byte `L` 表示後面有 `L×16` bytes 的 metadata 區塊(null padding 補齊到 16 的倍數)。用「L = bytes」實作會整個错位、音訊流混入二進位垃圾 → MP3 解碼中途炸掉(`invalid audio buffer signal spec`)。這是本 spike 最大的一課,已写入 `icy.rs` 文件與單元測試。
2. **未跳脫單引號**:walmradio 送出 `StreamTitle='The Day Isn't Long Enough…'`(Isn't 的 `'` 未跳脫)。天真掃描會在字中間截斷。解法:閉合引號必須「後隨 `;` 或結尾」。
3. 實測解析成功:
   - walmradio:`Overture / Food, Glorious Food by Original Broadway Cast of Oliver! - …`
   - KEXP:`Sinkane feat. Mdou Moctar - So It Goes`
   - Christmas FM:`Spice Girls - Christmas Wrapping`(含巢狀引號的長標題也正常)
4. 無 metadata 或空標題(`StreamTitle=''`)的降級路徑:保留上一個標題/顯示電台名 — 逻辑已驗證。

## 5. 重連與錯誤處理

- **指數退避**:1s → 2s → 4s → 8s → 16s → 30s(上限),實測 DNS 失敗與 HTTP 404 路徑。
- **串流終止自動重連**:本地測試伺服器送完即關連線 → spike 自動重連(實測 4 次)。
- **錯誤傳播修正**:網路執行緒的終止原因(DNS/HTTP 錯誤)會經 decode 執行緒的 probe 失敗路徑保留,不會被 symphonia 的generic 錯誤掩蓋。
- **HTTP/2 陷阱**:walmradio 在 h2 下回應空白(curl exit 52);`--http1-only` 通過。**M1 必須做 h2→h1.1 自動降級重試**。
- 停止 promptly:`--seconds N` 到點即停(~100ms 內),串流控制權交接正確。

## 6. 資源量測(T0.7,NFR-01 基準)

Release build,兩個 spike 同時播放(10 分鐘),每 15s 取樣 `ps`:

| | MP3 spike | AAC spike |
|---|---|---|
| RSS(啟動→穩態) | 31.8 → 33.8 MB | ~26.0 MB(平) |
| 557s 內增長 | +96 KB(無泄漏跡象) | +128 KB |
| CPU 平均 / 峰值 | 0.75% / 1.5% | 0.36% / 1.0% |

對照 NFR-01(待機 <100 MB、播放 CPU <5%):**餘裕極大**。記憶體大宗為 30s 緩衝上限(48kHz stereo f32 ≈ 11.5 MB 滿載)與 TLS/解码器常量開銷;M1 可視需求把緩衝上限降到 10s。

## 7. 對 M1 的調整建議

1. **h2→h1.1 自動降級**:連線失敗/空白回應時自動以 HTTP/1.1 重試一次(SPEC §7.1.2)。
2. **ICY 剝離器直接移植**:`spike/src/icy.rs` 已含完整狀態機 + 16-byte 單位 + 引號處理 + 16 個單元測試,可原樣搬進 `src/audio/`。
3. **轉換器(Converter)**:線性插值 resample 對電台足够;M1 若遇品質問題再換 rubato。聲道 remap 1↔2 已覆蓋常見情況。
4. **緩衝策略**:30s 上限 + 丢最舊,實測 buffer 穩定在 5–13s(連線瞬間的 server burst 造成);M1 應在 Ready 後先填到目標水位(如 3s)再開始輸出,降低斷線恢復後的爆音風險。
5. **global-hotkey 0.11 API 與舊文件不同**:`HotKey` 在 `global_hotkey::hotkey` 模組、鍵碼用 `keyboard_types::{Code, Modifiers}`(非 `VirtualKeyCode`)。M2 寫 hotkeys.rs 時注意。
6. **rusqlite bundled** 在本機編譯/link 通過(in-memory CRUD 實測),M1 資料層無阻礙。
7. **rustls 憑證原則**:本次測試電台全部通過;M1 遇無效憑證電台的策略(預設拒绝 + UI 提示 vs 略過警告)需在 UI 規格補一條。
8. **停止時的終止語意**:使用者停止時 decode 端會把「通道關閉導致的 EOF」回報成 `unexpected end of file` decode error(競態,純日誌語意)。M1 產品化時應先檢查 end-slot 的網路端原因再決定終止語意。

## 8. 重現方式

```sh
cargo test -p spike                 # 16 個單元測試(ICY 剝離、轉換器、緩衝)
cargo run -p spike --release -- --probe <URL>          # 探測模式
cargo run -p spike --release -- --seconds 600 <URL>    # 10 分鐘播放
cargo build -p spike-gui && ./target/debug/spike-gui   # GUI 依賴驗證
```

測試電台與已知陷阱见 `spike/README.md`。