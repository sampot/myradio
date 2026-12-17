//! spike-formats CLI:檔案/串流解碼驗證(AU-009 spike、ADR-002 數據)。
//!
//! 用法:
//!   spike-formats decode <file> [--wav out.wav] [--secs N]
//!   spike-formats stream <url>  [--wav out.wav] [--secs N]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, rest): (Option<String>, Vec<String>) = args.split_first().map(|(c, r)| (Some(c.clone()), r.to_vec())).unwrap_or((None, vec![]));

    let mut target: Option<String> = None;
    let mut wav: Option<PathBuf> = None;
    let mut secs: Option<f64> = None;
    let mut it = rest.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--wav" => wav = it.next().map(PathBuf::from),
            "--secs" => secs = it.next().and_then(|s| s.parse().ok()),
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
        (Some("stream"), Some(u)) => spike_formats::decode::decode(None, Some(u), wav.as_deref(), Some(secs.unwrap_or(10.0))),
        _ => {
            eprintln!(
                "用法:\n  spike-formats decode <file> [--wav out.wav] [--secs N]\n  spike-formats stream <url>  [--wav out.wav] [--secs N](預設 10s)"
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
