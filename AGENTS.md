# AGENTS.md — MyRadio

> 給 AI agent 與開發者的專案章程。流程細節見 `specs/PROCESS.md`。

## 專案概述

MyRadio — 純 Rust(egui/eframe)跨平台桌面網路電台播放器,無帳號、無遙測。
資料庫落地本地(SQLite),搜尋離線可用。需求來源 of truth:`specs/`。

## 常用指令

```bash
cargo test                                              # 全部單元測試
cargo clippy -p myradio --all-targets -- -D warnings    # commit 前必過,零警告
cargo build --release                                   # 發布前 build
cargo run --example gen_rb_seed                         # 重產生內建初始資料庫(發布前)
```

## Spec-Driven Development

- **無 spec、無行為程式碼**:新功能/行為變更先寫或改 `specs/` 條款
  (模板 `specs/_templates/spec.md`),proposal → accepted 後才實作。
- **流程**:Specify → Clarify → Plan → Implement(strict TDD)→ Verify → Sync,
  見 `specs/PROCESS.md`。
- **追溯**:測試標註 `// spec: AU-003.F1` 或以 `au_003_f1_<behavior>` 命名;
  commit footer 帶 `Spec: <ID>`、`Plan: plans/<...>.md`。
- **Write-back**:實作完成後更新 spec 的 `impl`、Acceptance 勾選、Status & gaps。
- 計畫寫 `plans/`(描述 **how**,不加需求);技術參考寫 `docs/`。

## Hard constraints(章程)

放寬任何一條必須先在 `docs/DECISIONS.md` 立 ADR(append-only)。

1. **Spec 為需求唯一來源**:無 spec、無行為程式碼。根目錄 `SPEC.md` 僅為
   概覽與入口,需求明細以 `specs/` 為準。
2. **嚴格 TDD**:任何實作前先看到測試 RED;一次一個 requirement ID;
   絕不為了變綠而弱化斷言。
3. **ID 永不重編或重用**:條款退役保留本文並標 `[retired; see <ID>]`;
   舊 `FR-NN`/`NFR-NN`(SPEC.md v0.2)已退役,對照表見 `specs/README.md`。
4. **放寬章程須先立 ADR**(`docs/DECISIONS.md`)。
5. **全 repo 繁體中文**:OpenCC s2tw 轉換;「台」字沿用 commit 92c893f
   慣例,不過度轉換(勿改成異體字)。
6. **commit 前品質 gate**:`cargo test` 全綠 +
   `cargo clippy -p myradio --all-targets -- -D warnings` 零警告。
7. **語言分工**:UI 字串與文件為繁體中文;日誌(tracing)為英文。

## 結構速覽

| 路徑 | 內容 |
|---|---|
| `src/audio/` | 串流/解碼/緩衝/輸出/重連/循環偵測(AU-*) |
| `src/library/` | 電台庫 repo 與 SQLite(LI-*) |
| `src/search/` | 本地鏡像 localdb、同步 sync、seed、RB client(SR-*) |
| `src/ui/` | egui 視圖(UI-*) |
| `src/app.rs` | UI 狀態機與編排 |
| `specs/` | 需求 of truth(見上) |
| `plans/` | 工作計畫(how) |
| `docs/` | 架構、格式矩陣、發布文件、ADR |
| `spike/`、`spike-gui/` | M0 驗證用,不進主線,勿改 |