mod locale;
mod model;
mod param_patch;
mod storage;
mod package;
mod runner;
mod console_output;
mod window_state;
mod run_logs;
mod app_log;
#[cfg(test)] mod integration_tests;

use model::*;
use serde_json::Value;
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}};
use tauri::{Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

pub struct AppState {
    config_file: PathBuf,
    config: Arc<Mutex<Config>>,
    jobs: Mutex<HashMap<String, (String, String, Arc<AtomicBool>)>>,
}
impl AppState { fn config(&self) -> Result<Config> { Ok(self.config.lock().map_err(error)?.clone()) } }

#[tauri::command]
fn get_config(state: State<AppState>) -> Result<Config> { state.config() }
#[tauri::command]
fn get_versions(app: tauri::AppHandle) -> Value {
    serde_json::json!({"app": app.package_info().version.to_string(), "hostApi": HOST_API_VERSION})
}
#[tauri::command]
fn clear_app_logs(state: State<AppState>) -> Result<usize> {
    let jobs = state.jobs.lock().map_err(error)?;
    if !jobs.is_empty() { return Err("Wait for running jobs before clearing logs".into()); }
    let config = state.config()?;
    app_log::clear(&config).inspect_err(|_| app_log::error(&config, "logs", "Application log cleanup failed"))
}

fn clear_logs(config: &Config, id: Option<&str>) -> Result<usize> {
    let result = match id {
        Some(id) => run_logs::clear_tool(config, id),
        None => run_logs::clear(config),
    };
    let target = id.map(app_log::field).unwrap_or_else(|| "*".into());
    match &result {
        Ok(count) => app_log::info(config, "logs", format!("Cleared tool logs tool={target} files={count}")),
        Err(_) => app_log::error(config, "logs", format!("Tool log cleanup failed tool={target}")),
    }
    result
}
#[tauri::command]
fn clear_run_logs(state: State<AppState>) -> Result<usize> {
    let jobs = state.jobs.lock().map_err(error)?;
    if !jobs.is_empty() { return Err("Wait for running jobs before clearing logs".into()); }
    clear_logs(&state.config()?, None)
}
#[tauri::command]
fn clear_tool_logs(state: State<AppState>, id: String) -> Result<usize> {
    let jobs = state.jobs.lock().map_err(error)?;
    if jobs.values().any(|(tool, _, _)| tool == &id) { return Err("This tool is busy".into()); }
    clear_logs(&state.config()?, Some(&id))
}
// Reserve just this tool while the filesystem work runs off the UI thread.
async fn with_idle_tool<T: Send + 'static>(
    state: &AppState, id: String, operation: &'static str,
    task: impl FnOnce(&Config, &str) -> Result<T> + Send + 'static,
) -> Result<T> {
    let key = uuid::Uuid::new_v4().to_string();
    let config = {
        let mut jobs = state.jobs.lock().map_err(error)?;
        if jobs.values().any(|(tool, _, _)| tool == &id) { return Err("This tool is busy".into()); }
        let config = state.config()?;
        jobs.insert(key.clone(), (id.clone(), operation.into(), Arc::new(AtomicBool::new(false))));
        config
    };
    let result = tauri::async_runtime::spawn_blocking(move || task(&config, &id)).await;
    state.jobs.lock().map_err(error)?.remove(&key);
    result.map_err(error)?
}
#[tauri::command]
async fn check_tool_integrity(state: State<'_, AppState>, id: String) -> Result<package::Integrity> {
    with_idle_tool(&state, id, "integrity", |config, id| {
        package::check(&storage::checked_tool_dir(config, id)?)
    }).await
}
#[tauri::command]
async fn clear_tool_data(state: State<'_, AppState>, id: String) -> Result<()> {
    with_idle_tool(&state, id, "clearData", storage::clear_data).await
}
#[tauri::command]
fn detect_runtimes(state: State<AppState>) -> storage::Detection {
    let d = storage::detect();
    if let Ok(config) = state.config() {
        app_log::info(&config, "runtime", format!("Detected node={} uv={} python={} powershell={} bash={}",
            d.node.is_some(), d.uv.is_some(), which::which("python").or_else(|_| which::which("python3")).is_ok(),
            d.powershell.is_some(), d.bash.is_some()));
    }
    d
}

