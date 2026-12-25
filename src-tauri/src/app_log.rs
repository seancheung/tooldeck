//! Plain-text diagnostics for the desktop application. Only pass diagnostic
//! metadata here, never raw command errors, script output, paths or form values.
use crate::{
    model::{error as describe, Config, Result},
    run_logs::{daily_file, remove_daily_logs},
};
use chrono::{DateTime, Local, NaiveDate};
use std::{
    fmt::Display,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

const RETENTION_DAYS: i64 = 30;
static LAST_CLEANUP: Mutex<Option<(PathBuf, NaiveDate)>> = Mutex::new(None);

pub fn clear(config: &Config) -> Result<usize> {
    let _guard = LAST_CLEANUP.lock().unwrap_or_else(|e| e.into_inner());
    let root = Path::new(&config.data_dir);
    if !root.join("logs").try_exists().map_err(describe)? {
        return Ok(0);
    }
    remove_daily_logs(&root.canonicalize().map_err(describe)?.join("logs"), None)
}

fn append(
    root: &Path,
    now: DateTime<Local>,
    level: &str,
    module: &str,
    message: &str,
) -> Result<()> {
    // Serialize with manual cleanup. A panic hook may run inside a locked operation.
    let guard = if std::thread::panicking() {
        LAST_CLEANUP.try_lock().ok()
    } else {
        Some(LAST_CLEANUP.lock().unwrap_or_else(|e| e.into_inner()))
    };
    fs::create_dir_all(root).map_err(describe)?;
    let dir = root.canonicalize().map_err(describe)?.join("logs");
    fs::create_dir_all(&dir).map_err(describe)?;
    let today = now.date_naive();
    // Opening the file also validates that the directory is local and the file is regular.
    let mut file = daily_file(&dir, today)?;
    let text = message.replace(['\r', '\n'], " ");
    let line = format!(
        "{} [{level}] [{module}] {text}\n",
        now.format("%Y-%m-%d %H:%M:%S%.3f")
    );
    file.write_all(line.as_bytes()).map_err(describe)?;
    if let Some(mut last) = guard {
        if !matches!(&*last, Some((root, date)) if *root == dir && *date == today) {
            *last = Some((dir.clone(), today));
            let cutoff = today - chrono::Duration::days(RETENTION_DAYS);
            if remove_daily_logs(&dir, Some(cutoff)).is_err() {
                let _ = writeln!(
                    file,
                    "{} [WARN] [logs] Application log cleanup failed",
                    now.format("%Y-%m-%d %H:%M:%S%.3f")
                );
            }
        }
    }
    Ok(())
}

fn write(config: &Config, level: &str, module: &str, message: impl Display) {
    if append(
        Path::new(&config.data_dir),
        Local::now(),
        level,
        module,
        &message.to_string(),
    )
    .is_err()
    {
        let _ = writeln!(
            std::io::stderr(),
            "Could not write ToolDeck application log"
        );
    }
}

pub fn info(config: &Config, module: &str, message: impl Display) {
    write(config, "INFO", module, message);
}
pub fn warn(config: &Config, module: &str, message: impl Display) {
    write(config, "WARN", module, message);
}
pub fn error(config: &Config, module: &str, message: impl Display) {
    write(config, "ERROR", module, message);
}

// Limit identifiers and version ranges to single-line diagnostic fields.
pub fn field(value: &str) -> String {
    value
        .chars()
        .take(128)
        .map(|c| {
            if c.is_ascii_alphanumeric() || ".-_~^<>=|+*".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn io_failure(config: &Config, operation: &str, e: &std::io::Error) {
    error(
        config,
        "filesystem",
        format!(
            "{operation} failed kind={:?} code={:?}",
            e.kind(),
            e.raw_os_error()
        ),
    );
}

pub fn install_panic_hook(config: std::sync::Arc<Mutex<Config>>) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        if let Ok(config) = config.try_lock() {
            let location = panic
                .location()
                .map(|p| {
                    let file = Path::new(p.file())
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    format!("{file}:{}:{}", p.line(), p.column())
                })
                .unwrap_or_else(|| "unknown".into());
            error(&config, "app", format!("Rust panic location={location}"));
        }
        previous(panic);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn appends_by_local_date_and_expires_only_application_logs_older_than_30_days() {
        let root = std::env::temp_dir().join(format!("tooldeck-app-log-{}", uuid::Uuid::new_v4()));
        let dir = root.join("logs");
        fs::create_dir_all(dir.join("tool")).unwrap();
        for name in [
            "2025-12-31.log",
            "2026-01-01.log",
            "2025-02-30.log",
            "notes.log",
            "tool/2020-01-01.log",
        ] {
            fs::write(dir.join(name), "keep until expired").unwrap();
        }
        let now = Local.with_ymd_and_hms(2026, 1, 31, 12, 30, 15).unwrap();
        append(&root, now, "INFO", "app", "Started").unwrap();
        append(&root, now, "WARN", "runtime", "First\nsecond").unwrap();
        let content = fs::read_to_string(dir.join("2026-01-31.log")).unwrap();
        assert_eq!(content.lines().count(), 2);
        assert!(content.starts_with("2026-01-31 12:30:15.000 [INFO] [app] Started"));
        assert!(content.contains("[WARN] [runtime] First second"));
        assert!(!dir.join("2025-12-31.log").exists());
        assert!(dir.join("2026-01-01.log").exists());

        let tomorrow = Local.with_ymd_and_hms(2026, 2, 1, 12, 0, 0).unwrap();
        append(&root, tomorrow, "ERROR", "host", "Failed").unwrap();
        assert!(!dir.join("2026-01-01.log").exists());
        assert!(dir.join("2026-02-01.log").is_file());
        assert!(dir.join("2025-02-30.log").is_file());
        assert!(dir.join("notes.log").is_file());
        assert!(dir.join("tool/2020-01-01.log").is_file());
        fs::remove_dir_all(root).unwrap();
    }
}
