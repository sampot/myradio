# Plan: UI-006/UI-007/UI-001.F7/UI-002.F4 視覺美化(Spotify 風格)

> Status: done(手動驗收待跑)| Spec: [UI-006](../specs/ui/UI-006-visual-design-language.md)、[UI-007](../specs/ui/UI-007-station-covers.md)、[UI-001](../specs/ui/UI-001-main-window.md)、[UI-002](../specs/ui/UI-002-player-bar.md) | ADRs: none
> A plan describes **how**, and adds no requirements; new behavior means
> changing the spec first.

## Scope

Requirements covered by this plan:

| Requirement | Level | This round |
|---|---|---|
| UI-006.F1 設計令牌(深/淺 palette、圓角、間距) | MUST | implement |
| UI-006.F2 清單列卡片化 | MUST | implement |
| UI-006.F3 導航選取態 | MUST | implement |
| UI-006.F4 空狀態 | SHOULD | implement |
| UI-006.F5 動效(等化器、★、hover 過渡) | SHOULD | implement |
| UI-006.N1 動效不劣化 CPU | MUST | implement(測試) |
| UI-007.F1–F4 封面顯示/快取/fallback/非阻塞 | MUST | implement |
| UI-007.N1–N2 快取上限、逾時 | MUST/SHOULD | implement |
| UI-001.F7 左側導航邊欄 | MUST | implement |
| UI-002.F4 播放列新版面 | MUST | implement |

## Hard-constraint self-check (AGENTS.md "Hard constraints")

| Clause | Answer |
|---|---|
| 1 Spec 為需求唯一來源 | OK:本 plan 前先立 UI-006/UI-007 並修訂 UI-001.F7、UI-002.F4 |
| 2 嚴格 TDD | OK:純函式(tokens、hash→頭像、LRU)先 RED;純視覺部分手動驗收 + 邏輯單測 |
| 3 ID 永不重編或重用 | OK:UI-001.F2、UI-002.F1 以 [retired] 標記,新條用 F7/F4 |
| 4 放寬章程須先立 ADR | N/A:未放寬;SY-010.N2(3) 已允許 favicon 下載 |
| 5 全 repo 繁體中文 | OK:文件與 UI 字串繁中;不動「台」字慣例 |
| 6 commit 前品質 gate | OK:每 commit 前 cargo test + clippy -D warnings |
| 7 語言分工 | OK:UI 繁中、tracing 英文 |

## Design

- Affected modules:
  - `src/ui/theme.rs`:擴充為 `Palette`(dark/light)+ 全域 `Visuals`
    施加(圓角、捲動條、slider);收編散落硬編碼色。
  - `src/app.rs`:`TopBottomPanels` → 左 `SidePanel`(導航)+ 底部播放列;
    `Tab` 列舉沿用,導航繪製移至 station_list 或新 nav 模組。
  - `src/ui/station_list.rs`:移除 tab 列;列卡片化(自繪 Frame +
    interactive + hover + 封面 + pill badge)。
  - `src/ui/player_bar.rs`:新版面(三段式)。
  - `src/ui/covers.rs`(新):favicon 下載背景執行緒、磁碟快取
    (URL hash 檔名、50MB LRU)、`image` 解碼 → `egui::ColorImage` →
    `ctx.load_texture`(行程內 LRU ≤200)、字母頭像生成。
  - `src/ui/search_panel.rs`、`settings.rs`、`station_editor.rs`:套
    tokens(外观跟进,结构不动)。
- Public interface / data-format changes:無(不改 DB schema、config
  僅可能新增 cache 路徑慣例,無新欄位)。
- New dependencies:無(`image` 0.25 png/ico、`reqwest` blocking 已在)。
- Alternatives:pill tabs 取代側邊欄(使用者已選側邊欄);只做 tokens
  不動版面(已否决,scope 三層全做)。

## Test strategy

| Requirement | Test | Type |
|---|---|---|
| UI-006.F1 | `ui_006_f1_palette_dark_light_complete` | unit |
| UI-006.N1 | `ui_006_n1_no_repaint_when_idle`(動畫開關純函式) | unit |
| UI-007.F3 | `ui_007_f3_avatar_hash_deterministic`(hash→色/首字) | unit |
| UI-007.N1 | `ui_007_n1_cache_eviction_lru` | unit |
| UI-007.N2 | `ui_007_n2_timeout_marks_failure` | unit |
| UI-001.F7 / UI-002.F4 / 其餘視覺 | 手動驗收(深淺色×播放態矩陣) | manual |

## Tasks

分四階段,每階段獨立可驗收、可 commit(footer 帶 Spec: <ID>):

- [x] T1 (UI-006.F1) palette/tokens + 全域 Visuals;收編硬編碼色
      (palette/apply_tokens 落地並接進 app.rs;散落硬編碼色收編隨
      T3/T5/T6 各视图改動時進行)
- [x] T2 (UI-001.F7 + UI-006.F3) 左側導航邊欄 + 選取態
- [x] T3 (UI-006.F2/F4) 清單列卡片化(pill badge、hover、左豎條)+ 空狀態
- [x] T4 (UI-007.F1–F4, N1–N2) 封面系統:磁碟/行程快取、背景下載、
      字母頭像 fallback(image 依赖由 dev 提升為運行時;清單列已接)
- [x] T5 (UI-002.F4 + UI-006.F5) 播放列新版面 + LIVE 徽章 + 等化器
- [x] T6 (UI-006.F1) 搜尋面板/設定/編輯器套用 tokens(語意色收編
      theme::semantic;preset 色票與執行期依賴除外)
- [x] T7 write-back:各 spec `impl`、Acceptance 勾選、Status & gaps、
      specs/README 索引狀態(手動驗收項目保留未勾,待使用者跑 GUI)

## Verify

```bash
cargo test
cargo clippy -p myradio --all-targets -- -D warnings
```

外加手動冒煙:深/淺色 × 有/無封面 × 停止/播放/緩衝/錯誤。

## Risks

- 等化器動畫持續重繪 → N1 限制:僅播放中、≤30fps;必要時降為 15fps。
- favicon 來源品質不一(大圖、SVG 不在 image png/ico 支援)→ 解碼失敗
  一律走 F3 fallback;SVG 不解碼。
- 侧边欄在 720×480 最小視窗下壓縮清單區 → 邊欄固定 ~200px,清單
  ≥520px 可用;不做收合(超出 scope)。
- CJK 字母頭像字型:沿用專案既有 egui 字型路徑,不新增依賴(UI-006 Q2)。