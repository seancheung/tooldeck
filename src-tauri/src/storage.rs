use crate::{app_log, model::*};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{cmp::Ordering, fs, io, path::{Path, PathBuf}};

pub fn tool_dir(config: &Config, id: &str) -> Result<PathBuf> {
    if !valid_tool_id(id) { return Err("Invalid tool ID".into()); }
    Ok(Path::new(&config.data_dir).join("tools").join(id))
}

// Never follow links out of the library when replacing or pruning tool state.
pub fn checked_tool_dir(config: &Config, id: &str) -> Result<PathBuf> {
    if !valid_tool_id(id) { return Err("Invalid tool ID".into()); }
    let base = Path::new(&config.data_dir).canonicalize().map_err(error)?;
    let tools = base.join("tools");
    let dir = tools.join(id);
    let state = dir.join(".tooldeck");
    for path in [&tools, &dir, &state, &state.join("data"), &state.join("logs"), &state.join("settings.json")] {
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
pub fn list(config: &Config) -> Result<Vec<Tool>> {
    let started = std::time::Instant::now();
    let root = Path::new(&config.data_dir).join("tools");
    fs::create_dir_all(&root).inspect_err(|e| app_log::io_failure(config, "Initialize library", e)).map_err(error)?;
    let mut tools = vec![];
    for item in fs::read_dir(root).inspect_err(|e| app_log::io_failure(config, "Read library", e)).map_err(error)? {
        let dir = item.map_err(error)?.path();
        if !dir.join("manifest.yaml").exists() { continue; }
        let m = read_manifest_for(&dir, &config.locale).inspect_err(|_| {
            let id = dir.file_name().and_then(|s| s.to_str()).filter(|s| valid_tool_id(s)).unwrap_or("unknown");
            app_log::error(config, "catalog", format!("Manifest validation failed tool={id}"));
        })?;
        let settings = values(&m.settings, &read_json(&dir.join(".tooldeck/settings.json")), false)
            .inspect_err(|_| app_log::warn(config, "catalog", format!("Invalid settings tool={}", m.id)))?;
        let installed = is_installed(&dir, &m);
        if !compatible(&m) { app_log::warn(config, "catalog", format!("Unsupported platform tool={}", m.id)); }
        tools.push(Tool { compatible: compatible(&m), manifest: m, directory: dir.to_string_lossy().into(), installed, settings, issue: None });
    }
    tools.sort_by(|a,b| a.manifest.name.cmp(&b.manifest.name));
    app_log::info(config, "catalog", format!("Loaded tools count={} duration={}ms", tools.len(), started.elapsed().as_millis()));
    Ok(tools)
}
fn copy_dir(source: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest).map_err(error)?;
    for item in fs::read_dir(source).map_err(error)? {
        let item = item.map_err(error)?;
        if item.file_type().map_err(error)?.is_dir() { copy_dir(&item.path(), &dest.join(item.file_name()))?; }
        else { fs::copy(item.path(), dest.join(item.file_name())).map_err(error)?; }
    }
    Ok(())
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

// Filter before extraction so ignored manifests, settings and dependencies cannot
// affect package discovery, validation or the upgrade comparison.
fn ignored_package_entry(path: &Path, is_dir: bool) -> bool {
    let mut parts = path.components().peekable();
    while let Some(part) = parts.next() {
        let std::path::Component::Normal(name) = part else { continue; };
        let name = name.to_string_lossy();
        if name.starts_with('.') { return true; }
        let directory = is_dir || parts.peek().is_some();
        let excluded: &[&str] = if directory {
            &["node_modules", "tests", "__pycache__", "__MACOSX"]
        } else {
            &["Thumbs.db", "desktop.ini"]
        };
        if excluded.iter().any(|item| name.eq_ignore_ascii_case(item)) { return true; }
    }
    false
}

pub fn import_zip(config: &Config, file: &str) -> ImportResponse {
    import_zip_confirmed(config, file, None)
}
pub fn import_zip_confirmed(config: &Config, file: &str, confirmation: Option<&ImportResult>) -> ImportResponse {
    let stage = Path::new(&config.data_dir).join(".imports").join(uuid::Uuid::new_v4().to_string());
    fs::create_dir_all(&stage).inspect_err(|e| app_log::io_failure(config, "Create import directory", e)).map_err(error)?;
    let mut phase = "extract";
    let outcome = (|| -> ImportResponse {
        let input = fs::File::open(file).inspect_err(|e| app_log::io_failure(config, "Open tool package", e)).map_err(error)?;
        let mut zip = zip::ZipArchive::new(input).map_err(error)?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(error)?;
            let relative = entry.enclosed_name().ok_or("Invalid ZIP entry path")?;
            if relative.components().any(|c| c == std::path::Component::ParentDir) {
                return Err("Invalid ZIP entry path".into());
            }
            if ignored_package_entry(&relative, entry.is_dir()) { continue; }
            let dest = stage.join(relative);
            if entry.is_dir() { fs::create_dir_all(&dest).map_err(error)?; }
            else { fs::create_dir_all(dest.parent().unwrap()).map_err(error)?; let mut output = fs::File::create(dest).map_err(error)?; io::copy(&mut entry, &mut output).map_err(error)?; }
        }
        phase = "manifest";
        let source = if stage.join("manifest.yaml").is_file() { stage.clone() } else {
            let candidates: Vec<_> = fs::read_dir(&stage).map_err(error)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.join("manifest.yaml").is_file()).collect();
            if candidates.len() != 1 { return Err("Expected manifest.yaml at the ZIP root or in a single top-level folder".into()); }
            candidates[0].clone()
        };
        let manifest = read_import_manifest(&source, &config.locale)?;
        phase = "check";
        let manifest_hash = format!("{:x}", Sha256::digest(fs::read(source.join("manifest.yaml")).map_err(error)?));
        let dest = checked_tool_dir(config, &manifest.id)?;
        let (previous_version, version_change, preserve_dependencies) = if dest.join("manifest.yaml").try_exists().map_err(error)? {
            let current = read_manifest(&dest)?;
            let incoming: node_semver::Version = manifest.version.parse().map_err(error)?;
            let current_version: node_semver::Version = current.version.parse().map_err(error)?;
            let change = match incoming.cmp(&current_version) {
                Ordering::Greater => VersionChange::Upgrade,
                Ordering::Equal if config.allow_overwrite_install => VersionChange::Reinstall,
                Ordering::Less if config.allow_overwrite_install => VersionChange::Downgrade,
                _ => return Err(format!("Cannot import v{1} over v{0}. Choose a higher version or enable “Allow reinstalls and downgrades” in App settings.", current.version, manifest.version).into()),
            };
            let preserve = unchanged_dependencies(&dest, &source, &current, &manifest)?;
            (Some(current.version), Some(change), preserve)
        } else {
            check_retained_files(&dest)?;
            (None, None, false)
        };
        let settings = dest.join(".tooldeck/settings.json");
        let has_settings = settings.is_file();
        let can_restore = previous_version.is_none() && has_settings;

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

        // Prepare the complete replacement before touching the existing tool.
        phase = "prepare";
        let prepared = stage.join(".prepared-tool");
        if source == stage {
            // Keep the destination outside the source tree during recursive copy.
            let temporary = Path::new(&config.data_dir).join(".imports").join(format!("prepared-{}", uuid::Uuid::new_v4()));
            if let Err(e) = copy_dir(&source, &temporary) { let _ = fs::remove_dir_all(&temporary); return Err(e.into()); }
            fs::rename(temporary, &prepared).map_err(error)?;
        } else { copy_dir(&source, &prepared)?; }
        let restore_settings = confirmation.and_then(|c| c.restore_settings);
        let keep_settings = has_settings && restore_settings != Some(false);
        let retained = [
            (".tooldeck/settings.json", keep_settings),
            (".tooldeck/data", dest.join(".tooldeck/data").is_dir()),
            (".tooldeck/logs", dest.join(".tooldeck/logs").is_dir()),
        ];
        fs::create_dir_all(dest.parent().unwrap()).map_err(error)?;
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
                    // Keep the backup if restoration fails; do not remove it with the staging folder.
                    let recovery = Path::new(&config.data_dir).join(format!("recovery-{}", uuid::Uuid::new_v4()));
                    let recovered = fs::rename(&backup, &recovery);
                    return Err(format!("Import failed: {e}. Restore failed: {restore_error}. Backup: {} ({recovered:?})", recovery.display()).into());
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
            ImportError::Message(message) if message.starts_with("Cannot import v") =>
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
    if !dir.join("manifest.yaml").is_file() { return Err("Tool not found".into()); }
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
    fs::remove_file(dir.join("manifest.yaml")).map_err(error)
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection { pub node: Option<String>, pub uv: Option<String>, pub powershell: Option<String>, pub bash: Option<String> }
pub fn detect() -> Detection {
    fn find(name: &str) -> Option<String> { which::which(name).ok().map(|p| p.to_string_lossy().into()) }
    let uv = find("uv").or_else(|| {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
        let path = PathBuf::from(home).join(if cfg!(windows) { ".local/bin/uv.exe" } else { ".local/bin/uv" });
        path.is_file().then(|| path.to_string_lossy().into())
    });
    Detection { node: find("node"), uv, powershell: find("pwsh"), bash: find("bash") }
}
