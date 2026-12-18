# 決策記錄(ADR)— append-only

> 放寬 `AGENTS.md` Hard constraints 或影響長遠的技術決策,先在此立 ADR。
> 格式:ID、日期、狀態、脈絡、決策、後果。不修改既有條目;反轉以新 ADR 標註。

---

## ADR-001:採用 spec-driven development 並遷移 SPEC.md

- 日期:2026-12-17
- 狀態:accepted
- 脈絡:專案以根目錄 `SPEC.md`(FR-NN/NFR-NN)管理需求,無穩定條款 ID、
  無追溯規則;採納全域 spec-driven 流程(sampot/alloy-16 模式)需要
  `specs/` 骨架與章程。
- 決策:
  1. 建立 `specs/`(PROCESS.md、領域目錄、模板)+ `plans/` + 本 ADR 記錄 +
     `AGENTS.md` 章程。
  2. 舊 `SPEC.md` v0.2 內容**完整遷移**:每個 FR/NFR(及 §6 UI 小節)拆為
     獨立規格檔,領域前綴 AU/LI/SR/UI/SY(見 `specs/README.md` 對照表);
     全部 status=accepted,impl 依實況 done/partial。
  3. 規格內文語言:繁體中文(遵章程第 5 條)。
  4. `SPEC.md` 改為概覽與入口;技術參考(§5 架構/schema/API、§7 格式矩陣)
     移至 `docs/ARCHITECTURE.md`、`docs/FORMAT-MATRIX.md`。
  5. 章程採全域預設 4 條 + 專案既有約定(繁體、clippy/test gate、
     UI 繁中/日誌英文),共 7 條。
- 後果:
  - 舊 FR-NN/NFR-NN 永久退役,不再引用;新需求一律 `<PREFIX>-NNN.Fn`。
  - SDD 前的既存測試未逐一標註 spec ID,於觸及時補(見 PROCESS.md §4)。
  - `PLAN.md` 保留為歷史里程碑記錄;新計畫寫 `plans/`。

---

## ADR-002:v0.3.0 格式擴張路線 — 自製 HLS + 寬容授權 C 解碼庫(無 ffmpeg、無 GPL)

- 日期:2026-12-17
- 狀態:accepted
- 脈絡:SY-007 格式缺口實測(Radio Browser 收聽前 500 台):HLS 佔 13%、
  AAC+(HE-AAC)佔 11%,且 HLS 電台本身大量使用 AAC+ — 兩者為同一缺口。
  原 SPEC「ffmpeg fallback」路線與產品約束衝突(2026-12-17 使用者決策:
  不依賴外部程式、不用 GPL 授權程式庫;選定路線 A:自製 HLS + 寬容授權
  C 函式庫)。
- 決策:
  1. **Opus**:`symphonia-adapter-libopus` 0.3(MIT/Apache-2.0)→
     `opusic-sys` 0.7(捆綁 libopus 1.6.1 原始碼,BSD-3-Clause,cmake 建置,
     default feature `bundled`)。
  2. **HE-AAC/AAC+**:`symphonia-adapter-fdk-aac` 0.2(MIT/Apache-2.0,含
     MPL-2.0 衍生物)→ `fdk-aac` 0.8 → `fdk-aac-sys` 0.5(捆綁 Fraunhofer
     FDK AAC C++ 原始碼,`cc` crate 編譯,含 libSBRdec/SBR 上取樣)。FDK
     授權為 BSD 式特別條款(**非 GPL**):允許免費重散佈;二元散佈須保留
     授權全文、並免費提供原始碼予接收者;不得以 Fraunhofer 名義背書;
     **無專利授權**(no patent grant)。
  3. **HLS**:自製 — m3u8 解析 + 段下載 + MPEG-TS audio-only 解多工 →
     現有 symphonia 管線;fMP4 段走 symphonia isomp4;不引入任何外部
     player/ffmpeg。需求見 AU-008。
  4. **整合方式**:自建 `CodecRegistry` — `register_enabled_codecs`(原生)
     + FDK `AacDecoder` 註冊於 `Tier::Preferred`(接管全部 AAC profile)
     + Opus `OpusDecoder`;解碼一律 `registry.make_audio_decoder`,
     不再用 `symphonia::default::get_codecs()`。原生 AAC 留 Standard tier 備援。
  5. **「純 Rust」識別調整為「執行期無外部程式、無 GPL」**:C/C++ 解碼庫
     靜態編入單一 executable(libopus BSD-3、FDK AAC BSD 式特別條款),
     app 本體與 UI/管線仍為純 Rust。
- Spike 驗證(2026-12-17,`spike-formats/`,macOS 本機):
  - 單元測試 5/5:FDK 解 AAC-LC fixture(ADTS 與 MP4 容器)、Opus adapter
    解 OGG fixture、原生 MP3 回歸通過、WAV 輸出正常。
  - 真實串流實測:walmradio `classic_opus`(OGG 48kHz 立體聲)解碼通過;
    Süper FM / Nrj Hits(AAC+ 64k/128k)核心 22050Hz → 解碼輸出 44100Hz,
    **SBR 高頻重構確認生效**。
  - 建置依賴:C/C++ 編譯器 + cmake(libopus bundled);Windows/Linux 由
    CI 三平台 `build --workspace` 驗證(本地 macOS 通過;push 後確認)。
