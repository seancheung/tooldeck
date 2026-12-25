use crate::{app_log, model::*, storage};
use serde_json::{json, Value};
use std::{path::Path, process::Stdio, sync::{Arc, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
pub type EventSink = Arc<dyn Fn(&str, &str, Value) + Send + Sync>;
use tokio::{io::{AsyncBufReadExt, AsyncWriteExt, BufReader}, net::TcpListener, process::Command};

fn emit(app: &EventSink, run: &str, kind: &str, payload: Value) { app(run, kind, payload); }
fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)] cmd.creation_flags(0x08000000);
    #[cfg(unix)] cmd.process_group(0);
    cmd.kill_on_drop(true);
    cmd
}
// Only tool processes inherit app settings. Keep the desktop process and taskkill independent.
fn tool_command(config: &Config, program: &str) -> Command {
    let mut cmd = command(program);
    cmd.envs(&config.environment_variables);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().to_ascii_uppercase().starts_with("TOOLDECK_") { cmd.env_remove(key); }
    }
    cmd
}

fn prepend_path(cmd: &mut Command, config: &Config, first: &Path) -> Result<()> {
    let mut paths = vec![first.to_path_buf()];
    if let Some(path) = config.search_path() { paths.extend(std::env::split_paths(&path)); }
    cmd.env("PATH", std::env::join_paths(paths).map_err(error)?);
    Ok(())
}

