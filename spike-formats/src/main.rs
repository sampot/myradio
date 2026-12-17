//! spike-formats CLI:檔案/串流/HLS 解碼驗證(AU-008/AU-009 spike、ADR-002 數據)。
//!
//! 用法:
//!   spike-formats decode <file> [--wav out.wav] [--secs N]
//!   spike-formats stream <url>  [--wav out.wav] [--secs N]
//!   spike-formats hls <m3u8-url> [--secs N] [--segments N]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, rest): (Option<String>, Vec<String>) = args
        .split_first()
        .map(|(c, r)| (Some(c.clone()), r.to_vec()))
        .unwrap_or((None, vec![]));

    let mut target: Option<String> = None;
    let mut wav: Option<PathBuf> = None;
    let mut secs: Option<f64> = None;
    let mut segments: usize = 3;
    let mut it = rest.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--wav" => wav = it.next().map(PathBuf::from),
            "--secs" => secs = it.next().and_then(|s| s.parse().ok()),
            "--segments" => segments = it.next().and_then(|s| s.parse().ok()).unwrap_or(3),
            other if other.starts_with('-') => {
                eprintln!("unknown flag: {other}");
                return ExitCode::FAILURE;
            }
            _ => {
                if target.is_none() {
                    target = Some(a);
                } else {
                    eprintln!("unexpected argument: {a}");
                    return ExitCode::FAILURE;
                }
            }
        }
    }

    let result = match (cmd.as_deref(), target.as_deref()) {
        (Some("decode"), Some(t)) => spike_formats::decode::decode(Some(Path::new(t)), None, wav.as_deref(), secs),
        (Some("stream"), Some(u)) => {
            spike_formats::decode::decode(None, Some(u), wav.as_deref(), Some(secs.unwrap_or(10.0)))
        }
        (Some("hls"), Some(u)) => hls_flow(u, wav.as_deref(), secs.unwrap_or(10.0), segments),
        _ => {
            eprintln!(
                "用法:\n  spike-formats decode <file> [--wav out.wav] [--secs N]\n  spike-formats stream <url>  [--wav out.wav] [--secs N](預設 10s)\n  spike-formats hls <m3u8-url> [--secs N] [--segments N](預設 3 段)"
            );
            return ExitCode::FAILURE;
        }
    };

    match result {
        Ok(stats) => {
            println!("{stats}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("FAILED: {e}");
            ExitCode::FAILURE
        }
    }
}

/// HLS 流程:清單解析 → 區段下載 → TS 解多工(或 fMP4 探測)→ ES 串接解碼。
fn hls_flow(
    url: &str,
    wav: Option<&Path>,
    max_secs: f64,
    max_segments: usize,
) -> Result<spike_formats::decode::DecodeStats, Box<dyn std::error::Error>> {
    use spike_formats::hls;

    let text = hls::fetch_text(url)?;
    let kind = hls::playlist_kind(&text).ok_or("不是有效的 m3u8(無 STREAM-INF/EXTINF)")?;

    // master → 選 BANDWIDTH 最高 variant。
    let (media_text, media_url) = if kind == "master" {
        let variants = hls::parse_master(&text, url)?;
        let best = variants.iter().max_by_key(|v| v.bandwidth).unwrap();
        eprintln!(
            "master:{} variants,選 {} bps codecs={:?} → {}",
            variants.len(),
            best.bandwidth,
            best.codecs,
            best.url
        );
        let t = hls::fetch_text(&best.url)?;
        (t, best.url.clone())
    } else {
        (text, url.to_string())
    };

    let pl = hls::parse_media(&media_text, &media_url)?;
    eprintln!(
        "media:{} 段 target={}s seq={} vod={} key={} map={:?} disc={}",
        pl.segments.len(),
        pl.target_duration.unwrap_or(0),
        pl.media_sequence,
        pl.is_vod,
        pl.has_key,
        pl.map_uri,
        pl.discontinuities
    );
    if pl.has_key {
        return Err("EXT-X-KEY 加密串流:spike 不支援(AU-008.F7 本版明確提示不支援)".into());
    }

    // 選段:VOD 取前段;live 取清單末端(最新窗口)。
    let picked: Vec<_> = if pl.is_vod {
        pl.segments.iter().take(max_segments).collect()
    } else {
        pl.segments.iter().rev().take(max_segments).rev().collect()
    };

    let mut payload: Vec<u8> = Vec::new();
    let mut stream_types: Vec<u8> = Vec::new();
    if pl.has_map {
        // fMP4 路徑(AU-008.F4 驗證):EXT-X-MAP init section + media sections 串接,
        // 整包丟給 symphonia isomp4;不可行即記錄,F4 範圍據此定案。
        let map_uri = pl.map_uri.clone().ok_or("EXT-X-MAP 缺 URI 屬性")?;
        let init = hls::fetch_bytes(&map_uri)?;
        eprintln!("fMP4 init section:{map_uri}({} bytes)", init.len());
        payload.extend_from_slice(&init);
        for (i, seg) in picked.iter().enumerate() {
            let bytes = hls::fetch_bytes(&seg.url)?;
            eprintln!("段 {}/{}:{} bytes — {}", i + 1, picked.len(), bytes.len(), seg.url);
            payload.extend_from_slice(&bytes);
        }
    } else {
        // TS 路徑:逐段解多工剝出 ES 再串接(ADTS/MP3 訊框自足,接縫對齊)。
        for (i, seg) in picked.iter().enumerate() {
            if seg.byte_range {
                return Err("EXT-X-BYTERANGE 區段:spike 不支援".into());
            }
            let bytes = hls::fetch_bytes(&seg.url)?;
            eprintln!("段 {}/{}:{} bytes — {}", i + 1, picked.len(), bytes.len(), seg.url);
            let audio = spike_formats::ts::demux_audio(&bytes)
                .map_err(|e| format!("段 {} TS 解多工失敗:{e}", i + 1))?;
            eprintln!(
                "  TS:pid={} stream_type=0x{:02X} packets={} → ES {} bytes",
                audio.pid,
                audio.stream_type,
                audio.packets,
                audio.es.len()
            );
            if !stream_types.contains(&audio.stream_type) {
                stream_types.push(audio.stream_type);
            }
            payload.extend_from_slice(&audio.es);
        }
    }

    if !stream_types.is_empty() {
        eprintln!("ES 合計 {} bytes(stream_type={stream_types:X?})→ 解碼", payload.len());
    } else {
        eprintln!("容器合計 {} bytes(fMP4)→ 解碼", payload.len());
    }
    let stats = spike_formats::decode::decode_bytes(&payload, wav, Some(max_secs))?;
    Ok(stats)
}