- 後果:
  - 公開發布(二元散佈)須履行 FDK 授權義務:保留授權全文(第三方聲明檔)
    + 免費提供 FDK 原始碼予接收者(`fdk-aac-sys` crate 原始碼公開散佈,
    可滿足);libopus 為 BSD-3(保留版權聲明)。個人使用無任何障礙。
  - **無專利授權**:本 ADR 不構成專利評估;實務上 AAC 基礎專利多已過期,
    HE-AAC/SBR 專利情境未逐一評估,個人收聽風險低。若日後顧慮,可單獨
    移除 FDK 註冊回退(HE-AAC 降級為不支援提示),不影響其他部分。
  - 所有 AAC(含 LC)改經 FDK:M0 AAC-LC 測試電台需回歸(spike fixture
    已覆蓋 LC ADTS/MP4;主線整合時再跑真實電台)。
  - 本機開發新增 cmake 依賴;CI build/test 時間增加(C/C++ 編譯)。
  - `plans/v0.3.0.md` M3 之解碼整合照此路線執行。
- 補記(2026-12-17,T4 HLS 原型,`spike-formats/`):
  - m3u8 解析(master/media、BANDWIDTH 選台、相對/root-relative URI、
    EXT-X-KEY/MAP/BYTERANGE 偵測)與 MPEG-TS audio-only 解多工
    (PAT/PMT → 音訊 PID → PES 重組 → ES)實作完成;單元測試 10/10。
  - 真實電台 e2e 通過:BBC Radio 4 48k(HE-AAC mp4a.40.5 經 TS 封裝,
    SBR 核心 22050Hz → 輸出 44100Hz)、FIP(AAC-LC 經 TS、root-relative
    區段 URI)— master → variant → 段 → TS → ES → FDK 全鏈路驗證。
  - fMP4(AU-008.F4):init section + media section 串接可由 symphonia
    isomp4 直接解碼(ffmpeg empty_moov 分段 fixture 驗證)→ **F4 本版
    含**;M3 主線整合時再以真實 fMP4 電台覆驗。

---

## ADR-003:UI 不顯示技術名詞 — 用戶友善文字政策

- 日期:2026-12-18
- 狀態:accepted
- 脈絡:使用者要求「UI 不顯示 codec 資訊,並改善 UX 提供用戶友善介面,
  不要出現技術導向的名詞」。盤點後技術名詞散見多處:清單列 pill badge
  (MP3·128k,UI-006.F2)、播放列副標(UI-002.F4)、搜尋結果欄位
  (codec/bitrate/clickcount,SR-001.F2)、系統匣 tooltip、錯誤提示
  (DNS/TLS/HTTP,AU-006.F3)、編輯器「URL」標籤與過時格式注意事項、
  設定「關於」技術棧行。codec 顯示管線(AU-009.F4:`codec_display` →
  `Event::Codec` → `codec_now`)僅供 UI 顯示而存在。
- 決策(2026-12-18 使用者定案,範圍為全部友善化):
  1. 橫切原則立為新 spec **UI-008**(用戶友善文字):用戶可見文字不得
     出現 codec 名稱、位元率/取樣率、ICY/HLS/m3u8、DNS/TLS/HTTP、「URL」
     字樣、程式語言/函式庫名;技術細節僅進日誌(英文,章程第 7 條)。
     資料來源專有名詞(radio-browser.info)與網址格式示例(http(s)://)
     不在此限。
  2. 播放列無曲目時僅顯示電台名稱(UI-002.F6 取代 F4;AU-005.F6 取代
     F2);清單列徽章改顯示**類型標籤**(UI-006.F7 取代 F2);搜尋結果
     僅留名稱+標籤、移除點擊數(SR-001.F8 取代 F2);錯誤提示改日常中文
     (AU-006.F4 取代 F3);編輯器標籤日常化、移除過時格式注意事項
     (UI-003.F1 修訂);設定「關於」移除技術棧行。
  3. **AU-009.F4 退役**:codec 顯示名不再有任何 UI 出口;探測資訊僅進
     日誌;`codec_display`/`Event::Codec`/`codec_now` 顯示管線一併移除。
     解碼路由(F1–F3)與授權紀律(N1)不受影響。
  4. **資料模型不變**:codec/bitrate 欄位保留(LI-001.F1);SR-002.F9
     可播性過濾仍依賴 codec 欄位。僅隱藏顯示層,不動資料層與同步邏輯。
- 後果:
  - 舊條款退役(UI-002.F4、UI-006.F2、SR-001.F2、AU-005.F2、
    AU-006.F3、AU-009.F4),ID 永不重用;新條款 UI-008.F1–F3、
    UI-002.F6、UI-006.F7、SR-001.F8、AU-005.F6、AU-006.F4。
  - 使用者無法再從介面得知電台格式/音質;疑難排解依賴日誌(含完整
    技術細節)。取捨:一般用戶不接觸技術名詞優先(本 ADR 目的)。
  - 清單列徽章自 codec/位元率改為類型標籤 — 無標籤的電台列不再有徽章
    (版面更簡潔,屬預期)。
