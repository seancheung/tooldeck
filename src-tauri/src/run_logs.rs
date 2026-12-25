use crate::model::{error, valid_tool_id, Config, Result};
use chrono::{Local, NaiveDate};
use serde_json::{json, Value};
use std::{
    fs::{self, File},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

const LOG_EXTENSION: &str = "log";

fn check_directory(path: &Path) -> Result<()> {
    if path.canonicalize().map_err(error)? != path {
        return Err("The log directory cannot be an external link".into());
    }
    Ok(())
}

pub(super) fn daily_file(dir: &Path, date: NaiveDate) -> Result<File> {
    check_directory(dir)?;
    let path = dir.join(format!("{date}.{LOG_EXTENSION}"));
    match fs::symlink_metadata(&path) {
        Ok(meta) if !meta.is_file() => return Err("Expected a regular log file".into()),
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(error(e)),
        _ => (),
    }
    File::options().append(true).create(true).open(path).map_err(error)
}

fn append_event(file: &mut File, event: Value) -> Result<()> {
    // Concurrent hooks and actions can share one file. Keep each JSON line intact.
    static WRITE: Mutex<()> = Mutex::new(());
    let mut line = serde_json::to_vec(&event).map_err(error)?;
    line.push(b'\n');
    let _guard = WRITE.lock().map_err(error)?;
    file.write_all(&line).map_err(error)
}

struct RunWriter {
    dir: PathBuf,
    date: NaiveDate,
    file: File,
    failure: Option<String>,
}
impl RunWriter {
    fn append(&mut self, date: NaiveDate, event: Value) -> Result<()> {
        if date != self.date {
            self.file = daily_file(&self.dir, date)?;
            self.date = date;
        }
        append_event(&mut self.file, event)
    }
}

pub struct RunLog(Mutex<RunWriter>);
impl RunLog {
    pub fn new(config: &Config, id: &str) -> Result<Self> {
        if !valid_tool_id(id) { return Err("Invalid tool ID".into()); }
        fs::create_dir_all(&config.data_dir).map_err(error)?;
        let dir = crate::storage::checked_tool_dir(config, id)?.join(".tooldeck/logs");
        fs::create_dir_all(&dir).map_err(error)?;
        let date = Local::now().date_naive();
        let file = daily_file(&dir, date)?;
        Ok(Self(Mutex::new(RunWriter { dir, date, file, failure: None })))
    }
    pub fn record(&self, run: &str, kind: &str, payload: &Value) {
        // Persist the final line only, rather than every frame of a progress animation.
        if kind == "log" && payload["outputLineId"].is_string() && payload["closed"] == false { return; }
        let mut state = self.0.lock().unwrap();
        let now = Local::now();
        let event = json!({"timestampMs": now.timestamp_millis(),
            "runId": run, "type": kind, "payload": payload});
        if let Err(e) = state.append(now.date_naive(), event) { state.failure = Some(e); }
    }
    pub fn finish(&self) -> Result<()> {
        let mut state = self.0.lock().map_err(error)?;
        state.file.flush().map_err(error)?;
        if let Some(e) = &state.failure { return Err(format!("Could not save run log: {e}")); }
        Ok(())
    }
}

pub fn clear(config: &Config) -> Result<usize> {
    clear_matching(config, None)
}

pub fn clear_tool(config: &Config, id: &str) -> Result<usize> {
    if !valid_tool_id(id) { return Err("Invalid tool ID".into()); }
    clear_matching(config, Some(id))
}

fn log_date(path: &Path) -> Option<NaiveDate> {
    if path.extension()? != LOG_EXTENSION { return None; }
    let stem = path.file_stem()?.to_str()?;
    if stem.len() != 10 { return None; }
    let date = stem.parse::<NaiveDate>().ok()?;
    (stem == date.to_string()).then_some(date)
}

fn remove_empty(dir: &Path) -> Result<()> {
    match fs::remove_dir(dir) {
        Ok(()) => Ok(()),
        Err(e) if matches!(e.kind(), ErrorKind::DirectoryNotEmpty | ErrorKind::NotFound) => Ok(()),
        Err(e) => Err(error(e)),
    }
}

fn clear_directory(dir: &Path) -> Result<usize> {
    let state = dir.join(".tooldeck");
    let logs = state.join("logs");
    if !logs.try_exists().map_err(error)? { return Ok(0); }
    check_directory(dir)?;
    check_directory(&state)?;
    let count = remove_daily_logs(&logs, None)?;
    if count > 0 {
        remove_empty(&logs)?;
        if !dir.join("manifest.yaml").exists() {
            remove_empty(&state)?;
            remove_empty(dir)?;
        }
    }
    Ok(count)
}

fn clear_matching(config: &Config, tool: Option<&str>) -> Result<usize> {
    let root = Path::new(&config.data_dir);
    if !root.join("tools").try_exists().map_err(error)? { return Ok(0); }
    let tools = root.canonicalize().map_err(error)?.join("tools");
    check_directory(&tools)?;
    if let Some(id) = tool { return clear_directory(&tools.join(id)); }

    // Include retained logs even when the tool itself has been deleted.
    let mut count = 0;
    for entry in fs::read_dir(tools).map_err(error)? {
        let entry = entry.map_err(error)?;
        if entry.file_type().map_err(error)?.is_dir() && entry.file_name().to_str().is_some_and(valid_tool_id) {
            count += clear_directory(&entry.path())?;
        }
    }
    Ok(count)
}

pub(super) fn remove_daily_logs(dir: &Path, before: Option<NaiveDate>) -> Result<usize> {
    check_directory(dir)?;
    let mut count = 0;
    for entry in fs::read_dir(dir).map_err(error)? {
        let entry = entry.map_err(error)?;
        let path = entry.path();
        let Some(date) = log_date(&path) else { continue };
        if before.is_none_or(|cutoff| date < cutoff) && entry.file_type().map_err(error)?.is_file() {
            fs::remove_file(path).map_err(error)?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (PathBuf, Config) {
        let root = std::env::temp_dir().join(format!("tooldeck-logs-test-{}", uuid::Uuid::new_v4()));
        let config = Config { show_output_timestamps: true, allow_overwrite_install: false, locale: "en".into(), data_dir: root.to_string_lossy().into(), node_path: String::new(), uv_path: String::new() };
        (root, config)
    }

    #[test]
    fn persists_and_clears_only_host_logs() {
        let (root, config) = fixture();
        let log = RunLog::new(&config, "org.tooldeck.demo").unwrap();
        log.record("run", "log", &json!({"outputLineId":"stream:0","closed":false,"message":"10%"}));
        log.record("run", "log", &json!({"message":"ordinary log"}));
        log.record("run", "log", &json!({"outputLineId":"stream:0","closed":true,"message":"20%"}));
        log.record("run", "finished", &json!({"status":"cancelled"}));
        log.finish().unwrap(); drop(log);
        let tool = root.join("tools/org.tooldeck.demo");
        let file = fs::read_dir(tool.join(".tooldeck/logs")).unwrap().next().unwrap().unwrap().path();
        assert_eq!(file.file_name().unwrap().to_str().unwrap(), format!("{}.log", Local::now().date_naive()));
        let contents = fs::read_to_string(file).unwrap();
        let events: Vec<Value> = contents.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(events.len(), 3);
        assert_eq!(events[0]["payload"]["message"], "ordinary log");
        assert_eq!(events[1]["payload"]["message"], "20%");
        assert_eq!(events[2]["payload"]["status"], "cancelled");
        assert!(!root.join("logs").exists());
        fs::write(tool.join(".tooldeck/settings.json"), "{}").unwrap();
        assert_eq!(clear(&config).unwrap(), 1);
        assert!(!tool.join(".tooldeck/logs").exists());
        assert!(tool.join(".tooldeck/settings.json").exists());
        assert_eq!(clear(&config).unwrap(), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn overlapping_runs_append_complete_lines_and_roll_over_at_midnight() {
        let (root, config) = fixture();
        let id = "org.tooldeck.demo";
        let date = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let next = date.succ_opt().unwrap();
        let dir = root.join("tools").join(id).join(".tooldeck/logs");
        fs::create_dir_all(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        std::thread::scope(|scope| {
            for run in ["action", "hook"] {
                let dir = dir.clone();
                scope.spawn(move || {
                    let file = daily_file(&dir, date).unwrap();
                    let mut writer = RunWriter { dir, date, file, failure: None };
                    for i in 0..32 {
                        writer.append(date, json!({"runId":run, "i":i})).unwrap();
                    }
                    writer.append(next, json!({"runId":run, "i":32})).unwrap();
                });
            }
        });
        for (file, expected) in [("2026-12-31.log", 0..32), ("2027-01-01.log", 32..33)] {
            let contents = fs::read_to_string(dir.join(file)).unwrap();
            let events: Vec<Value> = contents.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
            for run in ["action", "hook"] {
                let indices: Vec<_> = events.iter().filter(|e| e["runId"] == run).map(|e| e["i"].as_u64().unwrap()).collect();
                assert_eq!(indices, expected.clone().collect::<Vec<_>>());
            }
        }
        assert_eq!(clear(&config).unwrap(), 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cleanup_only_removes_daily_files_in_the_selected_tool_directories() {
        let (root, config) = fixture();
        let logs = root.join("logs");
        assert_eq!(clear(&config).unwrap(), 0);
        for id in ["org.tooldeck.a", "org.tooldeck.b"] {
            RunLog::new(&config, id).unwrap().finish().unwrap();
            let local = root.join("tools").join(id).join(".tooldeck/logs");
            fs::write(local.join("2000-01-01.log"), "{}").unwrap();
        }
        let first = root.join("tools/org.tooldeck.a/.tooldeck/logs");
        let second = root.join("tools/org.tooldeck.b/.tooldeck/logs");
        fs::create_dir(&logs).unwrap();
        fs::write(logs.join("2026-12-01.log"), "app").unwrap();
        fs::write(first.join("2026-02-30.log"), "not a date").unwrap();
        fs::write(first.join("manual.log"), "keep").unwrap();
        fs::create_dir(first.join("nested")).unwrap();
        let nested = first.join("nested/2026-12-01.log");
        fs::write(&nested, "keep").unwrap();
        assert_eq!(clear_tool(&config, "org.tooldeck.a").unwrap(), 2);
        assert_eq!(clear_tool(&config, "org.tooldeck.a").unwrap(), 0);
        assert_eq!(fs::read_dir(&second).unwrap().count(), 2);
        assert_eq!(clear(&config).unwrap(), 2);
        assert!(!root.join("tools/org.tooldeck.b").exists());
        assert!(first.join("manual.log").exists());
        assert!(first.join("2026-02-30.log").exists());
        assert!(logs.join("2026-12-01.log").exists());
        assert!(nested.exists());
        assert_eq!(clear(&config).unwrap(), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_ids_cannot_address_other_directories() {
        let (root, config) = fixture();
        for id in ["", ".", "..", "../other", "a/b", r"a\b"] {
            assert!(RunLog::new(&config, id).is_err());
            assert!(clear_tool(&config, id).is_err());
        }
        assert!(!root.exists());
    }
}
