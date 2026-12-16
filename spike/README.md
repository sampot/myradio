# M0 Spike — 音訊管線驗證

驗證 MyRadio [PLAN.md](../PLAN.md) §3 的 M0 里程碑:

```
網路串流 (reqwest) → ICY metadata 剝離 → symphonia 解碼 → 格式轉換 → 有界緩衝 → cpal 輸出
```

含:斷線重連(指數退避)、資源量測、WAV 存檔試聽。

## Build

```sh
cargo build -p spike
```

## Usage

```sh
# 探測模式:報告 headers / ICY metadata / 容器與 codec(不出聲)
cargo run -p spike -- --probe <URL>

# 播放 30 秒(MP3 電台)
cargo run -p spike -- --seconds 30 <URL>

# 某些伺服器 HTTP/2 下回應空白 → 强制 HTTP/1.1
cargo run -p spike -- --http1-only --seconds 30 <URL>

# 只解碼不出聲(測吞吐/CPU)
cargo run -p spike -- --no-audio --seconds 20 <URL>

# 存 WAV 試聽(16-bit PCM,device 格式)
cargo run -p spike -- --seconds 15 --dump-wav out.wav <URL>
```

## 測試電台(2026-12-16 經 Radio Browser API 確認 live)

| 格式 | 電台 | URL |
|---|---|---|
| MP3 320k 48kHz | Classic Vinyl HD (US) | `https://icecast.walmradio.com:8443/classic` ⚠️ 需 `--http1-only` |
| AAC 128k (ADTS) | Christmas FM (FI) | `https://xmas-node1.zip.wf/live.aac` |
| AAC 192k | France Info (FR) | `http://icecast.radiofrance.fr/franceinfo-hifi.aac` |
| AAC 320k | Radio Paradise (US) | `http://stream-uk1.radioparadise.com/aac-320` |

失效時用 Radio Browser API 重取:
`https://de1.api.radio-browser.info/json/stations/search?codec=MP3&hidebroken=true&order=clickcount&reverse=true&limit=5`

## 驗證矩陣(結果見 ../docs/M0-RESULTS.md)

- [x] MP3 電台播放(symphonia bundle-mp3)— walmradio 320k + KEXP 128k,10 分鐘 0 underrun
- [x] AAC-ADTS 電台播放(symphonia codec-aac + AdtsReader)— Christmas FM,10 分鐘 0 underrun
- [x] ICY StreamTitle 解析 — 3/3 電台成功(注意:長度位元組以 16-byte 為單位!)
- [x] 非 seekable 串流经 ReadOnlySource 可行 — MP3/ADTS 均通過
- [x] 重連退避狀態機 — DNS 失敗/HTTP 404/串流終止三條路徑實測
- [x] 資源量測(記憶體/CPU 基準)— RSS ~26–34MB、CPU <1.5%,見 M0-RESULTS §6
