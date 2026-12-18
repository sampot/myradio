# Plan: UI-009 小型播放器面板

> Status: done | Spec: [UI-009](../specs/ui/UI-009-compact-player-panel.md) | ADRs: none
> A plan describes **how**, and adds no requirements; new behavior means
> changing the spec first.

## Scope

Requirements covered by this plan:

| Requirement | Level | This round |
|---|---|---|
| UI-009.F1 | MUST | implement |
| UI-009.F2 | MUST | implement |
| UI-009.F3 | MUST | implement |
| UI-009.F4 | MUST | implement |

## Hard-constraint self-check (AGENTS.md "Hard constraints")

| Clause | Answer |
|---|---|
| 1. Spec 為需求唯一來源 | OK — 先立 UI-009(proposal→accepted,Open questions 全數定案),並修訂 UI-001.F1/UI-002.F6 交叉引用 |
| 2. 嚴格 TDD | OK — 每個 F 先寫 RED 測試(config/PanelMode/圖示幾何),UI 繪製部分以純函數+手動驗收(沿用 UI-002 模式) |
| 3. ID 永不重編或重用 | OK — 新 ID UI-009;不改既有編號 |
| 4. 放寬章程須先立 ADR | N/A — 未放寬任何章程条款;UI-001.F1 最小尺寸豁免寫進 spec 條款本身 |
| 5. 全 repo 繁體中文 | OK — spec/plan/UI 字串繁體中文;日誌英文 |
| 6. commit 前品質 gate | OK — cargo test 全綠 + clippy 零警告才 commit |
| 7. 語言分工 | OK — UI 字串繁中、tracing 英文 |

## Design

- Affected modules:
  - `src/config.rs`:新增 `panel_mode: String`("full" | "mini";預設
    "full";sanitize 非法值回落 "full")。
  - `src/app.rs`:`PanelMode` 枚舉(parse/as_str/toggle);`MyRadioApp`
    新增 `panel_mode` 欄位;`set_panel_mode()` 發送 viewport 指令
    (`Resizable`/`InnerSize`/`MinInnerSize`/`MaxInnerSize`/`Maximized`,
    egui-winit 0.38 執行期支援已確認)+ 持久化;`track_window()` 僅在
    完整 UI 模式記錄幾何(小型尺寸不污染持久化);`ui()` 於小型模式只
    繪製 `mini_player::draw`。
  - `src/ui/mini_player.rs`(新):小型面板視圖 — 狀態五態列、電台名/
    節目名(截斷)、transport、音量+靜音、返回按鈕;重繪節流同
    UI-006.N1。
  - `src/ui/player_bar.rs`:右段新增「小型面板」切換按鈕(UI-002.F6
    修訂)。
  - `src/ui/icons.rs`:新增 `Icon::Compact`(PiP:視窗輪廓+右下填充
    小矩形)/`Icon::Expand`(四角括號)幾何+繪製+測試。
    (原設計為向內/向外箭頭,手動驗收改為 PiP/角標 — 見 spec 修訂記載)
  - `src/main.rs`:小型模式啟動時視窗初始尺寸/min/max 直接用小型值
    (避免先開大再縮的閃動)。
  - `docs/ARCHITECTURE.md` §設定檔、`CHANGELOG.md`、`specs/README.md`
    索引:同步文件。
- Public interface or data-format changes:config.json 新增 `panel_mode`
  欄位(serde default → 舊檔相容)。
- New dependencies:無(egui 0.38 ViewportCommand 既有能力)。
- Alternatives:獨立第二視窗(eframe 多視窗受限、系統匣/快捷鍵/持久化
  都要改)— 已否決(UI-009 Q1);全域快捷鍵切換 — 已否決(Q2)。

## Test strategy

| Requirement | Test | Type |
|---|---|---|
| UI-009.F4 | `ui_009_f4_panel_mode_defaults_and_sanitize`(config.rs) | unit |
| UI-009.F1 | `ui_009_f1_panel_mode_parse_toggle_as_str`(app.rs) | unit |
| UI-009.F2 | `ui_009_f2_compact_and_expand_icons`(icons.rs 幾何契約) | unit |
| UI-009.F3 | 文字規則重用 `player_titles_of`(既有測試);繪製 Handled | 手動驗收 |
| 全部 | 切換不中斷播放/幾何恢復/重啟記憶 | 手動驗收 |

## Tasks

- [x] T1 (UI-009.F4) config `panel_mode`:RED 測試 → 實作欄位+default+sanitize → GREEN;更新 ARCHITECTURE.md §設定檔
- [x] T2 (UI-009.F1) `PanelMode` 枚舉 + app 狀態 + `set_panel_mode` viewport 指令 + `track_window` 門控 + main.rs 小型啟動:RED 測試 → 實作 → GREEN
- [x] T3 (UI-009.F2) `Icon::Compact`/`Icon::Expand` 幾何:RED 測試 → 實作 → GREEN;播放列按鈕 + 檢視選單項目
- [x] T4 (UI-009.F3) `src/ui/mini_player.rs` 視圖 + `app.ui()` 分支
- [x] T5 Verify:`cargo test` + `clippy -D warnings`(綠);手動驗收
      (使用者)— 2026-12-18 確認通過(含圖示重設計與音量間隔修訂)
- [x] T6 write-back:UI-009 `impl`/Acceptance/Status & gaps、README 索引、CHANGELOG、plan checkboxes;commit(footer `Spec: UI-009`、`Plan: plans/ui-009-compact-panel.md`)

## Verify

```bash
cargo test
cargo clippy -p myradio --all-targets -- -D warnings
```

## Risks

- 執行期 viewport 縮放跨平台行為(macOS/Windows/Linux WM 對
  min/max/InnerSize 指令的即時性):實作後三平台手動驗收;Linux 部分
  WM 可能延遲生效 — 可接受(面板內容為固定版面,不受視窗瞬間尺寸影響)。
- 小型模式下 maximize 按鈕:以 `Resizable(false)` 處理;極少見平台若不
  生效,內容版面固定不破版。