async fn capture(config: &Config, program: &str, args: &[&str]) -> Result<String> {
    let output = tool_command(config, program).args(args).output().await.map_err(error)?;
    if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).trim().into()); }
    Ok(String::from_utf8_lossy(&output.stdout).trim().into())
}
fn executable(config: &Config, kind: &str) -> Result<String> {
    let detected = storage::detect(config);
    match kind {
        "nodejs" => if config.node_path.is_empty() { detected.node } else { Some(config.node_path.clone()) },
        "uv" => if config.uv_path.is_empty() { detected.uv } else { Some(config.uv_path.clone()) },
        "powershell" => detected.powershell,
        "bash" => detected.bash,
        _ => None,
    }.ok_or_else(|| {
        app_log::warn(config, "runtime", format!("Executable not found runtime={kind}"));
        format!("{kind} was not found. Check the runtime path in app settings.")
    })
}
async fn system_python(config: &Config, uv: &str, version: &str) -> Result<String> {
    // uv accepts a PEP 440 range; manifest ranges use space-separated comparators.
    let request = version.split_whitespace().collect::<Vec<_>>().join(",");
    capture(config, uv, &["python", "find", "--system", "--no-python-downloads", &request]).await
}
fn version_number(text: &str) -> Option<&str> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.')).find(|s| s.matches('.').count() >= 2)
}
async fn check_version(config: &Config, program: &str, runtime: &Runtime, report: bool) -> Result<()> {
    let args: &[&str] = if runtime.kind == "powershell" { &["-NoLogo", "-NoProfile", "-Command", "$PSVersionTable.PSVersion.ToString()"] } else { &["--version"] };
    let text = capture(config, program, args).await.inspect_err(|_| app_log::warn(config, "runtime", format!("Version check failed runtime={}", runtime.kind)))?;
    let version = version_number(&text).ok_or_else(|| {
        app_log::warn(config, "runtime", format!("Unrecognized version runtime={}", runtime.kind));
        format!("Unrecognized runtime version: {text}")
    })?;
    if !version_matches(version, &runtime.version)? {
        app_log::warn(config, "runtime", format!("Version mismatch runtime={} version={version} required={}", runtime.kind, app_log::field(&runtime.version)));
        return Err(format!("Installed {0} {version} does not satisfy {1}", runtime.kind, runtime.version));
    }
    if report { app_log::info(config, "runtime", format!("Using runtime={} version={version}", runtime.kind)); }
    Ok(())
}
async fn terminate(child: &mut tokio::process::Child) {
    if let Some(pid) = child.id() {
        #[cfg(windows)] { let _ = command("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).output().await; }
        #[cfg(unix)] unsafe { libc::kill(-(pid as i32), libc::SIGKILL); }
    }
    let _ = child.kill().await;
    let _ = child.wait().await;
}
async fn process(config: &Config, mut cmd: Command, app: &EventSink, run: &str, flag: Arc<AtomicBool>, timeout: u64, install_step: Option<&str>) -> Result<()> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().inspect_err(|e| app_log::error(config, "host",
        format!("Spawn failed runId={} kind={:?}", app_log::field(run), e.kind()))).map_err(error)?;
    let stdout = child.stdout.take().unwrap(); let stderr = child.stderr.take().unwrap();
    let app1 = app.clone(); let run1 = run.to_owned();
    let out = tokio::spawn(crate::console_output::read(stdout, app1, run1, "info"));
    let app2 = app.clone(); let run2 = run.to_owned();
    let err = tokio::spawn(crate::console_output::read(stderr, app2, run2, "warning"));
    let started = Instant::now();
    let status = loop {
        if flag.load(Ordering::SeqCst) { terminate(&mut child).await; break Err("Cancelled".into()); }
        if timeout > 0 && started.elapsed().as_secs() >= timeout { terminate(&mut child).await; break Err("Run timed out".into()); }
        if let Some(status) = child.try_wait().map_err(error)? { break if status.success() { Ok(()) } else { Err(format!("Process exited with code {0}", status.code().unwrap_or(-1))) }; }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    // Flush ordinary output before reporting completion.
    let _ = tokio::time::timeout(Duration::from_secs(2), out).await;
    let _ = tokio::time::timeout(Duration::from_secs(2), err).await;
    if let (Some(step), Ok(())) = (install_step, &status) {
        app_log::info(config, "install", format!("Completed step={step} runId={} exitCode=0 duration={}ms", app_log::field(run), started.elapsed().as_millis()));
    }
    status
}
async fn npm_command(config: &Config, dir: &Path) -> Result<Command> {
    let node = executable(config, "nodejs")?;
    let parent = Path::new(&node).parent().ok_or("Invalid Node.js path")?;
    let candidates = [parent.join("node_modules/npm/bin/npm-cli.js"), parent.join("../lib/node_modules/npm/bin/npm-cli.js")];
    let cli = candidates.into_iter().find(|p| p.is_file()).or_else(|| storage::find_executable(config, "npm").and_then(|p| p.canonicalize().ok()).filter(|p| p.extension().is_some_and(|e| e == "js")) ).ok_or("npm-cli.js was not found. Select a Node.js installation with npm.")?;
    let mut cmd = tool_command(config, &node); cmd.arg(cli).current_dir(dir);
    prepend_path(&mut cmd, config, parent)?;
    Ok(cmd)
}
#[cfg(test)]
pub async fn job(app: &EventSink, config: &Config, id: &str, run: &str, operation: &str, action_id: Option<&str>, params: Value, flag: Arc<AtomicBool>) -> Result<String> {
    job_with_form(app, config, id, run, operation, action_id, params, json!({}), flag).await
}
pub async fn job_with_form(app: &EventSink, config: &Config, id: &str, run: &str, operation: &str, action_id: Option<&str>, params: Value, overrides: Value, flag: Arc<AtomicBool>) -> Result<String> {
    let started = Instant::now();
    let details = || format!("tool={} operation={} action={} runId={}", app_log::field(id), app_log::field(operation),
        app_log::field(action_id.unwrap_or("-")), app_log::field(run));
    if operation != "hook" { app_log::info(config, "runner", format!("Started {}", details())); }
    let result = if operation == "delete" {
        // Deleting a tool must never create a new log inside its directory.
        job_inner(app, config, id, run, operation, action_id, params, overrides, flag).await
    } else {
        run_with_log(app, config, id, run, operation, action_id, params, overrides, flag).await
    };
    let elapsed = started.elapsed().as_millis();
    match &result {
        Ok(_) if operation == "hook" => (),
        Ok(_) => {
            let code = if operation == "run" { " exitCode=0" } else { "" };
            app_log::info(config, "runner", format!("Completed {} duration={elapsed}ms{code}", details()));
        }
        Err(e) if e == "Cancelled" && operation == "hook" => (),
        Err(e) if e == "Cancelled" || e == "Run timed out" =>
            app_log::warn(config, "runner", format!("{e} {} duration={elapsed}ms", details())),
        Err(e) => {
            // Never copy arbitrary runtime errors or validation input into the application log.
            let reason = e.strip_prefix("Process exited with code ").and_then(|s| s.parse::<i32>().ok())
                .map(|code| format!(" exitCode={code}")).unwrap_or_default();
            app_log::error(config, "runner", format!("Failed {} duration={elapsed}ms{reason}", details()));
        }
    }
    result
}

