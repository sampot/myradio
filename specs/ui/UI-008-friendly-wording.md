---
id: UI-008
title: 用戶友善文字(不顯示技術名詞)
domain: ui
status: accepted
impl: done
sources: [使用者要求(2026-12-18), ADR-003, AGENTS.md Hard constraints(第 5/7 條)]
---

# UI-008 用戶友善文字(不顯示技術名詞)

## Summary

解決「一般使用者看到看不懂技術名詞」的問題:所有用戶可見文字使用日常
中文,技術細節僅進日誌(英文,章程第 7 條)。本檔為橫切原則;各處具體
版面由專條定案:播放列 UI-002.F6、清單列 UI-006.F7、搜尋結果
SR-001.F8、曲目顯示 AU-005.F6、錯誤文字 AU-006.F4、編輯器標籤
UI-003.F1。資料模型不受影響:codec/bitrate 欄位保留(LI-001.F1;
SR-002.F9 可播性過濾仍依賴 codec 欄位),僅隱藏顯示層。

## Requirements

### Functional requirements

- **UI-008.F1**(MUST)任何用戶可見文字(主視窗、清單列、播放列、搜尋
  面板、對話框、設定頁、系統匣選單與 tooltip、錯誤提示)不得出現下列
  技術名詞:codec 名稱(MP3、AAC、AAC+、Opus、Vorbis、FLAC 等)、位元率/
  取樣率數字與單位(kbps、k、Hz)、通訊協定與容器名稱(ICY、HLS、m3u8、
  ADTS、MPEG-TS)、網路錯誤術語(DNS、TLS、SSL、HTTP 狀態碼)、「URL」
  字樣、程式語言/函式庫/框架名稱(Rust、egui、eframe、symphonia、cpal
  等)。技術細節僅得出現於日誌(英文)。資料來源專有名詞(radio-browser
  .info)與網址格式示例(http://、https://)不在此限。
- **UI-008.F2**(MUST)向使用者解釋原因時以描述現象的日常中文為之
  (「無法連線到電台伺服器」「連線安全問題」),不使用技術原因名稱;
  錯誤文字定案見 AU-006.F4。
- **UI-008.F3**(MUST)電台編輯器的標籤與輸入提示使用日常語言(見
  UI-003.F1);不顯示格式支援注意事項 — 格式支援屬程式內部事項,失敗時
  由 AU-006 錯誤提示與 SY-007 格式矩陣涵蓋。

### Non-functional requirements

- 無。

## Acceptance

- [x] `rg` 掃描:用戶可見字串無 F1 禁詞(codec 名稱、DNS/TLS/HTTP、
      「URL」、函式庫名等)— UI-008.F1(2026-12-18:src/ui、tray、app
      用戶字串掃描乾淨;僅餘資料層欄位與日誌)
- [x] AU-006.F4 錯誤文字單元測試綠(`au_006_f4_*`)— UI-008.F2
- [x] 手動驗收:播放列(無 codec/位元率)、清單列(類型標籤徽章)、搜尋
      結果(僅名稱+標籤)、編輯器(無格式注意事項)、設定「關於」(無
      技術棧)、系統匣 tooltip(無 codec/位元率)— UI-008.F1/F3
      (2026-12-18 使用者確認通過)

## Status & gaps

- 已實作(2026-12-18,plans/friendly-wording.md):播放列
  `player_titles_of`/`now_playing_text_of`(UI-002.F6/AU-005.F6)、清單列
  `tag_badge`(UI-006.F7)、搜尋 `result_meta`(SR-001.F8)、錯誤文字
  `stream_err::message`(AU-006.F4)、編輯器/設定文字;codec 顯示管線
  (`codec_display`/`Event::Codec`/`codec_now`)移除。手動驗收通過
  (2026-12-18,使用者確認)。

## Open questions

- 無(2026-12-18 使用者定案:範圍為**全部友善化** — codec/位元率、錯誤
  訊息、URL 字樣、「關於」技術棧、搜尋點擊數;播放列無曲目時只顯示電台
  名稱;清單列徽章改顯示類型標籤;搜尋結果只留名稱+標籤)。

## Related

- Specs:UI-002.F6(播放列)、UI-006.F7(清單列)、SR-001.F8(搜尋結果)、
  AU-005.F6(曲目顯示)、AU-006.F4(錯誤文字)、UI-003.F1(編輯器標籤)、
  LI-001.F1(資料欄位保留)、SR-002.F9(codec 過濾保留)
- Charter:AGENTS.md Hard constraints(第 5 條全 repo 繁體中文;第 7 條
  UI 繁中/日誌英文)
- ADRs:ADR-003(用戶友善文字政策)