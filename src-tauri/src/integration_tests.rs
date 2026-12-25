use crate::{model::*, runner, storage};
use serde_json::{json, Value};
use std::{fs, io::Write, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}};


fn fixture(name: &str) -> (Config, String) {
    let root = std::env::temp_dir().join(format!("tooldeck-integration-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let config = Config { show_output_timestamps: true, allow_overwrite_install: false, locale: "en".into(), data_dir: root.to_string_lossy().into(), node_path: which::which("node").unwrap().to_string_lossy().into(), uv_path: std::env::var("TOOLDECK_TEST_UV").unwrap_or_default() };
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples").join(name);
    let archive = root.join("tool.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
    for item in fs::read_dir(&source).unwrap() {
        let item = item.unwrap();
        if item.path().is_file() {
            zip.start_file(item.file_name().to_string_lossy(), zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(&fs::read(item.path()).unwrap()).unwrap();
        }
    }
    zip.finish().unwrap();
    let preview = storage::import_zip(&config, archive.to_str().unwrap()).unwrap();
    assert!(preview.needs_confirmation);
    assert_eq!(preview.version_change, None);
    assert_eq!(preview.restore_settings, None);
    assert!(!storage::tool_dir(&config, &preview.id).unwrap().exists());
    let id = storage::import_zip_confirmed(&config, archive.to_str().unwrap(), Some(&preview)).unwrap().id;
    assert!(storage::import_zip(&config, archive.to_str().unwrap()).is_err());
    (config, id)
}
fn flag() -> Arc<AtomicBool> { Arc::new(AtomicBool::new(false)) }

fn application_log(config: &Config) -> String {
    fs::read_dir(Path::new(&config.data_dir).join("logs")).unwrap()
        .filter_map(|entry| fs::read_to_string(entry.unwrap().path()).ok()).collect()
}

#[test]
fn application_and_tool_log_cleanup_are_independent() {
    let (config, id) = fixture("node-example");
    let root = Path::new(&config.data_dir);
    let dir = root.join("logs");
    let tool = storage::tool_dir(&config, &id).unwrap().join(".tooldeck/logs");
    crate::run_logs::RunLog::new(&config, &id).unwrap().finish().unwrap();
    fs::write(dir.join("notes.log"), "keep").unwrap();
    let nested = dir.join("archive/2026-01-01.log");
    fs::create_dir(dir.join("archive")).unwrap();
    fs::write(&nested, "keep").unwrap();
    assert!(application_log(&config).contains("Import completed"));
    assert_eq!(crate::app_log::clear(&config).unwrap(), 1);
    assert_eq!(crate::app_log::clear(&config).unwrap(), 0);
    assert!(nested.is_file() && tool.is_dir() && dir.join("notes.log").is_file());
    crate::app_log::info(&config, "app", "Resumed");
    assert_eq!(crate::clear_logs(&config, None).unwrap(), 1);
    assert!(nested.is_file() && !tool.exists());
    let contents = application_log(&config);
    assert!(contents.contains("Resumed") && contents.contains("Cleared tool logs"));
    assert!(dir.join("notes.log").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unavailable_application_logs_do_not_block_the_catalog() {
    let (config, _) = fixture("node-example");
    let root = Path::new(&config.data_dir);
    crate::app_log::clear(&config).unwrap();
    fs::remove_dir(root.join("logs")).unwrap();
    fs::write(root.join("logs"), "blocked").unwrap();
    assert_eq!(storage::list(&config).unwrap().len(), 1);
    assert_eq!(fs::read_to_string(root.join("logs")).unwrap(), "blocked");
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn dropped_path_kinds_preserves_order_for_mixed_paths() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let file = dir.join("Cargo.toml");
    let kinds = crate::dropped_path_kinds(vec![file.join("missing"), dir, file]).await.unwrap();
    assert_eq!(kinds, [None, Some("directory"), Some("file")]);
}

#[test]
fn package_filters_apply_before_discovery_and_on_every_replacement() {
    let (mut config, id) = fixture("node-example");
    let root = Path::new(&config.data_dir);
    let dir = storage::tool_dir(&config, &id).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/node-example");
    let original = read_manifest(&dir).unwrap().version;
    storage::delete(&config, &id, storage::DeleteOptions::default()).unwrap();
    config.allow_overwrite_install = true;
    let archive = root.join("filtered.zip");
    let path = archive.to_str().unwrap();
    let options = zip::write::SimpleFileOptions::default();
    for (version, change) in [("9.0.0", None), ("10.0.0", Some(storage::VersionChange::Upgrade)),
        ("10.0.0", Some(storage::VersionChange::Reinstall)), ("9.0.0", Some(storage::VersionChange::Downgrade))] {
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        for item in fs::read_dir(&source).unwrap() {
            let item = item.unwrap();
            if !item.path().is_file() { continue; }
            let name = item.file_name();
            zip.start_file(format!("pkg/{}", name.to_string_lossy()), options).unwrap();
            let bytes = if name == "manifest.yaml" {
                fs::read_to_string(item.path()).unwrap().replace(&format!("version: \"{original}\""), &format!("version: \"{version}\"")).into_bytes()
            } else { fs::read(item.path()).unwrap() };
            zip.write_all(&bytes).unwrap();
        }
        for name in ["tests/manifest.yaml", ".hidden/manifest.yaml", "__MACOSX/manifest.yaml",
            "pkg/.tooldeck/settings.json", "pkg/.tooldeck/data/sessions/state.json", "pkg/.tooldeck/logs/2026-01-01.log", "pkg/.git/config",
            "pkg/.venv/python", "pkg/.env", "pkg/node_modules/x/index.js", "pkg/Tests/test.js",
            "pkg/lib/.config", "pkg/lib/.hidden/key", "pkg/lib/__pycache__/x.pyc", "pkg/lib/TESTS/test.py",
            "pkg/Thumbs.db", "pkg/lib/desktop.ini", "pkg/lib/tests.js", "pkg/lib/file.name.txt"] {
            zip.start_file(name, options).unwrap();
            zip.write_all(b"sample").unwrap();
        }
        zip.add_directory("pkg/lib/node_modules/", options).unwrap();
        zip.finish().unwrap();
        let preview = storage::import_zip(&config, path).unwrap();
        assert_eq!(preview.version_change, change);
        storage::import_zip_confirmed(&config, path, Some(&preview)).unwrap();
        for ignored in [".tooldeck/logs", ".git", ".venv", ".env", "node_modules", "Tests",
            "lib/.config", "lib/.hidden", "lib/__pycache__", "lib/TESTS", "lib/node_modules", "Thumbs.db", "lib/desktop.ini"] {
            assert!(!dir.join(ignored).exists(), "imported {ignored}");
        }
        assert!(dir.join("lib/tests.js").is_file() && dir.join("lib/file.name.txt").is_file());
        let settings = dir.join(".tooldeck/settings.json");
        let session = dir.join(".tooldeck/data/sessions/state.json");
        if change.is_none() {
            assert!(!settings.exists());
            assert!(!session.exists());
            write_json(&settings, &json!({"prefix":"Local"})).unwrap();
            write_json(&session, &json!({"history":"Saved"})).unwrap();
        } else {
            assert_eq!(read_json(&settings)["prefix"], "Local");
            assert_eq!(read_json(&session)["history"], "Saved");
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn reimport_can_restore_or_discard_settings_in_place() {
    for restore in [None, Some(true), Some(false)] {
        let (config, id) = fixture("node-example");
        let dir = storage::tool_dir(&config, &id).unwrap();
        let settings = dir.join(".tooldeck/settings.json");
        write_json(&settings, &json!({"prefix":"Saved","uppercase":true})).unwrap();
        write_json(&dir.join(".tooldeck/installed.json"), &json!({})).unwrap();
        fs::create_dir(dir.join("node_modules")).unwrap();
        storage::delete(&config, &id, storage::DeleteOptions { settings: restore.is_none(), data: true, logs: true }).unwrap();
        let root = Path::new(&config.data_dir);
        assert!(storage::list(&config).unwrap().is_empty());
        assert_eq!(dir.exists(), restore.is_some());
        assert!(!dir.join("node_modules").exists());
        assert!(!dir.join(".tooldeck/installed.json").exists());
        let archive = root.join("tool.zip");
        let path = archive.to_str().unwrap();
        let mut preview = storage::import_zip(&config, path).unwrap();
        assert_eq!(preview.version_change, None);
        assert_eq!(preview.restore_settings, restore.map(|_| true));
        preview.restore_settings = restore;
        if restore.is_some() {
            assert_eq!(read_json(&settings)["prefix"], "Saved");
            fs::write(dir.join("other.txt"), "keep").unwrap();
            assert!(storage::import_zip_confirmed(&config, path, Some(&preview)).is_err());
            assert_eq!(read_json(&settings)["prefix"], "Saved");
            fs::remove_file(dir.join("other.txt")).unwrap();
        }
        storage::import_zip_confirmed(&config, path, Some(&preview)).unwrap();
        assert_eq!(settings.exists(), restore == Some(true));
        let active = storage::list(&config).unwrap().remove(0).settings;
        assert_eq!(active["prefix"], if restore == Some(true) {"Saved"} else {"Hello"});
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn reimport_keeps_data_and_logs_independently_of_settings_and_ignores_packaged_state() {
    let (config, id) = fixture("node-example");
    let root = Path::new(&config.data_dir);
    let dir = storage::tool_dir(&config, &id).unwrap();
    let settings = dir.join(".tooldeck/settings.json");
    let logs = dir.join(".tooldeck/logs");
    let session = dir.join(".tooldeck/data/session.json");
    write_json(&session, &json!({"history":"Local"})).unwrap();
    let archive = root.join("tool.zip");
    let path = archive.to_str().unwrap();
    let file = fs::OpenOptions::new().read(true).write(true).open(&archive).unwrap();
    let mut zip = zip::ZipWriter::new_append(file).unwrap();
    for name in [".tooldeck/settings.json", ".tooldeck/logs/bundled.log", ".tooldeck/data/session.json"] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(br#"{"prefix":"Bundled"}"#).unwrap();
    }
    zip.finish().unwrap();

    write_json(&settings, &json!({"prefix":"Saved"})).unwrap();
    crate::run_logs::RunLog::new(&config, &id).unwrap().finish().unwrap();
    let log = fs::read_dir(&logs).unwrap().next().unwrap().unwrap().path();
    for restore in [true, false] {
        storage::delete(&config, &id, storage::DeleteOptions::default()).unwrap();
        assert!(log.is_file());
        assert_eq!(read_json(&settings)["prefix"], "Saved");
        let mut preview = storage::import_zip(&config, path).unwrap();
        assert_eq!(preview.restore_settings, Some(true));
        preview.restore_settings = None;
        assert!(storage::import_zip_confirmed(&config, path, Some(&preview)).is_err());
        assert_eq!(read_json(&session)["history"], "Local");
        preview.restore_settings = Some(restore);
        storage::import_zip_confirmed(&config, path, Some(&preview)).unwrap();
        assert!(log.is_file());
        assert!(!logs.join("bundled.log").exists());
        assert_eq!(read_json(&session)["history"], "Local");
        assert_eq!(settings.exists(), restore);
        if restore { assert_eq!(read_json(&settings)["prefix"], "Saved"); }
    }
    fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn delete_requires_an_options_object() {
    let (config, id) = fixture("node-example");
    let app: runner::EventSink = Arc::new(|_,_,_|{});
    assert!(runner::job(&app, &config, &id, "delete", "delete", None, json!(null), flag()).await.is_err());
    assert!(storage::tool_dir(&config, &id).unwrap().join("manifest.yaml").is_file());
    fs::remove_dir_all(config.data_dir).unwrap();
}

#[tokio::test]
async fn delete_tool_respects_data_and_log_choices() {
    for data in [false, true] {
        for logs in [false, true] {
            let (config, id) = fixture("node-example");
            let root = Path::new(&config.data_dir);
            let dir = storage::tool_dir(&config, &id).unwrap();
            let data_path = dir.join(".tooldeck/data");
            fs::create_dir_all(&data_path).unwrap();
            fs::write(data_path.join("session.json"), "history").unwrap();
            let other_data = root.join("tools/other/.tooldeck/data");
            fs::create_dir_all(&other_data).unwrap();
            fs::write(other_data.join("keep.txt"), "keep").unwrap();
            for owner in [&id, "other"] {
                let log = crate::run_logs::RunLog::new(&config, owner).unwrap();
                log.record("run", "started", &json!({"toolId":owner}));
                log.finish().unwrap();
            }
            let app: runner::EventSink = Arc::new(|_,_,_|{});
            runner::job(&app,&config,&id,"delete","delete",None,json!({"data":data,"logs":logs}),flag()).await.unwrap();
            assert_eq!(dir.exists(), !logs || !data);
            assert!(storage::list(&config).unwrap().is_empty());
            assert_eq!(data_path.exists(), !data);
            assert!(other_data.join("keep.txt").exists());
            assert_eq!(dir.join(".tooldeck/logs").exists(), !logs);
            assert_eq!(fs::read_dir(root.join("tools/other/.tooldeck/logs")).unwrap().count(), 1);
            let archive = root.join("tool.zip");
            let path = archive.to_str().unwrap();
            let preview = storage::import_zip(&config, path).unwrap();
            assert_eq!(preview.restore_settings, None);
            storage::import_zip_confirmed(&config, path, Some(&preview)).unwrap();
            assert_eq!(dir.join(".tooldeck/logs").exists(), !logs);
            assert_eq!(data_path.exists(), !data);
            if !data { assert_eq!(fs::read_to_string(data_path.join("session.json")).unwrap(), "history"); }
            let remaining = crate::run_logs::clear_tool(&config,"other").unwrap();
            assert_eq!(remaining,1);
            assert!(other_data.join("keep.txt").is_file());
            fs::remove_dir_all(root).unwrap();
        }
    }
}

#[tokio::test]
async fn node_import_install_run_uninstall() {
    
    let events = Arc::new(Mutex::new(Vec::<Value>::new())); let sink=events.clone();
    let app: runner::EventSink = Arc::new(move |run, kind, payload| sink.lock().unwrap().push(json!({"runId":run,"type":kind,"payload":payload})));
    let (config,id)=fixture("node-example"); let dir=storage::tool_dir(&config,&id).unwrap();
    assert!(!storage::list(&config).unwrap()[0].installed);
    let lifecycle = |hook: &str, event: &str| json!({"hookId":hook,"event":event,"values":{}});
    assert!(runner::job(&app,&config,&id,"uninstalled-open","hook",Some("write"),
        lifecycle("onOpen","actionOpen"),flag()).await.is_err());
    fs::create_dir_all(dir.join("test-package")).unwrap();
    fs::write(dir.join("test-package/package.json"),r#"{"name":"tooldeck-test-package","version":"1.0.0","main":"index.js"}"#).unwrap();
    fs::write(dir.join("test-package/index.js"),"module.exports = 'dependency loaded';").unwrap();
    fs::write(dir.join("package.json"),r#"{"type":"module","dependencies":{"tooldeck-test-package":"file:./test-package"}}"#).unwrap();
    let original=fs::read_to_string(dir.join("preview.mjs")).unwrap();
    fs::write(dir.join("original.mjs"), original).unwrap();
    fs::write(dir.join("preview.mjs"),format!(r#"import value from 'tooldeck-test-package';
import {{ main as preview }} from './original.mjs';
export function main(ctx) {{
  if (value !== 'dependency loaded') throw new Error('dependency missing');
  if (ctx.apiVersion !== '{HOST_API_VERSION}') throw new Error('unexpected API version');
  return preview(ctx);
}}"#)).unwrap();
    runner::job(&app,&config,&id,"install-node","install",None,json!({}),flag()).await.unwrap();
    assert!(storage::list(&config).unwrap()[0].installed);
    for (hook, event) in [("onOpen","actionOpen"),("onClose","actionClose"),("onReset","actionReset")] {
        runner::job(&app,&config,&id,event,"hook",Some("write"),lifecycle(hook,event),flag()).await.unwrap();
        assert!(events.lock().unwrap().iter().any(|e| e["runId"] == event && e["payload"]["message"] == format!("{event}: write")));
    }
    write_json(&dir.join(".tooldeck/settings.json"),&json!({"prefix":"Hi","uppercase":false})).unwrap();
    runner::job(&app,&config,&id,"run-node","run",Some("preview"),json!({"name":"Montréal"}),flag()).await.unwrap();
    assert!(events.lock().unwrap().iter().any(|e| e["type"]=="output" && e["payload"]["message"]=="Hi, Montréal!"));
    let diagnostics = application_log(&config);
    assert!(diagnostics.contains("operation=run action=preview runId=run-node"));
    assert!(diagnostics.contains("operation=install") && diagnostics.contains("exitCode=0"));
    assert!(!diagnostics.contains("Montréal") && !diagnostics.contains("runId=actionOpen"));
    // The write form may still be missing its required destination when name loses focus.
    let missing_event = runner::job(&app,&config,&id,"hook-missing-event","hook",Some("write"),
        json!({"hookId":"previewName","changedKeys":["name"],"values":{"name":"Ada"}}),flag()).await;
    assert_eq!(missing_event.unwrap_err(), "Hook event mismatch");
    runner::job(&app,&config,&id,"hook-node","hook",Some("write"),
        json!({"hookId":"previewName","event":"paramsChange","changedKeys":["name"],"values":{"name":"Ada"}}),flag()).await.unwrap();
    let hook_events: Vec<_> = events.lock().unwrap().iter().filter(|e| e["runId"]=="hook-node").cloned().collect();
    assert_eq!(hook_events.len(), 2);
    assert_eq!(hook_events[0]["type"], "clearOutput");
    assert_eq!(hook_events[1]["payload"]["message"], "Name for this greeting: Ada");
    assert!(runner::job(&app,&config,&id,"hook-unmatched","hook",Some("write"),
        json!({"hookId":"previewName","event":"paramsChange","changedKeys":["destination"],"values":{}}),flag()).await.is_err());
    let folder = dir.join("inputs");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("sample.txt"), "example").unwrap();
    runner::job(&app,&config,&id,"discover","hook",Some("inspectFolder"),
        json!({"hookId":"listFiles","event":"paramsChange","changedKeys":["folder"],"values":{"folder":folder}}),flag()).await.unwrap();
    let patch = events.lock().unwrap().iter().find(|e| e["runId"]=="discover" && e["type"]=="updateParams").unwrap()["payload"].clone();
    assert_eq!(patch["sourceFile"]["value"], "sample.txt");
    let overrides = json!({"sourceFile":{"options":patch["sourceFile"]["options"],"visible":true}});
    let run_file = |name: &str| runner::job_with_form(&app,&config,&id,"inspect","run",Some("inspectFolder"),
        json!({"folder":folder,"sourceFile":name}),overrides.clone(),flag());
    run_file("sample.txt").await.unwrap();
    assert!(run_file("unlisted.txt").await.is_err());
    runner::job_with_form(&app,&config,&id,"empty-folder","run",Some("inspectFolder"),
        json!({"folder":folder}),json!({"sourceFile":{"visible":false,"unset":true,"options":[]}}),flag()).await.unwrap();
    runner::job(&app,&config,&id,"uninstall-node","uninstall",None,json!({}),flag()).await.unwrap();
    assert!(!dir.join("node_modules").exists()); assert!(!storage::list(&config).unwrap()[0].installed);
    assert!(dir.join("preview.mjs").exists()); assert_eq!(read_json(&dir.join(".tooldeck/settings.json"))["prefix"],"Hi");
}

#[tokio::test]
async fn python_uv_install_run_uninstall() {
    if std::env::var("TOOLDECK_TEST_UV").is_err() { eprintln!("Set TOOLDECK_TEST_UV to run the uv integration check"); return; }
    let app: runner::EventSink = Arc::new(|_,_,_| {}); let (config,id)=fixture("python-example"); let dir=storage::tool_dir(&config,&id).unwrap();
    let wheel=dir.join("tooldeck_test_dep-1.0.0-py3-none-any.whl");
    let mut zip=zip::ZipWriter::new(fs::File::create(&wheel).unwrap());
    for (name, content) in [
        ("tooldeck_test_dep/__init__.py", "VALUE = 'dependency loaded'\n"),
        ("tooldeck_test_dep-1.0.0.dist-info/METADATA", "Metadata-Version: 2.1\nName: tooldeck-test-dep\nVersion: 1.0.0\n"),
        ("tooldeck_test_dep-1.0.0.dist-info/WHEEL", "Wheel-Version: 1.0\nGenerator: tooldeck-tests\nRoot-Is-Purelib: true\nTag: py3-none-any\n"),
        ("tooldeck_test_dep-1.0.0.dist-info/RECORD", ""),
    ] { zip.start_file(name,zip::write::SimpleFileOptions::default()).unwrap(); zip.write_all(content.as_bytes()).unwrap(); }
    zip.finish().unwrap();
    fs::write(dir.join("requirements.txt"),"./tooldeck_test_dep-1.0.0-py3-none-any.whl\n").unwrap();
    let original=fs::read_to_string(dir.join("preview.py")).unwrap();
    fs::write(dir.join("preview.py"),format!(r#"from tooldeck_test_dep import VALUE
from pathlib import Path
assert VALUE == 'dependency loaded'
{original}
preview = main
def main(ctx):
    data = Path(ctx.paths.data)
    assert data == Path(ctx.paths.tool) / '.tooldeck' / 'data'
    (data / 'session.txt').write_text('saved')
    return preview(ctx)
"#)).unwrap();
    runner::job(&app,&config,&id,"install-python","install",None,json!({}),flag()).await.unwrap();
    assert!(python_venv(&dir).exists()); assert!(storage::list(&config).unwrap()[0].installed);
    runner::job(&app,&config,&id,"run-python","run",Some("preview"),json!({"name":"Montréal"}),flag()).await.unwrap();
    runner::job(&app,&config,&id,"uninstall-python","uninstall",None,json!({}),flag()).await.unwrap();
    assert!(!dir.join(".venv").exists()); assert!(dir.join("preview.py").exists());
    assert_eq!(fs::read_to_string(dir.join(".tooldeck/data/session.txt")).unwrap(), "saved");
}

#[tokio::test]
async fn cancellation_and_timeout() {
    let app: runner::EventSink = Arc::new(|_,_,_| {}); let (config,id)=fixture("node-example"); let dir=storage::tool_dir(&config,&id).unwrap();
    runner::job(&app,&config,&id,"prepare","install",None,json!({}),flag()).await.unwrap();
    fs::write(dir.join("preview.mjs"),"import fs from 'node:fs'; import path from 'node:path'; export async function main(ctx) { if (ctx.paths.data !== path.join(ctx.paths.tool, '.tooldeck', 'data')) throw new Error('unexpected data directory'); fs.writeFileSync(path.join(ctx.paths.data, 'temp-path.txt'),ctx.paths.temp); ctx.log('started'); await new Promise(r=>setTimeout(r,10000)); }").unwrap();
    let cancel=flag(); let signal=cancel.clone();
    tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(500)).await; signal.store(true,Ordering::SeqCst); });
    let result=runner::job(&app,&config,&id,"cancel","run",Some("preview"),json!({"name":"test"}),cancel).await;
    assert_eq!(result.unwrap_err(),"Cancelled");
    let manifest=fs::read_to_string(dir.join("manifest.yaml")).unwrap().replace("timeoutSeconds: 30","timeoutSeconds: 1"); fs::write(dir.join("manifest.yaml"),manifest).unwrap();
    let result=runner::job(&app,&config,&id,"timeout","run",Some("preview"),json!({"name":"test"}),flag()).await;
    assert_eq!(result.unwrap_err(),"Run timed out");
    let temp = fs::read_to_string(dir.join(".tooldeck/data/temp-path.txt")).unwrap();
    assert!(!Path::new(&temp).exists());
    let events: Vec<Value> = fs::read_dir(dir.join(".tooldeck/logs")).unwrap()
        .flat_map(|e| fs::read_to_string(e.unwrap().path()).unwrap().lines().map(|line| serde_json::from_str::<Value>(line).unwrap()).collect::<Vec<_>>()).collect();
    assert!(events.iter().any(|e| e["runId"] == "cancel" && e["type"] == "finished" && e["payload"]["status"] == "cancelled"));
    assert!(events.iter().any(|e| e["runId"] == "timeout" && e["type"] == "finished" && e["payload"]["status"] == "error"));
    let diagnostics = application_log(&config);
    assert!(diagnostics.contains("[WARN] [runner] Cancelled"));
    assert!(diagnostics.contains("[WARN] [runner] Run timed out"));

}

#[test]
fn multi_select_requires_host_api_1_1() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/node-form-controls");
    let manifest = read_manifest(&dir).unwrap();
    assert!(version_matches(HOST_API_VERSION, "^1.0.0").unwrap());
    assert!(!version_matches("1.0.0", &manifest.host_api).unwrap());
    assert!(version_matches("1.1.0", &manifest.host_api).unwrap());
    let fields = manifest.actions["preview"]["params"].as_object().unwrap();
    let effective = crate::param_patch::form_fields(fields, &json!({})).unwrap();
    assert_eq!(values(&effective, &json!({}), true).unwrap()["formats"], json!([]));
    let params = json!({"formats":["pgs","srt"]});
    assert_eq!(values(&effective, &params, true).unwrap()["formats"], params["formats"]);
}

#[test]
fn platform_and_arch_optional() {
    let dir=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../examples/node-example");
    let mut m=read_manifest(&dir).unwrap(); assert!(compatible(&m));
    m.platforms=Some(vec![Platform{os:std::env::consts::OS.into(),arch:None}]); assert!(compatible(&m));
    m.platforms=Some(vec![Platform{os:"unavailable".into(),arch:None}]); assert!(!compatible(&m));
}

#[test]
fn import_reports_the_required_host_api_before_replacing_any_files() {
    let (mut config, id) = fixture("node-example");
    config.locale = "zh-CN".into();
    config.allow_overwrite_install = true;
    let root = Path::new(&config.data_dir);
    let archive = root.join("tool.zip");
    let path = archive.to_str().unwrap();
    let preview = storage::import_zip(&config, path).unwrap();
    let installed = storage::tool_dir(&config, &id).unwrap().join("manifest.yaml");
    let original = fs::read_to_string(&installed).unwrap();
    let mut manifest: Value = serde_yaml::from_str(&original).unwrap();
    manifest["hostApi"] = json!(">=98.0.0 <99.0.0");
    manifest["name"] = json!({"en":"Example","zh-CN":"示例工具"});
    let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
    zip.start_file("manifest.yaml", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(serde_yaml::to_string(&manifest).unwrap().as_bytes()).unwrap();
    zip.finish().unwrap();
    for confirmation in [None, Some(&preview)] {
        let error = storage::import_zip_confirmed(&config, path, confirmation).err().unwrap();
        assert_eq!(serde_json::to_value(error).unwrap(), json!({
            "kind":"incompatibleHostApi", "name":"示例工具", "version":manifest["version"],
            "required":">=98.0.0 <99.0.0", "current":HOST_API_VERSION
        }));
        assert_eq!(fs::read_to_string(&installed).unwrap(), original);
    }
    assert_eq!(serde_json::to_value(ImportError::from("other error")).unwrap(), "other error");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn import_preview_and_upgrade_confirmation() {
    let (config, id) = fixture("node-example");
    let dir = storage::tool_dir(&config, &id).unwrap();
    crate::run_logs::RunLog::new(&config, &id).unwrap().finish().unwrap();
    write_json(&dir.join(".tooldeck/settings.json"), &json!({"prefix":"Active"})).unwrap();
    let original = fs::read_to_string(dir.join("manifest.yaml")).unwrap();
    let current = read_manifest(&dir).unwrap();
    let lock = |version: &str| json!({"version": version, "lockfileVersion": 3, "packages": {"": {"version": version}}});
    write_json(&dir.join("package-lock.json"), &lock(&current.version)).unwrap();
    fs::create_dir_all(dir.join("node_modules")).unwrap();
    fs::write(dir.join("node_modules/retained"), "installed").unwrap();
    write_json(&dir.join(".tooldeck/installed.json"), &json!({"version":current.version})).unwrap();
    let archive = Path::new(&config.data_dir).join("upgrade.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
    for item in fs::read_dir(&dir).unwrap() {
        let item = item.unwrap();
        if item.path().is_file() {
            zip.start_file(item.file_name().to_string_lossy(), zip::write::SimpleFileOptions::default()).unwrap();
            let data = if item.file_name() == "manifest.yaml" { original.replace(&format!("version: \"{}\"", current.version), "version: \"99.0.0\"").into_bytes() }
                else if item.file_name() == "package-lock.json" { serde_json::to_vec(&lock("99.0.0")).unwrap() }
                else { fs::read(item.path()).unwrap() };
            zip.write_all(&data).unwrap();
        }
    }
    zip.finish().unwrap();
    let path = archive.to_str().unwrap();
    let mut preview = storage::import_zip(&config, path).unwrap();
    assert!(preview.needs_confirmation);
    assert_eq!(preview.version_change, Some(storage::VersionChange::Upgrade));
    assert_eq!(preview.restore_settings, None);
    assert_eq!(preview.previous_version.as_deref(), Some(current.version.as_str()));
    assert_eq!(preview.manifest.version, "99.0.0");
    assert_eq!(fs::read_to_string(dir.join("manifest.yaml")).unwrap(), original);
    // A changed description must require a new preview, even at the same version.
    preview.manifest.description.push_str("changed");
    assert!(storage::import_zip_confirmed(&config, path, Some(&preview)).is_err());
    assert_eq!(fs::read_to_string(dir.join("manifest.yaml")).unwrap(), original);
    let preview = storage::import_zip(&config, path).unwrap();
    let result = storage::import_zip_confirmed(&config, path, Some(&preview)).unwrap();
    assert!(!result.needs_confirmation);
    assert_eq!(read_manifest(&dir).unwrap().version, "99.0.0");
    assert_eq!(read_json(&dir.join(".tooldeck/settings.json"))["prefix"], "Active");
    assert_eq!(fs::read_dir(dir.join(".tooldeck/logs")).unwrap().count(), 1);
    assert!(storage::is_installed(&dir, &result.manifest));
    assert!(dir.join("node_modules/retained").is_file());
    fs::remove_dir_all(&config.data_dir).unwrap();
}

#[test]
fn overwrite_install_requires_opt_in_at_preview_and_confirmation() {
    let (config, id) = fixture("node-example");
    let mut saved = serde_json::to_value(&config).unwrap();
    saved["allowOverwriteInstall"] = json!(true);
    let enabled: Config = serde_json::from_value(saved).unwrap();
    let archive = Path::new(&config.data_dir).join("tool.zip");
    let path = archive.to_str().unwrap();
    let dir = storage::tool_dir(&config, &id).unwrap();
    let mut current = read_manifest(&dir).unwrap();
    let incoming = current.version.clone();
    let script = dir.join("preview.mjs");
    let original = fs::read(&script).unwrap();
    write_json(&dir.join(".tooldeck/settings.json"), &json!({"prefix":"Saved"})).unwrap();
    fs::create_dir_all(dir.join("node_modules")).unwrap();
    fs::write(dir.join("node_modules/retained"), "installed").unwrap();

    for (installed, change) in [
        (incoming.as_str(), storage::VersionChange::Reinstall),
        ("99.0.0", storage::VersionChange::Downgrade),
    ] {
        current.version = installed.into();
        fs::write(dir.join("manifest.yaml"), serde_yaml::to_string(&current).unwrap()).unwrap();
        write_json(&dir.join(".tooldeck/installed.json"), &json!({"version":installed})).unwrap();
        fs::write(&script, "local edit").unwrap();
        assert!(storage::import_zip(&config, path).is_err());
        let preview = storage::import_zip(&enabled, path).unwrap();
        assert!(preview.needs_confirmation);
        assert_eq!(preview.previous_version.as_deref(), Some(installed));
        assert_eq!(preview.version_change, Some(change));
        assert_eq!(preview.version, incoming);

        // Turning the setting off after preview must keep the installed files intact.
        assert!(storage::import_zip_confirmed(&config, path, Some(&preview)).is_err());
        assert_eq!(read_manifest(&dir).unwrap().version, installed);
        assert_eq!(fs::read_to_string(&script).unwrap(), "local edit");
        let result = storage::import_zip_confirmed(&enabled, path, Some(&preview)).unwrap();
        assert!(!result.needs_confirmation);
        assert_eq!(result.version_change, preview.version_change);
        assert_eq!(read_manifest(&dir).unwrap().version, incoming);
        assert_eq!(fs::read(&script).unwrap(), original);
        assert_eq!(read_json(&dir.join(".tooldeck/settings.json"))["prefix"], "Saved");
        assert!(storage::is_installed(&dir, &result.manifest));
        assert!(dir.join("node_modules/retained").is_file());
    }
    fs::remove_dir_all(&config.data_dir).unwrap();
}

#[tokio::test]
async fn python_without_packages_requires_venv() {
    if std::env::var("TOOLDECK_TEST_UV").is_err() { return; }
    let (config, id) = fixture("python-example");
    let dir = storage::tool_dir(&config, &id).unwrap();
    let mut manifest = read_manifest(&dir).unwrap();
    manifest.dependencies = None;
    fs::write(dir.join("manifest.yaml"), serde_yaml::to_string(&manifest).unwrap()).unwrap();
    fs::remove_file(dir.join("requirements.txt")).unwrap();
    fs::write(dir.join("preview.py"), r#"import sys, shutil, subprocess
from pathlib import Path
def main(ctx):
    assert ctx.locale == "en"
    assert ctx.apiVersion == "EXPECTED_API"
    assert Path(sys.prefix) == Path(ctx.paths.tool) / ".venv"
    assert sys.prefix != sys.base_prefix
    assert Path(shutil.which("python")) == Path(sys.executable)
    child = subprocess.check_output([sys.executable, "-c", "import sys; print(sys.prefix)"], text=True)
    assert Path(child.strip()) == Path(sys.prefix)
"#.replace("EXPECTED_API", HOST_API_VERSION)).unwrap();
    let app: runner::EventSink = Arc::new(|_,_,_| {});
    let run = || runner::job(&app, &config, &id, "test-run", "run", Some("preview"), json!({"name":"test"}), flag());
    assert!(run().await.is_err());
    assert!(!storage::list(&config).unwrap()[0].installed);
    runner::job(&app, &config, &id, "setup", "install", None, json!({}), flag()).await.unwrap();
    assert!(storage::list(&config).unwrap()[0].installed);
    run().await.unwrap();
    runner::job(&app, &config, &id, "remove", "uninstall", None, json!({}), flag()).await.unwrap();
    assert!(!dir.join(".venv").exists());
    assert!(run().await.is_err());
}
#[tokio::test]
async fn shell_receives_display_language_api_version_and_data_directory() {
    for (kind, example, file, script) in [
        ("powershell", "pws-example", "preview.ps1", r#"if ($env:TOOLDECK_LOCALE -ne 'zh-CN' -or $env:TOOLDECK_API_VERSION -ne 'EXPECTED_API') { exit 1 }
Set-Content -LiteralPath (Join-Path $env:TOOLDECK_DATA_DIR 'session.txt') -Value 'saved'"#),
        ("bash", "bash-example", "preview.sh", r#"test "$TOOLDECK_LOCALE" = zh-CN && test "$TOOLDECK_API_VERSION" = EXPECTED_API && echo saved > "$TOOLDECK_DATA_DIR/session.txt""#),
    ] {
        if which::which(if kind == "bash" { "bash" } else { "pwsh" }).is_err() { continue; }
        let (mut config, id) = fixture(example);
        config.locale = "zh-CN".into();
        let dir = storage::tool_dir(&config, &id).unwrap();
        if !compatible(&read_manifest(&dir).unwrap()) { continue; }
        fs::write(dir.join(file), script.replace("EXPECTED_API", HOST_API_VERSION)).unwrap();
        let app: runner::EventSink = Arc::new(|_,_,_| {});
        runner::job(&app, &config, &id, "shell-locale", "run", Some("preview"), json!({"name":"World"}), flag()).await.unwrap();
        assert_eq!(fs::read_to_string(dir.join(".tooldeck/data/session.txt")).unwrap().trim(), "saved");
    }
}
#[test]
fn saved_locale_drives_catalog_and_document_variants() {
    let (mut config, _) = fixture("python-example");
    let file = Path::new(&config.data_dir).join("config.json");
    let example: Value = serde_yaml::from_str(include_str!("../../examples/python-example/manifest.yaml")).unwrap();
    for (locale, name, title, path) in [
        ("en", "Python Example", "User guide", "README.md"),
        ("zh-CN", example["name"]["zh-CN"].as_str().unwrap(), example["docs"].as_array().unwrap().iter().find(|doc| doc["locale"] == "zh-CN").unwrap()["title"].as_str().unwrap(), "README.zh-CN.md"),
    ] {
        config.locale = locale.into();
        write_json(&file, &config).unwrap();
        let persisted: Config = serde_json::from_value(read_json(&file)).unwrap();
        let tool = storage::list(&persisted).unwrap().pop().unwrap();
        assert_eq!(tool.manifest.name, name);
        let docs = &tool.manifest.docs;
        assert_eq!(docs.len(), 1);
        assert_eq!((&*docs[0].title, &*docs[0].path), (title, path));
        assert!(Path::new(&tool.directory).join(path).is_file());
    }
    let defaults: Config = serde_json::from_value(json!({"dataDir":"example"})).unwrap();
    assert_eq!(defaults.locale, crate::locale::system_locale());
    assert!(!defaults.allow_overwrite_install);
}