async fn run_with_log(app: &EventSink, config: &Config, id: &str, run: &str, operation: &str, action_id: Option<&str>, params: Value, overrides: Value, flag: Arc<AtomicBool>) -> Result<String> {
    let log = Arc::new(crate::run_logs::RunLog::new(config, id)
        .inspect_err(|_| app_log::error(config, "filesystem", format!("Cannot open run log runId={}", app_log::field(run))))?);
    log.record(run, "started", &json!({"toolId":id,"operation":operation,"actionId":action_id}));
    let downstream = app.clone();
    let writer = log.clone();
    let sink: EventSink = Arc::new(move |run, kind, payload| {
        if kind != "updateParams" { writer.record(run, kind, &payload); }
        downstream(run, kind, payload);
    });
    let result = job_inner(&sink, config, id, run, operation, action_id, params, overrides, flag).await;
    let status = match &result { Ok(_) => "success", Err(e) if e == "Cancelled" => "cancelled", Err(_) => "error" };
    log.record(run, "finished", &json!({"status":status,"message":result.as_ref().map(|v| v.as_str()).unwrap_or_else(|e| e.as_str())}));
    log.finish().inspect_err(|_| app_log::error(config, "filesystem", format!("Cannot save run log runId={}", app_log::field(run))))?;
    result
}

