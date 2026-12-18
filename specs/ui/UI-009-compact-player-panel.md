---
id: UI-009
title: 小型播放器面板
domain: ui
status: accepted
impl: done
sources: [使用者需求(2026-12-18), UI-001, UI-002, SY-003]
---

# UI-009 小型播放器面板

## Summary

解決「邊做其他事邊聽電台」的可感知性:主視窗在同一視窗內切換為小型
播放器面板,只顯示當前電台、節目名稱、狀態、播放控制與音量,一鍵於
完整 UI ↔ 小型面板間切換,且模式跨重啟記憶。明確不作的:獨立第二
視窗、全域快捷鍵切換(2026-12-18 定案不做)、面板內封面顯示。

## Requirements

### Functional requirements

- **UI-009.F1**(MUST)同一視窗模式切換:完整 UI / 小型面板兩種狀態
  互斥(toggle)。小型面板模式下視窗為固定小尺寸(~360×170,不可
  拖曳調整、可移動),只繪製小型播放面板(F3);UI-001.F1 的最小尺寸
  於此模式不適用。切回完整 UI 時視窗恢復進入小型面板前的大小/最大化
  狀態 — 小型尺寸不得污染持久化的視窗幾何(SY-003.F3)。
- **UI-009.F2**(MUST)切換入口(兩者同語義、皆為 toggle):① 播放列
  右段「小型面板」切換按鈕(向量圖示,繪製規則見 UI-002.F5);
  ② 「檢視」選單的「小型面板」項目(selectable-label,顯示目前模式)。
  不提供全域快捷鍵(2026-12-18 定案)。
- **UI-009.F3**(MUST)小型面板內容:① 當前電台名稱 + 節目名稱(文字
  規則同 UI-002.F6/AU-005.F6:無曲目僅顯示名稱、停止時「未在播放」;
  超寬截斷);② 五態狀態指示(triple 編碼同 UI-002.F3:圖示+文字+
  顏色;錯誤態含 [重試]);③ 播放控制 ⏮ ⏯/⏸ ⏭(語義同 AU-001,向量
  圖示同 UI-002.F5);④ 細款音量滑桿 + 靜音按鈕(AU-002);⑤ 「返回
  完整 UI」按鈕。播放/緩衝中重繪節流同 UI-006.N1(≤30fps)。
- **UI-009.F4**(MUST)模式持久化:面板模式寫入 JSON 設定檔
  (SY-003.F3;格式見 docs/ARCHITECTURE.md §設定檔),重啟後直接以
  上次模式開啟 — 小型面板模式啟動時視窗即以小型尺寸開啟,且持久化的
  視窗幾何仍記錄完整 UI 幾何。

### Non-functional requirements

- 無。

## Acceptance

- [x] 單元:config `panel_mode` 預設 "full"、非法值回落 "full"、
      roundtrip 保留(`ui_009_f4_*`,config.rs)
- [x] 單元:PanelMode parse/toggle/as_str 與 config 字串互通(`ui_009_f1_*`,app.rs)
- [x] 單元:小型面板切換圖示幾何(PiP 視窗輪廓/四角括號,
      `ui_009_f2_*`,icons.rs)
- [x] 手動驗收:播放列按鈕與「檢視」選單一鍵切換;小型面板內容齊備
      (電台/節目名稱、五態、⏮⏯⏭、音量/靜音、返回鍵);切回時視窗
      恢復原大小;切換期間播放不中斷;重啟後回到上次模式
      (2026-12-18 使用者確認)

## Status & gaps

- 已實作(2026-12-18,plans/ui-009-compact-panel.md):
  - F1:`PanelMode`(app.rs)+ `set_panel_mode` viewport 指令
    (Resizable/InnerSize/MinInnerSize/MaxInnerSize/Maximized;egui-winit
    0.38 執行期套用已確認);`track_window` 僅完整 UI 模式記錄幾何 →
    小型尺寸不污染持久化;切回恢復記錄幾何(無記錄回落 config)。
  - F2:播放列右段切換按鈕(player_bar.rs)+「檢視」選單項目;
     `Icon::Compact`(PiP:視窗輪廓+右下填充小矩形)/`Icon::Expand`
     (四角括號)向量幾何(icons.rs)。
  - F3:`src/ui/mini_player.rs` — 狀態五態(共用 `status_triple`)、
    電台/節目名稱(截斷)、transport(共用 `transport_button`)、
    音量/靜音、返回按鈕;重繪節流同 UI-006.N1。
  - F4:config `panel_mode`("full" | "mini",sanitize 回落 "full");
    小型模式啟動直接以小型尺寸開窗(main.rs)。
- 冒煙:`cargo run` 啟動 12s 無異常;`cargo test` 全綠 + clippy 零警告。
  手動驗收 2026-12-18 使用者確認通過。
- 修訂(2026-12-18,手動驗收意見):① 切換圖示由「向內/向外箭頭」
  改為 PiP 風格/四角括號(直覺性);② 小型面板音量鍵改 28×28 恆見
  圓角底+15px 圖示(原本貼邊過小、不易察覺),滑桿與靜音鍵留 16pt
  間隔(egui 0.38 Slider 依 `spacing().slider_width` 配置、會超出配置
  矩形,故以該值為矩形寬);③ 名稱/滑桿改 `scope_builder` 左對齊
  (egui 0.38 `Ui::put` 為置中版面)。皆屬 F2/F3 版面細節,無條款變更。

## Open questions

- Q1:小型面板形式?→ **已定案(2026-12-18,使用者確認)**:同一視窗
  切換模式;非獨立第二視窗(eframe 多視窗支援有限,且模式切換不需更動
  系統匣/快捷鍵/持久化結構)。
- Q2:切換入口?→ **已定案(2026-12-18)**:播放列按鈕 + 「檢視」選單
  項目;不加全域快捷鍵。
- Q3:面板內容範圍?→ **已定案(2026-12-18)**:電台名稱、節目名稱、
  ⏮⏯⏭、返回完整 UI 按鈕、五態狀態指示、音量滑桿+靜音;不含封面。
- Q4:重啟後是否記憶模式?→ **已定案(2026-12-18)**:持久化至 config,
  重啟回到上次模式。

## Related

- Specs: UI-001.F1(最小尺寸豁免)、UI-002.F3/F5/F6(狀態編碼/向量圖示/
  播放列版面)、AU-001(播放控制語義)、AU-002(音量)、AU-005.F6(曲目
  文字)、UI-006.N1(重繪節流)、SY-003.F3(持久化)
- Charter: AGENTS.md Hard constraints
- ADRs: none