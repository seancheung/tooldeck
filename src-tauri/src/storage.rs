use crate::{app_log, model::*};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{cmp::Ordering, fs, io, path::{Path, PathBuf}};

pub fn tool_dir(config: &Config, id: &str) -> Result<PathBuf> {
    if !valid_tool_id(id) { return Err("Invalid tool ID".into()); }
    Ok(config.tools_root()?.join(id))
}

pub fn initialize_tools_root(config: &Config) -> Result<()> {
    fs::create_dir_all(config.tools_root()?).inspect_err(|e| app_log::io_failure(config, "Initialize library", e)).map_err(error)
}

pub fn checked_tools_root(config: &Config) -> Result<PathBuf> {
    let root = config.tools_root()?;
    if fs::symlink_metadata(root).map_err(error)?.file_type().is_symlink() {
        return Err("Tool directory cannot be an external link".into());
    }
    let resolved = root.canonicalize().map_err(error)?;
    if resolved.components().any(|c| c.as_os_str().eq_ignore_ascii_case(IMPORTS_DIR)) {
        return Err("Choose a tools directory outside the import workspace".into());
    }
    let app = Path::new(&config.data_dir).canonicalize().map_err(error)?;
    if resolved == app || resolved.starts_with(app.join("logs")) {
        return Err("Choose a tools directory separate from the application data and log directories".into());
    }
    Ok(resolved)
}

pub fn open_library(config: &Config) -> Result<fs::ReadDir> {
    initialize_tools_root(config)?;
    checked_tools_root(config)?;
    // Keep normal paths for the UI and the script host, including on Windows.
    fs::read_dir(&config.tools_dir).inspect_err(|e| app_log::io_failure(config, "Read library", e)).map_err(error)
}

// Never follow links out of the library when replacing or pruning tool state.
pub fn checked_tool_dir(config: &Config, id: &str) -> Result<PathBuf> {
    if !valid_tool_id(id) { return Err("Invalid tool ID".into()); }
    let dir = checked_tools_root(config)?.join(id);
    let state = dir.join(".tooldeck");
    for path in [&dir, &state, &state.join("data"), &state.join("logs"), &state.join("settings.json")] {
        if path.try_exists().map_err(error)? && path.canonicalize().map_err(error)? != *path {
            return Err("Tool directory cannot be an external link".into());
        }
    }
    Ok(dir)
}

// A directory without a manifest may contain saved state, but never replace unrelated files.
fn check_retained_files(dir: &Path) -> Result<()> {
    let state = dir.join(".tooldeck");
    for path in [dir, &state] {
        if !path.try_exists().map_err(error)? { continue; }
        for entry in fs::read_dir(path).map_err(error)? {
            let entry = entry.map_err(error)?;
            let name = entry.file_name();
            let kind = entry.file_type().map_err(error)?;
            let allowed = if path == dir { name == ".tooldeck" && kind.is_dir() }
                else { (name == "settings.json" && kind.is_file()) || ((name == "data" || name == "logs") && kind.is_dir()) };
            if !allowed {
                return Err("Tool directory contains unexpected files and has no manifest.yaml".into());
            }
        }
    }
    Ok(())
}
pub fn is_installed(dir: &Path, manifest: &Manifest) -> bool {
    if manifest.runtime.kind != "python" && manifest.dependencies.is_none() {
        return true;
    }
    dir.join(".tooldeck/installed.json").is_file() && match manifest.runtime.kind.as_str() {
        "python" => python_venv(dir).is_file() && dir.join(".venv/pyvenv.cfg").is_file(),
        "nodejs" => dir.join("node_modules").is_dir(),
        _ => false,
    }
}
fn has_tool_files(dir: &Path) -> bool {
    dir.join("manifest.yaml").is_file() || crate::package::recorded_version(dir).is_some()
}

pub fn installed_manifest(dir: &Path, id: &str, locale: &str) -> std::result::Result<Manifest, ImportError> {
    let manifest = load_manifest(dir, locale)?;
    if manifest.id != id { return Err("The tool ID does not match its directory name".into()); }
    Ok(manifest)
}