#[tauri::command]
fn frontend_error(state: State<AppState>, rejection: bool, category: String, line: u32, column: u32) {
    if let Ok(config) = state.config() {
        let kind = if rejection { "Unhandled promise rejection" } else { "Uncaught exception" };
        let name = match category.as_str() {
            "TypeError" | "ReferenceError" | "RangeError" | "SyntaxError" | "URIError" | "DOMException" => &category,
            _ => "Error",
        };
        app_log::error(&config, "frontend", format!("{kind} type={name} line={line} column={column}"));
    }
}
#[tauri::command]
async fn dropped_path_kinds(paths: Vec<PathBuf>) -> Result<Vec<Option<&'static str>>> {
    tauri::async_runtime::spawn_blocking(move || {
        paths.into_iter().map(|path| match path.metadata() {
            Ok(metadata) if metadata.is_file() => Some("file"),
            Ok(metadata) if metadata.is_dir() => Some("directory"),
            _ => None,
        }).collect()
    }).await.map_err(error)
}
#[tauri::command]
fn save_config(state: State<AppState>, config: Config) -> Result<Config> {
    let previous = state.config()?;
    save_config_inner(&state, config).inspect(|saved| {
        let changed = saved.data_dir != previous.data_dir;
        if changed { app_log::info(&previous, "settings", "Switching data directory"); }
        app_log::info(saved, "settings", format!("Saved configuration dataDirChanged={changed} nodePathChanged={} uvPathChanged={}",
            saved.node_path != previous.node_path, saved.uv_path != previous.uv_path));
    }).inspect_err(|_| app_log::warn(&previous, "settings", "Configuration save failed"))
}
fn save_config_inner(state: &AppState, config: Config) -> Result<Config> {
    if !state.jobs.lock().map_err(error)?.is_empty() { return Err("Wait for running jobs before changing settings".into()); }
    if !matches!(config.locale.as_str(), "en" | "zh-CN") { return Err("Unsupported display language".into()); }
    if !std::path::Path::new(&config.data_dir).is_absolute() { return Err("Data directory must be an absolute path".into()); }
    for path in [&config.node_path, &config.uv_path] { if !path.is_empty() && !std::path::Path::new(path).is_file() { return Err(format!("Executable does not exist: {path}")); } }
    std::fs::create_dir_all(std::path::Path::new(&config.data_dir).join("tools"))
        .inspect_err(|e| app_log::io_failure(&config, "Initialize tools directory", e)).map_err(error)?;
    write_json(&state.config_file, &config)?;
    *state.config.lock().map_err(error)? = config.clone();
    Ok(config)
}
#[tauri::command]
fn list_tools(state: State<AppState>) -> Result<Vec<Tool>> { storage::list(&state.config()?) }
#[tauri::command]
fn read_tool_icon(state: State<AppState>, id: String) -> Result<Vec<u8>> {
    let config = state.config()?;
    let dir = storage::tool_dir(&config, &id)?;
    let manifest = read_manifest(&dir)?;
    let icon = manifest.icon.ok_or("No tool icon configured")?;
    std::fs::read(dir.join(icon)).inspect_err(|e| app_log::io_failure(&config, "Read tool icon", e)).map_err(error)
}
#[tauri::command]
async fn import_tool(app: tauri::AppHandle, state: State<'_, AppState>, path: String, confirmation: Option<storage::ImportResult>) -> storage::ImportResponse {
    let config = state.config()?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let jobs = state.jobs.lock().map_err(error)?;
        if !jobs.is_empty() { return Err("Wait for running jobs before importing".into()); }
        match confirmation.as_ref() {
            Some(confirmed) => storage::import_zip_confirmed(&config, &path, Some(confirmed)),
            None => storage::import_zip(&config, &path),
        }
    }).await.map_err(error)?
}
#[tauri::command]
fn save_tool_settings(state: State<AppState>, id: String, settings: Value) -> Result<Value> {
    let config = state.config()?;
    let dir = storage::tool_dir(&config, &id)?;
    let manifest = read_manifest(&dir)?;
    let settings = values(&manifest.settings, &settings, true)?;
    write_json(&dir.join(".tooldeck/settings.json"), &settings)
        .inspect_err(|_| app_log::error(&config, "filesystem", format!("Failed to save settings tool={id}")))?;
    app_log::info(&config, "settings", format!("Saved settings tool={id}"));
    Ok(settings)
}
#[tauri::command]
fn read_document(state: State<AppState>, id: String, document_id: String) -> Result<String> {
    let config = state.config()?;
    let dir = storage::tool_dir(&config, &id)?;
    let manifest = read_manifest_for(&dir, &config.locale)?;
    let doc = manifest.docs.iter().find(|d| d.id == document_id).ok_or("Document not found")?;
    std::fs::read_to_string(dir.join(&doc.path)).inspect_err(|e| app_log::io_failure(&config, "Read tool document", e)).map_err(error)
}
#[tauri::command]
fn read_dependencies(state: State<AppState>, id: String) -> Result<Value> {
    let config = state.config()?;
    let dir = storage::tool_dir(&config, &id)?;
    let manifest = read_manifest(&dir)?;
    match manifest.dependencies {
        Some(deps) => {
            let content = std::fs::read_to_string(dir.join(&deps.file)).inspect_err(|e| app_log::io_failure(&config, "Read dependencies", e)).map_err(error)?;
            Ok(serde_json::json!({"manager":deps.manager,"file":deps.file,"lockfile":deps.lockfile,"content":content}))
        }
        None => Ok(Value::Null),
    }
}
#[tauri::command]
fn open_target(app: tauri::AppHandle, target: String) -> Result<()> {
    if target.starts_with("http://") || target.starts_with("https://") { app.opener().open_url(target, None::<&str>).map_err(error) }
    else {
        let path = std::path::Path::new(&target);
        if !path.exists() { return Err("File or directory no longer exists".into()); }
        if path.is_file() { app.opener().reveal_item_in_dir(path).map_err(error) }
        else { app.opener().open_path(target, None::<&str>).map_err(error) }
    }
}
#[tauri::command]
fn cancel_job(state: State<AppState>, run_id: String) -> Result<()> {
    if let Some((_, _, flag)) = state.jobs.lock().map_err(error)?.get(&run_id) { flag.store(true, Ordering::SeqCst); }
    Ok(())
}
#[tauri::command]
async fn execute_job(app: tauri::AppHandle, state: State<'_, AppState>, id: String, run_id: String, operation: String, action_id: Option<String>, params: Value, form_overrides: Option<Value>) -> Result<String> {
    let flag = Arc::new(AtomicBool::new(false));
    {
        let mut jobs = state.jobs.lock().map_err(error)?;
        if jobs.contains_key(&run_id) { return Err("Duplicate run ID".into()); }
        for (tool, active, _) in jobs.values() {
            if tool != &id { continue; }
            // Hooks may overlap each other and an action, but never tool maintenance.
            match (operation.as_str(), active.as_str()) {
                ("hook", "hook" | "run") | ("run", "hook") => (),
                _ => return Err("This tool is busy".into()),
            }
        }
        jobs.insert(run_id.clone(), (id.clone(), operation.clone(), flag.clone()));
    }
    let config = state.config()?;
    let sink: runner::EventSink = Arc::new(move |run, kind, payload| { let _ = app.emit("tooldeck:event", serde_json::json!({"runId":run,"type":kind,"payload":payload})); });
    let result = runner::job_with_form(&sink, &config, &id, &run_id, &operation, action_id.as_deref(), params, form_overrides.unwrap_or(serde_json::json!({})), flag).await;
    state.jobs.lock().map_err(error)?.remove(&run_id);
    result
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let config_file = app.path().app_config_dir()?.join("config.json");
            let default = Config { show_output_timestamps: false, allow_overwrite_install: false, locale: locale::system_locale(), data_dir: app.path().app_data_dir()?.to_string_lossy().into(), node_path: String::new(), uv_path: String::new() };
            let config = match std::fs::read(&config_file) {
                Ok(bytes) => serde_json::from_slice(&bytes).inspect_err(|_| app_log::error(&default, "app", "Invalid configuration file"))?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => default,
                Err(e) => { app_log::io_failure(&default, "Read configuration", &e); return Err(e.into()); }
            };
            app_log::info(&config, "app", format!("ToolDeck started version={} hostApi={HOST_API_VERSION} os={} arch={}",
                app.package_info().version, std::env::consts::OS, std::env::consts::ARCH));
            let shared = Arc::new(Mutex::new(config.clone()));
            app_log::install_panic_hook(shared.clone());
            app.manage(AppState { config_file, config: shared, jobs: Mutex::new(HashMap::new()) });
            window_state::setup(app, &config).inspect_err(|_| app_log::error(&config, "window", "Window initialization failed"))?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_config, get_versions, clear_app_logs, clear_run_logs, clear_tool_logs, clear_tool_data, check_tool_integrity, frontend_error, detect_runtimes, dropped_path_kinds, save_config, list_tools, read_tool_icon, import_tool, save_tool_settings, read_document, read_dependencies, open_target, execute_job, cancel_job])
        .build(tauri::generate_context!())
        .expect("Unable to start ToolDeck")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                if let Ok(config) = app.state::<AppState>().config() { app_log::info(&config, "app", "ToolDeck exited"); }
            }
        });
}
