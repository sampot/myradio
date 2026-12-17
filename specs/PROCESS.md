# MyRadio 開發流程(Spec-Driven Development)

> 本檔案定義需求的來源、流程階段與追溯規則。章程(Hard constraints)見
> 根目錄 `AGENTS.md`;決策記錄見 `docs/DECISIONS.md`(append-only)。

## 1. 來源 of truth

- **需求**:`specs/<domain>/<PREFIX>-NNN-<slug>.md`。每個條款有穩定 ID
  (`<PREFIX>-NNN.Fn` 功能、`<PREFIX>-NNN.Nn` 非功能)。無 spec、無行為程式碼。
- **設計/技術參考**:`docs/`(架構、格式矩陣、發布文件)。
- **計畫(怎麼作)**:`plans/`。plan 不加需求;新行為 = 先改 spec。
- 根目錄 `SPEC.md` 僅為概覽與入口,不再是需求明細。

## 2. 領域與前綴

| 目錄 | 前綴 | 範圍 |
|---|---|---|
| `specs/audio/` | AU | 串流管線:連線/重連、解碼/緩衝、ICY、循環自癒、音量、播放錯誤 |
| `specs/library/` | LI | 電台庫:CRUD、我的最愛、最近收聽、排序 |
| `specs/search/` | SR | 電台目錄:Radio Browser 搜尋、本地鏡像同步、內建初始資料 |
| `specs/ui/` | UI | 介面:主視窗、清單、播放列、編輯器、主題 |
| `specs/system/` | SY | 系統整合與橫切 NFR:系統匣、快捷鍵、設定、持久化、效能/可靠/隱私 |

領域表以 `specs/README.md` 為準;新領域先加入該表。

## 3. 流程階段

**Specify → Clarify → Plan → Implement(strict TDD)→ Verify → Sync**

1. **Specify**:新需求先寫 spec(`specs/_templates/spec.md`),status=`proposal`。
2. **Clarify**: unsettled 問題記在 spec 的 Open questions;定案後改 status=`accepted`。
   需求未定案前不實作。
3. **Plan**: 復雜或跨模組的工作寫 `plans/<slug>.md`(模板見
   `specs/_templates/plan.md`);含 hard-constraint self-check 與測試策略。
4. **Implement**:strict TDD — 每個條款先寫一個 seeing RED 的測試,再實作到
   GREEN,必要時 REFACTOR。一次一個 requirement ID;絕不為了變綠而弱化斷言。
5. **Verify**:`cargo test` 全綠 + `cargo clippy -p myradio --all-targets -- -D warnings`
   零警告(必要時 `cargo build --release`)。
6. **Sync(write-back)**:更新 spec 的 `impl` 狀態、Acceptance 勾選、
   Status & gaps;commit footer 帶 `Spec: <ID>`。

## 4. 追溯

- 測試引用條款:測試內註解 `// spec: AU-003.F1`,或測試名
  `au_003_f1_<behavior>`。新測試必要;改動舊測試時順手補上。
  (SDD 前的既存測試未逐一標註,於觸及時補。)
- commit footer:`Spec: <PREFIX>-NNN[.Fn]`、`Plan: plans/<...>.md`。
- grep 追溯:`rg -n "<PREFIX>-NNN" src tests`。無強制 checker script。

## 5. 狀態與生命週期

- status:`proposal` → `accepted` →(實作後)`impl: done|partial`。
- 條款退役:保留條款本文、標 `[retired; see <ID>]`,**ID 永不重用或重編**。
- 放寬章程規則:先在 `docs/DECISIONS.md` 立 ADR,再改動。

## 6. 常用指令

```bash
cargo test                                              # 全部單元測試(含 ignored 之外)
cargo clippy -p myradio --all-targets -- -D warnings    # commit 前必過,零警告
cargo build --release                                   # 發布前 build
cargo run --example gen_rb_seed                         # 重產生內建初始資料庫(發布前)
```

## 7. 專案約定

- 文件與 UI 字串:繁體中文(全 repo 約定,s2tw;「台」非「台」)。
- 日誌(tracing):英文。
- 版本與變更記錄:`CHANGELOG.md`(Keep a Changelog);號稱 SemVer。