# Plan: UI-008 用戶友善文字(不顯示技術名詞)

> Status: in progress | Spec: [UI-008](../specs/ui/UI-008-friendly-wording.md) | ADRs: ADR-003
> A plan describes **how**, and adds no requirements; new behavior means
> changing the spec first.

## Scope

Requirements covered by this plan:

| Requirement | Level | This round |
|---|---|---|
| UI-008.F1 | MUST | implement(禁詞掃描 + 各處落地) |
| UI-008.F2 | MUST | implement(經 AU-006.F4) |
| UI-008.F3 | MUST | implement(經 UI-003.F1) |
| UI-002.F6 | MUST | implement(播放列無 codec 副標) |
| UI-006.F7 | MUST | implement(清單列類型標籤徽章) |
| SR-001.F8 | MUST | implement(搜尋結果僅名稱+標籤) |
| AU-005.F6 | MUST | implement(無曲目僅電台名) |
| AU-006.F4 | MUST | implement(錯誤提示日常中文) |
| UI-003.F1(修訂) | MUST | implement(編輯器標籤日常化) |
| AU-009.F4(retired) | — | 移除顯示管線(`codec_display`/`Event::Codec`/`codec_now`) |

## Hard-constraint self-check (AGENTS.md "Hard constraints")

| Clause | Answer |
|---|---|
| 1 Spec 為需求唯一來源 | 本輪先改 specs(UI-008 新立 + 6 檔修訂)再實作;SPEC.md 無涉 |
| 2 嚴格 TDD | 每個可測條款先 RED 後 GREEN;純函數測試 + 手動驗收 |
| 3 ID 永不重編或重用 | 退役條款保留本文標 `[retired; see <ID>]`;新 ID 接續最大號 |
| 4 放寬章程須先立 ADR | 無放寬;ADR-003 記錄產品決策 |
| 5 全 repo 繁體中文 | UI 字串與文件繁中;「台」沿用慣例 |
| 6 commit 前品質 gate | `cargo test` + `cargo clippy -p myradio --all-targets -- -D warnings` |
| 7 語言分工 | UI 字串繁中;日誌(tracing)英文 — 技術細節僅進日誌 |

## Design

- Affected modules:
  - `src/audio/stream_err.rs` — `message()` 改 F4 定案文字;測試更新。
  - `src/app.rs` — `player_titles()`/`now_playing_line()` 移除 codec 降級;
    移除 `codec_now` 欄位與 `Event::Codec` 處理;編輯器錯誤文字、自愈提示
    文字「串流 URL」→「電台網址」。
  - `src/audio/mod.rs` — 移除 `Event::Codec` variant。
  - `src/audio/engine.rs` — `Ctrl::Ready` 不再轉發 codec;移除 emit。
  - `src/audio/decode.rs` — 移除 `codec_display()` 與其測試(AU-009.F4
    retired);`Ctrl::Ready` 移除 `codec` 欄位;探測資訊僅 tracing(既有)。
  - `src/ui/station_list.rs` — `codec_badge()` → `tag_badge()`(前 3 個
    標籤、空值);清單列徽章內容改標籤;測試更新。
  - `src/ui/search_panel.rs` — 結果列 meta 僅標籤(移除 codec/bitrate/
    clickcount);抽出純函數供測試。
  - `src/ui/station_editor.rs` — 標籤「URL」→「串流網址」、提示去
    MP3/AAC、移除過時格式注意事項。
  - `src/ui/settings.rs` — 「關於」移除技術棧行。
  - `src/ui/player_bar.rs` — 註解更新(F4 → F6);邏輯隨 `player_titles`
    自動生效(meta 空 → 僅名稱)。
- Public interface or data-format changes: 內部 `Event`/`Ctrl` enum 移除
  codec 欄位/variant;資料庫 schema 與 LI-001.F1 欄位**不變**。
- New dependencies: 無。
- Alternatives and trade-offs: 保留 codec 顯示管線但不用 — 否(dead code、
  死欄位觸發 clippy -D warnings);移除乾淨(ADR-003 決策 3)。

## Test strategy

| Requirement | Test | Type |
|---|---|---|
| AU-006.F4 | `au_006_f4_messages_are_friendly`(各分類定案文字) | unit |
| AU-005.F6 / UI-002.F6 | `au_005_f6_player_titles_no_track_name_only`(無曲目僅名稱) | unit |
| UI-006.F7 | `ui_006_f7_tag_badge_text`(前 3 個/空/無標籤) | unit |
| SR-001.F8 | `sr_001_f8_result_meta_tags_only` | unit |
| UI-008.F1 | `rg` 禁詞掃描 src/ui + 用戶字串 | scan + manual |
| UI-008.F3 / UI-003.F1 | 編輯器/設定手動驗收 | manual |

TDD 順序(一次一個 ID):AU-006.F4 → AU-005.F6/UI-002.F6 →
UI-006.F7 → SR-001.F8 → UI-008.F1/F3(純文字落地 + 管線移除 + 掃描)。

## Tasks

- [ ] T1 (AU-006.F4) `stream_err.rs` 新測試 RED → `message()` GREEN
- [ ] T2 (AU-005.F6/UI-002.F6) `player_titles`/`now_playing_line` 測試 RED
      → 實作 GREEN;移除 `codec_now`/`Event::Codec` 管線(app/engine/
      audio mod/decode;含 AU-009.F4 退役清理)
- [ ] T3 (UI-006.F7) `tag_badge` 測試 RED → 清單列 GREEN;移除
      `codec_badge`
- [ ] T4 (SR-001.F8) 搜尋結果 meta 測試 RED → GREEN
- [ ] T5 (UI-008.F1/F3) 編輯器/設定/自愈文字落地;`rg` 禁詞掃描
- [ ] T6 write-back:spec `impl`、Acceptance 勾選、Status & gaps、
      README 索引、CHANGELOG

## Verify

```bash
cargo test
cargo clippy -p myradio --all-targets -- -D warnings
```

## Risks

- 移除 `Event::Codec` 管線觸及 engine/decode 測試 — 以既有測試全綠為準,
  不弱化斷言;`codec_display` 測試隨條款退役一併移除(其測試標
  `// spec: AU-009.F4`)。
- 清單列無標籤時無徽章 — 版面留白屬預期(ADR-003 後果)。