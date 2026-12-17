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