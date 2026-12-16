# v0.1.0 發版清單

**狀態:已發布(2026-12-17)** — https://github.com/sampot/myradio/releases/tag/v0.1.0

狀態圖例:✅ 已完成 · ⏳ 進行中 · ⬜ 待辦 · ⛔ 受阻

## 1. 品質閘門

- ✅ 單元測試全過(`cargo test`,52+ passed / 0 failed)
- ✅ `cargo clippy -p myradio --all-targets -- -D warnings` 零警告
- ✅ 端對端測試(`--ignored`):真實電台播放、ICY metadata、live 搜尋
- ✅ **1 小時連續播放 soak**(2026-12-16 通過:3600 s、720 次健康檢查、
  0 次重連、無 panic、結尾 Playing;`MYRADIO_SOAK_SECS=3600 cargo test -p myradio soak -- --ignored`)
- ✅ 記憶體/CPU 對照 NFR-01(idle):release build RSS **103 MB** < 200 MB、
  idle CPU 0%;debug soak 期間 RSS 35 MB 無成長。
  播放中 CPU < 5% 留待手動驗收(需操作 UI 播放串流)
- ⬜ macOS 手動驗收走查(見 §4)

## 2. 里程碑收尾

- ✅ M0 spike、M1 MVP、M2(搜尋/系統匣/快捷鍵)、M3(設定/圖示/打包/文件)
- ✅ PLAN.md 任務核對:M0–M3 全數勾選(T3.9 待 soak)
- ⬜ SPEC §9 DoD 逐條勾選並簽屬日期
- ⬜ v0.2 backlog 從 PLAN.md §7 拆 issue(有 remote 後)

## 3. 打包驗證

- ✅ macOS `.app`+`.dmg` 本機建置、掛載、直接啟動通過
- ⬜ **Linux 打包實測**(需 Ubuntu 環境或等 CI 首跑):`.deb` 安裝→啟動、
  AppImage `--appimage-extract-and-run` 啟動
- ⬜ **Windows 打包實測**(需 windows runner 或本機):installer.nsi 建置→
  安裝→解除安裝殘留檢查
- ⬜ release.yml 首次實跑(見 §5 — 需要 remote)

## 4. macOS 手動驗收(SPEC §9 抽樣)

- ⬜ 冷啟動 < 2 秒、idle 記憶體 < 200 MB
- ⬜ 播放:MP3 + AAC 電台各一;播放列顯示曲目;中斷網路→自動重連計數
- ⬜ 搜尋→入庫→播放;已入庫顯示「已入庫」
- ⬜ 系統匣三狀態變色;關閉視窗→系統匣→叫回;「結束」真結束
- ⬜ 快捷鍵在視窗隱藏時全部可用(本機 Cmd+Alt+Space 被佔用→提示路徑)
- ⬜ 設定修改立即生效;重啟後持久化
- ⬜ 深/淺主題切換對比度正常
- ⬜ .dmg 安裝後首次開啟:右鍵→打開(未公證路徑)順暢

## 5. 發布動作(按順 sequencing)

- ⛔ **GitHub remote 尚未設定** — 所有 CI 從未實際跑過
  - ⬜ `gh repo create sampot/myradio --private --source=. --push`
    (或先 private,發版時轉 public — 自行決定能見度)
  - ⬜ 確認 ci.yml 三平台首跑綠燈
  - ⬜ 推一個 dry-run tag 驗證 release.yml(如 `v0.0.0-test` 後刪除)
- ⬜ soak 結果寫入本文件 §1
- ⬜ CHANGELOG.md:[Unreleased] 內容定稿、日期填上
- ⬜ `git tag v0.1.0 && git push --tags` → release.yml 自動產 draft
- ⬜ draft release 檢查:三平台 artifacts 齊、安裝包冒煙、notes 修正
- ⬜ 發布(draft → published)

## 6. 發版後

- ⬜ Homebrew tap formula(`tw.sampot.tap`?名字待定)指向 .dmg
- ⬜ README badge 驗證(CI/Release 狀態)
- ⬜ v0.2 規劃會:ffmpeg fallback、自動更新 lite、睡眠計時器
- ⬜ spike/、spike-gui/ 去留決定(歸檔或刪除 — 目前僅開發參考)

## 風險與已知缺口

| 項目 | 影響 | 緩解 |
|---|---|---|
| 未簽章/公證 | macOS Gatekeeper 擋、Windows SmartScreen 警告 | README+docs 指引;v0.2 評估憑證 |
| Linux/Windows 打包未實測 | release.yml 可能首跑失敗 | 發版前至少跑一次 CI dry-run |
| 無 remote/CI 歷史 | 三平台 build 依賴從未驗證 | §5 首項即建 remote |
| Cmd+Alt+Space 部分程式佔用 | 快捷鍵其一失效 | 已設計降級提示(FR-10) |