struct RunTemp(std::path::PathBuf);
impl Drop for RunTemp {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

async fn job_inner(app: &EventSink, config: &Config, id: &str, run: &str, operation: &str, action_id: Option<&str>, params: Value, overrides: Value, flag: Arc<AtomicBool>) -> Result<String> {
    let dir = storage::tool_dir(config, id)?;
    if operation == "delete" {
        let options: storage::DeleteOptions = serde_json::from_value(params).map_err(error)?;
        app_log::info(config, "tools", format!("Deleting tool={id} deleteSettings={} deleteData={} deleteLogs={}", options.settings, options.data, options.logs));
        let config = config.clone(); let id = id.to_owned();
        tauri::async_runtime::spawn_blocking(move || storage::delete(&config, &id, options)).await.map_err(error)??;
        return Ok("Deleted".into());
    }
    let m = storage::installed_manifest(&dir, id, &config.locale).map_err(ImportError::into_message)?;
    if operation == "uninstall" {
        emit(app, run, "log", json!({"message":crate::locale::host_text(&config.locale, "Removing dependencies and virtual environment…"),"level":"info"}));
        let c = config.clone(); let id = id.to_owned();
        tauri::async_runtime::spawn_blocking(move || storage::uninstall(&c, &id)).await.map_err(error)??;
        return Ok("Environment uninstalled. Tool files and settings were retained.".into());
    }
    if !compatible(&m) { return Err("This tool does not support the current platform or architecture".into()); }
    // Also validate manually edited configuration before preparing any child processes.
    config.validate_environment()?;
    let saved = storage::saved_settings(&dir)?;
    if operation == "install" {
        let marker = dir.join(".tooldeck/installed.json");
        if marker.exists() { std::fs::remove_file(&marker).map_err(error)?; }
        if m.runtime.kind == "python" {
            let uv = executable(config, "uv")?;
            if let Ok(Ok(text)) = tokio::time::timeout(Duration::from_secs(2), capture(config, &uv, &["--version"])).await {
                if let Some(version) = version_number(&text) { app_log::info(config, "runtime", format!("Using runtime=uv version={version}")); }
            }
            let interpreter = python_venv(&dir);
            if !interpreter.is_file() || !dir.join(".venv/pyvenv.cfg").is_file() {
                let base = system_python(config, &uv, &m.runtime.version).await.inspect_err(|_|
                    app_log::warn(config, "runtime", format!("Python discovery failed required={}", app_log::field(&m.runtime.version))))?;
                check_version(config, &base, &m.runtime, true).await?;
                emit(app, run, "log", json!({"message":crate::locale::host_text(&config.locale, "Creating Python environment .venv"),"level":"info"}));
                let mut cmd = tool_command(config, &uv);
                cmd.args(["venv", "--python", &base, "--no-python-downloads"])
                    .arg(dir.join(".venv")).current_dir(&dir);
                process(config, cmd, app, run, flag.clone(), 0, Some("venv")).await?;
            }
            let path = interpreter.to_string_lossy();
            check_version(config, &path, &m.runtime, true).await?;
            if let Some(deps) = &m.dependencies {
                let mut cmd = tool_command(config, &uv);
                cmd.args(["pip", "install", "--python"]).arg(&interpreter)
                    .arg("-r").arg(&deps.file).current_dir(&dir);
                process(config, cmd, app, run, flag, 0, Some("pip")).await?;
            }
            write_json(&marker, &json!({"version":m.version,"runtime":"python","python":path}))?;
        } else if let Some(deps) = &m.dependencies {
            check_version(config, &executable(config, "nodejs")?, &m.runtime, true).await?;
            let mut cmd = npm_command(config, &dir).await?;
            cmd.arg(if deps.lockfile.is_some() { "ci" } else { "install" }).args(["--no-audit", "--no-fund"]);
            process(config, cmd, app, run, flag, 0, Some("npm")).await?;
            std::fs::create_dir_all(dir.join("node_modules")).map_err(error)?;
            write_json(&marker, &json!({"version":m.version,"runtime":m.runtime.kind}))?;
        }
        return Ok("Installation completed".into());
    }
    if operation != "run" && operation != "hook" { return Err("Unknown operation".into()); }
    let action_id = action_id.ok_or("Select an action")?;
    let action = m.actions.get(action_id).ok_or("Action not found")?;
    if !storage::is_installed(&dir, &m) { return Err("Install the tool environment first".into()); }
    let fields = action.get("params").and_then(Value::as_object).cloned().unwrap_or_default();
    let effective = crate::param_patch::form_fields(&fields, &overrides)?;
    let (entry_name, event, params) = if operation == "hook" {
        let event = params["event"].as_str().ok_or("Hook event mismatch")?;
        let index = params["hookIndex"].as_u64().and_then(|n| usize::try_from(n).ok()).ok_or("Hook not found")?;
        let hook = action_hooks(action_id, action)?.into_iter()
            .find(|hook| hook.event == event && hook.index == index).ok_or("Hook not found")?;
        let mut event = json!({"type":hook.event});
        if hook.event == "paramsChange" {
            let keys = params["changedKeys"].as_array().ok_or("Missing changedKeys")?;
            if keys.is_empty() || keys.iter().any(|k| k.as_str().is_none_or(|s| !fields.contains_key(s))) ||
                hook.param_keys.as_ref().is_some_and(|watch| !keys.iter().any(|k| k.as_str().is_some_and(|key| watch.contains(&key)))) {
                return Err("Hook does not match these parameters".into());
            }
            event["changedKeys"] = keys.clone().into();
        }
        (hook.entry, Some(event), values(&effective, &params["values"], false)?)
    } else {
        (action["entry"].as_str().ok_or("Action is missing its entry")?, None, values(&effective, &params, true)?)
    };
    let settings = values(&m.settings, &saved, event.is_none())?;
    let runtime = if m.runtime.kind == "python" { python_venv(&dir).to_string_lossy().into_owned() } else { executable(config, &m.runtime.kind)? };
    check_version(config, &runtime, &m.runtime, event.is_none()).await?;
    let temporary = RunTemp(std::env::temp_dir().join(format!("tooldeck-run-{}", uuid::Uuid::new_v4())));
    let data = dir.join(".tooldeck").join("data");
    let temp = &temporary.0;
    for p in [&data, temp] { std::fs::create_dir_all(p).inspect_err(|e| app_log::io_failure(config, "Create run directory", e)).map_err(error)?; }
    let mut context = json!({"locale":config.locale,"apiVersion":HOST_API_VERSION,"runId":run,"toolId":id,"toolVersion":m.version,"actionId":action_id,"params":params,"settings":settings,"paths":{"tool":dir,"data":data,"temp":temp}});
    if let Some(event) = &event { context["hookEvent"] = event.clone(); }
    let entry = dir.join(entry_name);
    let mut cmd = tool_command(config, &runtime); cmd.current_dir(&dir);
    if m.runtime.kind == "python" {
        prepend_path(&mut cmd, config, Path::new(&runtime).parent().unwrap())?;
        cmd.env("VIRTUAL_ENV", dir.join(".venv")).env_remove("PYTHONHOME").env_remove("PYTHONPATH");
    }
    let mut ipc = None;
    if matches!(m.runtime.kind.as_str(), "python"|"nodejs") {
        let listener = TcpListener::bind("127.0.0.1:0").await.inspect_err(|e| app_log::error(config, "host",
            format!("Bind failed runId={} kind={:?}", app_log::field(run), e.kind()))).map_err(error)?;
        let port = listener.local_addr().map_err(error)?.port();
        let host_dir = temp;
        let (name, source) = if m.runtime.kind == "python" { ("python_host.py", include_str!("../hosts/python_host.py")) } else { ("node_host.mjs", include_str!("../hosts/node_host.mjs")) };
        let host = host_dir.join(name); std::fs::write(&host, source).map_err(error)?;
        cmd.arg(host).arg(&entry).arg(port.to_string()).env("PYTHONUTF8", "1").env("PYTHONUNBUFFERED", "1");
        let app = app.clone(); let run = run.to_owned();
        ipc = Some(tokio::spawn(async move {
            let (mut socket,_) = tokio::time::timeout(Duration::from_secs(15), listener.accept()).await.map_err(error)?.map_err(error)?;
            socket.write_all(format!("{}\n", context).as_bytes()).await.map_err(error)?;
            let (reader, mut writer) = socket.into_split(); let mut lines = BufReader::new(reader).lines();
            let mut seq = 0u64;
            while let Some(line) = lines.next_line().await.map_err(error)? {
                let event: Value = serde_json::from_str(&line).map_err(error)?;
                seq += 1;
                if event["runId"] != run || event["seq"] != seq { return Err("Invalid ctx event sequence".into()); }
                let kind = event["type"].as_str().ok_or("Event is missing type")?;
                if kind == "updateParams" {
                    let valid = crate::param_patch::validate_patch(&fields, &event["payload"]);
                    if let Err(message) = valid {
                        writer.write_all(format!("error: {message}\n").as_bytes()).await.map_err(error)?;
                        return Err(message);
                    }
                }
                if kind == "clearOutput" && !event["payload"].is_null() {
                    writer.write_all(b"error: clearOutput takes no arguments\n").await.map_err(error)?;
                    return Err("clearOutput takes no arguments".into());
                }
                emit(&app, &run, kind, event["payload"].clone());
                writer.write_all(b"ok\n").await.map_err(error)?;
            }
            Ok::<(), String>(())
        }));
    } else {
        if m.runtime.kind == "powershell" { cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-File"]); }
        else { cmd.args(["--noprofile", "--norc"]); }
        cmd.arg(entry);
        if let Some(event) = &event { cmd.env("TOOLDECK_EVENT", event.to_string()); }
        for (prefix, values) in [("TOOLDECK_PARAM_", &params), ("TOOLDECK_SETTING_", &settings)] {
            for (key,value) in values.as_object().unwrap() { cmd.env(format!("{prefix}{}", key.to_ascii_uppercase()), value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string())); }
        }
        for (key,value) in [("LOCALE",config.locale.as_str()),("API_VERSION",HOST_API_VERSION),("RUN_ID",run),("TOOL_ID",id),("TOOL_VERSION",&m.version),("ACTION_ID",action_id)] { cmd.env(format!("TOOLDECK_{key}"), value); }
        for (key,path) in [("TOOL",&dir),("DATA",&data),("TEMP",temp)] { cmd.env(format!("TOOLDECK_{key}_DIR"), path); }
    }
    if event.is_none() { emit(app, run, "log", json!({"message":format!("{} · {}", crate::locale::host_text(&config.locale, "Starting"), action["name"].as_str().unwrap_or(action_id)),"level":"info"})); }
    let timeout = if event.is_some() { 30 } else { action["execution"]["timeoutSeconds"].as_u64().unwrap_or(0) };
    let result = process(config, cmd, app, run, flag, timeout, None).await;
    if let Some(mut ipc) = ipc {
        if result.is_err() && !ipc.is_finished() { ipc.abort(); } else {
            let channel = match tokio::time::timeout(Duration::from_secs(5), &mut ipc).await {
                Ok(joined) => joined.map_err(error).and_then(|r| r),
                Err(_) => { ipc.abort(); Err("The ctx event channel did not close normally".into()) }
            };
            if let Err(e) = channel {
                let reason = match e.as_str() {
                    "Invalid ctx event sequence" => "invalid_sequence",
                    "Event is missing type" => "missing_type",
                    "The ctx event channel did not close normally" => "timeout",
                    _ => "communication_or_protocol",
                };
                app_log::error(config, "host", format!("Event channel failed runId={} reason={reason}", app_log::field(run)));
                if result.is_ok() { return Err(e); }
            }
        }
    }
    result?;
    Ok("Run completed".into())
}