pub fn saved_settings(dir: &Path) -> Result<Value> {
    match fs::read(dir.join(".tooldeck/settings.json")) {
        Ok(bytes) => serde_json::from_slice::<Value>(&bytes).ok().filter(Value::is_object)
            .ok_or_else(|| "Invalid .tooldeck/settings.json. Expected a JSON object.".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(serde_json::json!({})),
        Err(e) => Err(format!("Cannot read .tooldeck/settings.json: {e}")),
    }
}

// Keep only display metadata from an invalid manifest. Management always targets the
// directory ID, even if the manifest is damaged or claims another tool's ID.
fn display_manifest(dir: &Path, id: &str, locale: &str) -> Manifest {
    let raw = manifest_data(dir).unwrap_or_default();
    let name = &raw["name"];
    let name = name.as_str().or_else(|| name[locale].as_str()).or_else(|| name["en"].as_str())
        .filter(|s| !s.trim().is_empty()).unwrap_or(id);
    let version = raw["version"].as_str().map(str::to_owned)
        .filter(|v| v.parse::<node_semver::Version>().is_ok())
        .or_else(|| crate::package::recorded_version(dir)).unwrap_or_default();
    Manifest { id: id.into(), name: name.into(), version, ..Default::default() }
}

fn load_tool(config: &Config, dir: &Path, id: &str) -> Result<Tool> {
    let manifest = installed_manifest(dir, id, &config.locale).map_err(|err| {
        match &err {
            ImportError::IncompatibleHostApi { required, current, .. } => app_log::warn(config, "catalog",
                format!("Incompatible Host API tool={id} required={} current={current}", app_log::field(required))),
            ImportError::Message(_) => app_log::error(config, "catalog", format!("Manifest validation failed tool={id}")),
        }
        err.into_message()
    })?;
    let settings = saved_settings(dir).and_then(|input| values(&manifest.settings, &input, false))
        .inspect_err(|_| app_log::warn(config, "catalog", format!("Invalid settings tool={id}")))?;
    let installed = is_installed(dir, &manifest);
    let compatible = compatible(&manifest);
    if !compatible { app_log::warn(config, "catalog", format!("Unsupported platform tool={id}")); }
    Ok(Tool { compatible, manifest, directory: dir.to_string_lossy().into(), installed, settings, issue: None })
}

pub fn list(config: &Config) -> Result<Vec<Tool>> {
    let started = std::time::Instant::now();
    let mut tools = vec![];
    for item in open_library(config)? {
        let item = item.inspect_err(|e| app_log::io_failure(config, "Read library entry", e)).map_err(error)?;
        let dir = item.path();
        let Some(id) = dir.file_name().and_then(|s| s.to_str()).filter(|s| valid_tool_id(s)) else { continue };
        let kind = item.file_type().inspect_err(|e| app_log::io_failure(config, "Inspect library entry", e)).map_err(error)?;
        if !kind.is_dir() || !has_tool_files(&dir) { continue; }
        tools.push(load_tool(config, &dir, id).unwrap_or_else(|issue| Tool {
            manifest: display_manifest(&dir, id, &config.locale), directory: dir.to_string_lossy().into(),
            compatible: false, installed: false, settings: serde_json::json!({}), issue: Some(issue),
        }));
    }
    tools.sort_by(|a,b| (a.issue.is_some(), &a.manifest.name).cmp(&(b.issue.is_some(), &b.manifest.name)));
    let issues = tools.iter().filter(|t| t.issue.is_some()).count();
    app_log::info(config, "catalog", format!("Loaded tools count={} issues={issues} duration={}ms", tools.len(), started.elapsed().as_millis()));
    Ok(tools)
}
fn unchanged_dependencies(old_dir: &Path, new_dir: &Path, old: &Manifest, new: &Manifest) -> Result<bool> {
    if old.runtime.kind != new.runtime.kind || old.runtime.version != new.runtime.version || old.runtime.source != new.runtime.source { return Ok(false); }
    if old.dependencies.is_none() && new.dependencies.is_none() {
        return Ok(old.runtime.kind == "python" && is_installed(old_dir, old));
    }
    let (Some(a), Some(b)) = (&old.dependencies, &new.dependencies) else { return Ok(false); };
    if a.manager != b.manager || a.file != b.file || a.lockfile != b.lockfile { return Ok(false); }
    let mut files = vec![a.file.clone()];
    if let Some(lock) = &a.lockfile { files.push(lock.clone()); }
    if a.manager == "npm" {
        for name in ["package-lock.json", "npm-shrinkwrap.json", ".npmrc"] {
            // An undeclared lockfile generated during installation can be retained.
            if new_dir.join(name).exists() { files.push(name.into()); }
        }
    }
    for file in files {
        if !old_dir.join(&file).is_file() { return Ok(false); }
        let old_bytes = fs::read(old_dir.join(&file)).map_err(error)?;
        let new_bytes = fs::read(new_dir.join(&file)).map_err(error)?;
        if a.manager == "npm" && file == a.file {
            let mut old_package: serde_json::Value = serde_json::from_slice(&old_bytes).map_err(error)?;
            let mut new_package: serde_json::Value = serde_json::from_slice(&new_bytes).map_err(error)?;
            for package in [&mut old_package, &mut new_package] {
                if let Some(object) = package.as_object_mut() {
                    for key in ["name", "version", "description", "author", "license", "homepage", "repository", "bugs", "keywords"] { object.remove(key); }
                }
            }
            if old_package != new_package { return Ok(false); }
        } else if a.manager == "npm" && matches!(file.as_str(), "package-lock.json" | "npm-shrinkwrap.json") {
            if npm_lock_dependencies(&old_bytes)? != npm_lock_dependencies(&new_bytes)? { return Ok(false); }
        } else if old_bytes != new_bytes { return Ok(false); }
    }
    Ok(old_dir.join(".tooldeck/installed.json").is_file() && match a.manager.as_str() {
        "pip" => python_venv(old_dir).is_file(),
        "npm" => old_dir.join("node_modules").is_dir(),
        _ => false,
    })
}

fn npm_lock_dependencies(bytes: &[u8]) -> Result<Value> {
    let mut lock: Value = serde_json::from_slice(bytes).map_err(error)?;
    // npm version writes release metadata at both the top level and packages[""].
    // Nested package versions, integrity hashes and resolution data still matter.
    if let Some(top) = lock.as_object_mut() {
        top.remove("name");
        top.remove("version");
    }
    if let Some(root) = lock.pointer_mut("/packages/").and_then(Value::as_object_mut) {
        root.remove("name");
        root.remove("version");
    }
    Ok(lock)
}

#[cfg(test)]
mod dependency_tests {
    use super::*;
    #[test]
    fn npm_lock_ignores_only_root_release_metadata() {
        let lock = serde_json::json!({"version":"1.0.0","lockfileVersion":3,"packages":{
            "":{"version":"1.0.0","dependencies":{"yaml":"^2"}},
            "node_modules/yaml":{"version":"2.9.0","integrity":"original"}
        }});
        let compare = |v: &Value| npm_lock_dependencies(&serde_json::to_vec(v).unwrap()).unwrap();
        let mut newer = lock.clone();
        newer["version"] = "1.1.0".into();
        newer["packages"][""]["version"] = "1.1.0".into();
        assert_eq!(compare(&lock), compare(&newer));
        newer["packages"]["node_modules/yaml"]["version"] = "2.9.1".into();
        assert_ne!(compare(&lock), compare(&newer));
    }
}
#[derive(Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VersionChange { Upgrade, Reinstall, Downgrade }

#[derive(Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub id: String,
    pub name: String,
    pub version: String,
    pub previous_version: Option<String>,
    pub version_change: Option<VersionChange>,
    pub needs_confirmation: bool,
    pub restore_settings: Option<bool>,
    pub manifest: Manifest,
    pub manifest_hash: String,
}
pub type ImportResponse = std::result::Result<ImportResult, ImportError>;

