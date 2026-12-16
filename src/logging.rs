//! Structured logging: terminal + daily-rotating file in the user data dir.
//!
//! Log location: `<data_dir>/myradio/logs/myradio.log` (rotates daily;
//! files older than 14 days are removed at startup on a best-effort basis).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tracing_subscriber::{fmt, prelude::*, EnvFilter};

const MAX_LOG_AGE: Duration = Duration::from_secs(14 * 24 * 3600);

/// `<data_dir>/myradio` — parent for logs, DB and (on some platforms) config.
pub fn app_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("myradio"))
}

pub fn log_dir() -> Option<PathBuf> {
    app_dir().map(|d| d.join("logs"))
}

/// Initialise tracing. Call once at startup, before anything else logs.
pub fn init() {
    let env = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("myradio=info,warn"));

    let file = log_dir().and_then(|dir| {
        fs::create_dir_all(&dir).ok()?;
        cleanup_old_logs(&dir);
        Some(tracing_appender::rolling::daily(&dir, "myradio.log"))
    });

    let stderr_layer = fmt::layer().with_writer(std::io::stderr).with_target(false);

    match file {
        Some(writer) => {
            // Synchronous file writes: log volume is low (player events), and
            // this avoids WorkerGuard lifetime juggling — every event is
            // flushed before it is acknowledged.
            tracing_subscriber::registry()
                .with(env)
                .with(stderr_layer)
                .with(fmt::layer().with_writer(writer).with_ansi(false))
                .init();
        }
        None => {
            eprintln!("logging: no writable log dir; terminal only");
            tracing_subscriber::registry().with(env).with(stderr_layer).init();
        }
    }
}

fn cleanup_old_logs(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let cutoff = SystemTime::now()
        .checked_sub(MAX_LOG_AGE)
        .unwrap_or(SystemTime::UNIX_EPOCH);
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        if !name.starts_with("myradio.log") {
            continue;
        }
        if path.is_file() {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if modified < cutoff {
                        let _ = fs::remove_file(&path);
                    }
                }
            }
        }
    }
}