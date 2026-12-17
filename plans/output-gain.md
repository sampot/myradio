# Plan: AU-002 音量/靜音立即生效(輸出端增益)

> Status: done | Spec: [AU-002](../specs/audio/AU-002-volume.md) | ADRs: none
> A plan describes **how**, and adds no requirements; new behavior means
> changing the spec first.

## Scope

Requirements covered by this plan:

| Requirement | Level | This round |
|---|---|---|
| AU-002.F1 | MUST | implement(增益套用位置:解碼端 → 輸出端) |
| AU-002.N1 | MUST | implement(與緩衝水位無關、≤100 ms 生效) |
| AU-002.F2 | MUST | 不動(已 done) |

## Hard-constraint self-check (AGENTS.md "Hard constraints")

| Clause | Answer |
|---|---|
| 1. Spec 為需求唯一來源 | 先修訂 AU-002(F1/N1)再實作 |
| 2. 嚴格 TDD | 先寫 `au_002_n1_output_gain_applied_per_callback`  seeing RED,再實作到 GREEN |
| 3. ID 永不重編或重用 | 條款 IDs 不變(F1/N1 原地修訂,無退役) |
| 4. 放寬章程須先立 ADR | 不涉及 |
| 5. 全 repo 繁體中文 | 文件/UI 繁中;日誌英文 |
| 6. commit 前品質 gate | cargo test + clippy -D warnings |
| 7. 語言分工 | UI 字串不變;無新日誌 |

## Design

- Affected modules / packages:
  - `src/audio/output.rs`:新增 `pull_with_gain`(pull 緩衝 + 即時讀取共享
    gain 縮放,可測試接縫);`start_stream` 的 cpal callback 改呼叫它,
    簽名多收一個 `GainRef`。
  - `src/audio/decode.rs`:`run()` 移除 `gain` 參數與每封包縮放(緩衝區改
    存原始取樣);模組文件更新。
  - `src/audio/engine.rs`:`try_start_output` 傳入 `self.gain.clone()`;
    `start_session` 不再把 gain 給解碼緒。引擎仍擁有 gain 原子
    (`apply_gain` 不變,消費端由解碼緒換成輸出 callback)。
  - 呼叫端同步:`examples/soak.rs`、`tests/watermark.rs`、`tests/hls_e2e.rs`、
    `decode.rs` 測試的 `run_fixture` 移除 gain 引數;刪除已被輸出端測試
    取代的 `gain_applied_in_run_loop`。`spike/` 勿動(章程)。
- Public interface or data-format changes:`output::start_stream` 簽名
  (+GainRef)、新增 `output::pull_with_gain`、`decode::run` 簽名(-GainRef)。
  皆 crate 内部,無外部 API/資料格式影響。
- New dependencies:無。
- Alternatives and trade-offs:
  - A. 輸出端增益(本計畫):change ≤1 callback 生效;代價是 callback 內
    一次 atomic load + 縮放(可忽略)。語意最單純,緩衝區恆為原始取樣。
  - B. gain 變更時重寫緩衝區(線性縮放既有取樣):需給 AudioBuffer 新的
    可變 API 與解碼緒推送間的競態處理,複雜且語意模糊(靜音=清空?)。
    否決。
  - 雙重套用(解碼端+輸出端都乘)會產生 g²,明確排除——解碼端必須移除。

## Test strategy

| Requirement | Test | Type |
|---|---|---|
| AU-002.F1/N1 | `au_002_n1_output_gain_applied_per_callback`(output.rs:預填緩衝 → unity 直通 → 靜音立即歸零 → 25% 立即縮放) | unit |
| AU-002.F1(回歸) | 既有 `run_mp3/aac_lc/opus_fixture_e2e`、`decode_throttles_at_high_watermark`、`volume_and_mute_update_gain` 續綠 | unit/e2e |

## Tasks

- [x] T1 (AU-002.F1/N1) RED:output.rs 新增測試(引用尚未存在的 `pull_with_gain`)
- [x] T2 (AU-002.F1/N1) GREEN:`pull_with_gain` + `start_stream` 接 gain;
      `decode::run` 移除 gain;engine 接線;五個呼叫端同步;刪舊測試
- [x] T3 Verify:cargo test 全綠 + clippy 零警告
- [x] T4 write-back:spec `impl: done`、Acceptance 勾選、Status & gaps、
      CHANGELOG [Unreleased] 修復條目、本 plan Status

## Verify

```bash
cargo test
cargo clippy -p myradio --all-targets -- -D warnings
```

## Risks

- cpal callback(音訊即時緒)新增 atomic load + 縮放:Relaxed atomic、無
  配置/鎖,即時安全(既有 `buffer.pull` 已是更重的 mutex)。
- `g != 1.0` 捷徑跳過縮放:unity 時取樣本就無須縮放,無語意差異。
- HLS 高水位(~20 s 緩衝)下本修正讓音量立即生效,但**播放延遲本身仍
  ~20 s**——属 AU-008 範疇,不在本 plan。