pub fn import_zip(config: &Config, file: &str) -> ImportResponse {
    import_zip_confirmed(config, file, None)
}
pub fn import_zip_confirmed(config: &Config, file: &str, confirmation: Option<&ImportResult>) -> ImportResponse {
    // Stage on the same volume as the tools so replacement and rollback use local renames.
    initialize_tools_root(config)?;
    let imports = checked_tools_root(config)?.join(IMPORTS_DIR);
    fs::create_dir_all(&imports).inspect_err(|e| app_log::io_failure(config, "Create import directory", e)).map_err(error)?;
    if imports.canonicalize().map_err(error)? != imports {
        return Err("Import directory cannot be an external link".into());
    }
    let stage = imports.join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&stage).inspect_err(|e| app_log::io_failure(config, "Create import directory", e)).map_err(error)?;
    let mut phase = "extract";
    let outcome = (|| -> ImportResponse {
        let input = fs::File::open(file).inspect_err(|e| app_log::io_failure(config, "Open tool package", e)).map_err(error)?;
        let prepared = stage.join(".prepared-tool");
        let (manifest, files) = crate::package::extract(input, &prepared, &config.locale)?;
        phase = "manifest";
        validate_manifest_entries(&prepared, &manifest)?;
        phase = "check";
        let manifest_hash = format!("{:x}", Sha256::digest(fs::read(prepared.join("manifest.yaml")).map_err(error)?));
        let dest = checked_tool_dir(config, &manifest.id)?;
        let (previous_version, version_change, preserve_dependencies) = if has_tool_files(&dest) {
            // A broken installation can be replaced, but never trust its runtime or
            // skip the normal version and confirmation rules for the incoming ZIP.
            let current = installed_manifest(&dest, &manifest.id, &config.locale).ok();
            let version = current.as_ref().map(|m| m.version.clone())
                .unwrap_or_else(|| display_manifest(&dest, &manifest.id, &config.locale).version);
            let incoming: node_semver::Version = manifest.version.parse().map_err(error)?;
            let change = match version.parse::<node_semver::Version>().ok().map(|v| incoming.cmp(&v)) {
                Some(Ordering::Greater) => VersionChange::Upgrade,
                Some(Ordering::Less) if config.allow_overwrite_install => VersionChange::Downgrade,
                Some(Ordering::Equal) | None if config.allow_overwrite_install => VersionChange::Reinstall,
                None => return Err("Cannot determine the installed version. Enable “Allow reinstalls and downgrades” in App settings to replace this tool.".into()),
                _ => return Err(format!("Cannot import v{1} over v{0}. Choose a higher version or enable “Allow reinstalls and downgrades” in App settings.", version, manifest.version).into()),
            };
            let preserve = match current {
                Some(m) => unchanged_dependencies(&dest, &prepared, &m, &manifest)?,
                None => false,
            };
            ((!version.is_empty()).then_some(version), Some(change), preserve)
        } else {
            check_retained_files(&dest)?;
            (None, None, false)
        };
        let settings = dest.join(".tooldeck/settings.json");
        let has_settings = settings.is_file();
        let can_restore = has_settings && (version_change.is_none() || saved_settings(&dest).is_err());

        if let Some(confirmed) = confirmation {
            if confirmed.manifest_hash != manifest_hash || confirmed.id != manifest.id || confirmed.version != manifest.version
                || confirmed.previous_version != previous_version || confirmed.version_change != version_change
                || confirmed.restore_settings.is_some() != can_restore
                || serde_json::to_value(&confirmed.manifest).map_err(error)? != serde_json::to_value(&manifest).map_err(error)? {
                return Err("Tool details or version changed. Import and confirm again.".into());
            }
        } else {
            return Ok(ImportResult { id: manifest.id.clone(), name: manifest.name.clone(), version: manifest.version.clone(), previous_version, version_change, needs_confirmation: true, restore_settings: can_restore.then_some(true), manifest, manifest_hash });
        }

        // Capture only the package contents before moving any local state into place.
        phase = "prepare";
        crate::package::record(&prepared, &manifest.version, files)?;
        let restore_settings = confirmation.and_then(|c| c.restore_settings);
        let keep_settings = has_settings && restore_settings != Some(false);
        let retained = [
            (".tooldeck/settings.json", keep_settings),
            (".tooldeck/data", dest.join(".tooldeck/data").is_dir()),
            (".tooldeck/logs", dest.join(".tooldeck/logs").is_dir()),
        ];
        let backup = stage.join(".previous-tool");
        phase = "replace";
        if dest.try_exists().map_err(error)? { fs::rename(&dest, &backup).map_err(error)?; }
        let mut moved = Vec::new();
        let replacement = (|| -> io::Result<()> {
            if preserve_dependencies || retained.iter().any(|(_, keep)| *keep) {
                fs::create_dir_all(prepared.join(".tooldeck"))?;
            }
            for (name, keep) in retained {
                if keep {
                    fs::rename(backup.join(name), prepared.join(name))?;
                    moved.push(name);
                }
            }
            if preserve_dependencies {
                let environment = if manifest.runtime.kind == "python" { ".venv" } else { "node_modules" };
                for name in [environment, ".tooldeck/installed.json"] {
                    fs::rename(backup.join(name), prepared.join(name))?;
                    moved.push(name);
                }
                if manifest.runtime.kind == "nodejs" {
                    for name in ["package-lock.json", "npm-shrinkwrap.json"] {
                        if !prepared.join(name).exists() && backup.join(name).is_file() {
                            fs::copy(backup.join(name), prepared.join(name))?;
                        }
                    }
                }
            }
            fs::rename(&prepared, &dest)
        })();
        if let Err(e) = replacement {
            phase = "rollback";
            for name in moved.iter().rev() {
                if let Err(restore_error) = fs::rename(prepared.join(name), backup.join(name)) {
                    return Err(format!("Import failed: {e}. Restore failed: {restore_error}. Backup: {0}", stage.display()).into());
                }
            }
            if backup.exists() {
                if let Err(restore_error) = fs::rename(&backup, &dest) {
                    // Leave the backup intact in this transaction's private directory.
                    return Err(format!("Import failed: {e}. Restore failed: {restore_error}. Backup: {}", backup.display()).into());
                }
            }
            app_log::warn(config, "import", format!("Rolled back replacement tool={}", manifest.id));
            phase = "replace";
            return Err(error(e).into());
        }
        let change = match version_change {
            Some(VersionChange::Upgrade) => "Upgrade", Some(VersionChange::Reinstall) => "Reinstall",
            Some(VersionChange::Downgrade) => "Downgrade", None => "Import",
        };
        let settings_status = match restore_settings {
            Some(true) => "restored", Some(false) => "discarded", None if keep_settings => "preserved", None => "defaults",
        };
        app_log::info(config, "import", format!("{change} completed tool={} from={} to={} settings={settings_status} dependenciesReused={preserve_dependencies}",
            manifest.id, previous_version.as_deref().unwrap_or("-"), manifest.version));
        Ok(ImportResult { id: manifest.id.clone(), name: manifest.name.clone(), version: manifest.version.clone(), previous_version, version_change, needs_confirmation: false, restore_settings, manifest, manifest_hash })
    })();
    if let Err(err) = &outcome {
        match err {
            ImportError::IncompatibleHostApi {required, current, ..} => app_log::warn(config, "import",
                format!("Incompatible Host API required={} current={current}", app_log::field(required))),
            ImportError::Message(message) if message.starts_with("Cannot import v") || message.starts_with("Cannot determine the installed version") =>
                app_log::warn(config, "import", "Reinstall or downgrade blocked by application settings"),
            ImportError::Message(message) if message.starts_with("Tool details or version changed") =>
                app_log::warn(config, "import", "Import cancelled because the preview changed"),
            ImportError::Message(_) => app_log::error(config, "import", format!("Import failed phase={phase}")),
        }
    }
    if outcome.is_ok() || !stage.join(".previous-tool").exists() {
        if let Err(e) = fs::remove_dir_all(stage) { app_log::io_failure(config, "Remove import directory", &e); }
    }
    outcome
}
pub fn clear_data(config: &Config, id: &str) -> Result<()> {
    let result = (|| {
        let dir = checked_tool_dir(config, id)?;
        // A failed manifest validation must not prevent cleanup. Retained state
        // from a deleted tool, on the other hand, has no active tool to manage.
        if !has_tool_files(&dir) { return Err("Tool not found".into()); }
        empty_data_dir(&dir.join(".tooldeck/data"))
            .map_err(|e| format!("Could not clear all run data: {e}"))
    })();
    let target = app_log::field(id);
    match &result {
        Ok(()) => app_log::info(config, "tools", format!("Cleared run data tool={target}")),
        Err(_) => app_log::error(config, "tools", format!("Run data cleanup failed tool={target}")),
    }
    result
}

fn empty_data_dir(data: &Path) -> io::Result<()> {
    fs::create_dir_all(data)?;
    for item in fs::read_dir(data)? {
        let entry = item?;
        let kind = entry.file_type()?;
        // Windows uses RemoveDirectory for links to directories and junctions.
        #[cfg(windows)]
        if std::os::windows::fs::FileTypeExt::is_symlink_dir(&kind) {
            fs::remove_dir(entry.path())?;
            continue;
        }
        if kind.is_dir() { fs::remove_dir_all(entry.path())?; }
        else { fs::remove_file(entry.path())?; }
    }
    Ok(())
}

pub fn uninstall(config: &Config, id: &str) -> Result<()> {
    let dir = tool_dir(config, id)?;
    let _ = read_manifest(&dir)?;
    for name in [".venv", "node_modules"] { let path = dir.join(name); if path.exists() { fs::remove_dir_all(path).map_err(error)?; } }
    let marker = dir.join(".tooldeck/installed.json"); if marker.exists() { fs::remove_file(marker).map_err(error)?; }
    Ok(())
}

#[derive(Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DeleteOptions { pub settings: bool, pub data: bool, pub logs: bool }

pub fn delete(config: &Config, id: &str, options: DeleteOptions) -> Result<()> {
    let dir = checked_tool_dir(config, id)?;
    if !has_tool_files(&dir) { return Err("Tool not found".into()); }
    if options.logs { crate::run_logs::clear_tool(config, id)?; }
    let state = dir.join(".tooldeck");
    let logs = state.join("logs");
    let retained = [
        ("settings.json", !options.settings && state.join("settings.json").is_file()),
        ("data", !options.data && state.join("data").is_dir()),
        ("logs", logs.is_dir() && fs::read_dir(&logs).map_err(error)?.next().is_some()),
    ];
    if !retained.iter().any(|(_, keep)| *keep) { return fs::remove_dir_all(dir).map_err(error); }

    // Leave retained files in place. Remove the manifest last so deletion can be retried.
    for path in [&dir, &state] {
        for entry in fs::read_dir(path).map_err(error)? {
            let entry = entry.map_err(error)?;
            let name = entry.file_name();
            if path == &dir && (name == ".tooldeck" || name == "manifest.yaml") { continue; }
            if path == &state && retained.iter().any(|(item, keep)| *keep && name == *item) { continue; }
            if entry.file_type().map_err(error)?.is_dir() { fs::remove_dir_all(entry.path()).map_err(error)?; }
            else { fs::remove_file(entry.path()).map_err(error)?; }
        }
    }
    match fs::remove_file(dir.join("manifest.yaml")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result.map_err(error),
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection { pub node: Option<String>, pub uv: Option<String>, pub powershell: Option<String>, pub bash: Option<String> }
pub fn find_executable(config: &Config, name: &str) -> Option<PathBuf> {
    which::which_in(name, config.search_path(), std::env::current_dir().ok()?).ok()
}

pub fn detect(config: &Config) -> Detection {
    let find = |name: &str| find_executable(config, name).map(|p| p.to_string_lossy().into());
    let uv = find("uv").or_else(|| {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
        let path = PathBuf::from(home).join(if cfg!(windows) { ".local/bin/uv.exe" } else { ".local/bin/uv" });
        path.is_file().then(|| path.to_string_lossy().into())
    });
    Detection { node: find("node"), uv, powershell: find("pwsh"), bash: find("bash") }
}
