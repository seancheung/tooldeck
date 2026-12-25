use crate::model::{action_hooks, error, parse_import_manifest, write_json, ImportError, Manifest, Result};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

const RECORD: &str = ".tooldeck/package.json";
const IGNORE_FILE: &str = ".tooldeckignore";
const MANIFEST: &str = "manifest.yaml";

fn reserved(name: &str, directory: bool) -> bool {
    let excluded: &[&str] = if directory {
        &["node_modules", "test", "tests", "__pycache__", "__MACOSX"]
    } else {
        &["Thumbs.db", "desktop.ini"]
    };
    name.starts_with('.') || excluded.iter().any(|item| name.eq_ignore_ascii_case(item))
}

fn rules(mut reader: impl Read) -> Result<Gitignore> {
    let mut text = String::new();
    reader.read_to_string(&mut text).map_err(|_| "Cannot read .tooldeckignore as UTF-8")?;
    let mut builder = GitignoreBuilder::new(".");
    for (index, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        builder.add_line(None, line)
            .map_err(|e| format!("Invalid .tooldeckignore line {}: {e}", index + 1))?;
    }
    builder.build().map_err(|e| format!("Invalid .tooldeckignore: {e}"))
}

fn required_files(manifest: &Manifest, docs: &[String]) -> Result<BTreeSet<PathBuf>> {
    let mut files = BTreeSet::from([PathBuf::from(MANIFEST)]);
    let mut require = |name: &str| -> Result<()> {
        let mut path = PathBuf::new();
        let mut parts = Path::new(name).components().peekable();
        while let Some(part) = parts.next() {
            if part == Component::CurDir { continue; }
            let Component::Normal(part) = part else {
                return Err(format!("Invalid package-relative path in manifest.yaml: {name}"));
            };
            let part = part.to_string_lossy();
            if part.contains(['\0', ':', '\\']) {
                return Err(format!("Invalid package-relative path in manifest.yaml: {name}"));
            }
            if reserved(&part, parts.peek().is_some()) {
                return Err(format!("File referenced by manifest.yaml is excluded by system rules: {name}"));
            }
            path.push(part.as_ref());
        }
        if path.as_os_str().is_empty() || name.ends_with(['/', '\\']) {
            return Err(format!("Invalid package-relative path in manifest.yaml: {name}"));
        }
        files.insert(path);
        Ok(())
    };
    if let Some(icon) = &manifest.icon { require(icon)?; }
    if let Some(deps) = &manifest.dependencies {
        require(&deps.file)?;
        if let Some(lock) = &deps.lockfile { require(lock)?; }
    }
    for (id, action) in &manifest.actions {
        require(action["entry"].as_str().ok_or("Action is missing its entry")?)?;
        for hook in action_hooks(id, action)? { require(hook.entry)?; }
    }
    for path in docs { require(path)?; }
    Ok(files)
}

// Resolve the package root before matching patterns, regardless of ZIP entry order.
pub fn extract(archive: File, dest: &Path, locale: &str) -> std::result::Result<(Manifest, Vec<PathBuf>), ImportError> {
    let mut zip = zip::ZipArchive::new(archive).map_err(error)?;
    let mut entries = Vec::new();
    let mut roots = Vec::new();
    for index in 0..zip.len() {
        let entry = zip.by_index_raw(index).map_err(error)?;
        let mut path = PathBuf::new();
        let mut skip = false;
        let name = entry.name().replace('\\', "/");
        let mut parts = Path::new(&name).components().peekable();
        while let Some(part) = parts.next() {
            if part == Component::CurDir { continue; }
            let Component::Normal(part) = part else { return Err("Invalid ZIP entry path".into()); };
            let part = part.to_str().ok_or("Invalid ZIP entry path")?;
            if part.contains(['\0', ':']) { return Err("Invalid ZIP entry path".into()); }
            let directory = entry.is_dir() || parts.peek().is_some();
            if reserved(part, directory) && (directory || part != IGNORE_FILE) { skip = true; }
            path.push(part);
        }
        if skip || path.as_os_str().is_empty() { continue; }
        if !entry.is_dir() && path.ends_with(MANIFEST) && path.components().count() <= 2 {
            roots.push((path.parent().unwrap().to_owned(), index));
        }
        entries.push((index, path, entry.is_dir()));
    }
    let (root, index) = if let Some(&(_, index)) = roots.iter().find(|(path, _)| path.as_os_str().is_empty()) {
        (PathBuf::new(), index)
    } else if roots.len() == 1 {
        roots.pop().unwrap()
    } else {
        return Err("Expected manifest.yaml at the ZIP root or in a single top-level folder".into());
    };
    let raw: serde_json::Value = serde_yaml::from_reader(zip.by_index(index).map_err(error)?).map_err(error)?;
    // Localization selects one document per ID, but every language must be installed.
    let docs = raw["docs"].as_array().into_iter().flatten()
        .map(|doc| doc["path"].as_str().map(str::to_owned).ok_or("Document is missing path"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let manifest = parse_import_manifest(raw, locale)?;
    let mut required = required_files(&manifest, &docs)?;
    let config = root.join(IGNORE_FILE);
    let filter = match entries.iter().find(|(_, path, _)| *path == config) {
        Some((index, _, _)) => rules(zip.by_index(*index).map_err(error)?)?,
        None => Gitignore::empty(),
    };
    let mut files = Vec::new();
    for (index, path, directory) in entries {
        let Ok(relative) = path.strip_prefix(&root) else { continue };
        if relative.as_os_str().is_empty() || relative.ends_with(IGNORE_FILE) { continue; }
        // Protected files bypass even a matching ancestor. Siblings still follow Git rules.
        let protected = !directory && required.remove(relative);
        if !protected && relative.ancestors().take_while(|p| !p.as_os_str().is_empty())
            .any(|p| filter.matched(p, directory || p != relative).is_ignore()) { continue; }
        let target = dest.join(relative);
        if directory {
            fs::create_dir_all(target).map_err(error)?;
        } else {
            fs::create_dir_all(target.parent().unwrap()).map_err(error)?;
            let mut output = File::create_new(target).map_err(error)?;
            io::copy(&mut zip.by_index(index).map_err(error)?, &mut output).map_err(error)?;
            files.push(relative.to_owned());
        }
    }
    if let Some(path) = required.first() {
        let name = path.to_string_lossy().replace('\\', "/");
        return Err(format!("File referenced by manifest.yaml is missing from the ZIP: {name}").into());
    }
    Ok((manifest, files))
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Package {
    version: String,
    imported_at: chrono::DateTime<chrono::Utc>,
    files: BTreeMap<String, String>,
}

fn digest(path: &Path) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hash)?;
    Ok(format!("sha256:{:x}", hash.finalize()))
}

pub fn record(root: &Path, version: &str, paths: Vec<PathBuf>) -> Result<()> {
    let mut files = BTreeMap::new();
    for path in paths {
        let hash = digest(&root.join(&path)).map_err(error)?;
        files.insert(path.to_string_lossy().replace('\\', "/"), hash);
    }
    write_json(&root.join(RECORD), &Package {
        version: version.into(), imported_at: chrono::Utc::now(), files,
    })
}

#[derive(Default, Serialize)]
pub struct Integrity {
    pub total: usize,
    pub modified: Vec<String>,
    pub missing: Vec<String>,
    pub unreadable: Vec<String>,
    pub added: Vec<String>,
}

fn read_record(root: &Path) -> Result<Package> {
    let record = root.join(RECORD);
    let invalid = "Invalid package file list";
    if !fs::symlink_metadata(&record).is_ok_and(|m| m.is_file()) {
        return Err("Package file list is unavailable".into());
    }
    let file = File::open(record).map_err(|_| "Package file list is unavailable")?;
    let package: Package = serde_json::from_reader(io::BufReader::new(file)).map_err(|_| invalid)?;
    if !package.files.contains_key(MANIFEST) || package.files.iter().any(|(name, hash)| {
        name.contains(['\\', '\0', ':']) ||
        name.split('/').any(|s| s.is_empty() || s.starts_with('.')) ||
        !hash.strip_prefix("sha256:").is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
    }) {
        return Err(invalid.into());
    }
    Ok(package)
}

// A retained settings/data directory has no package record. No file hashes are computed here.
pub fn recorded_version(root: &Path) -> Option<String> {
    read_record(root).ok().map(|record| record.version).filter(|v| v.parse::<node_semver::Version>().is_ok())
}

pub fn check(root: &Path) -> Result<Integrity> {
    let mut package = read_record(root)?;
    // Only open files discovered on disk. The stored names are lookup keys, never paths to follow.
    let mut result = Integrity { total: package.files.len(), ..Default::default() };
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        for item in fs::read_dir(&dir).map_err(error)? {
            let item = item.map_err(error)?;
            let kind = item.file_type().map_err(error)?;
            if reserved(&item.file_name().to_string_lossy(), kind.is_dir()) { continue; }
            let path = item.path();
            let name = path.strip_prefix(root).map_err(error)?.to_string_lossy().replace('\\', "/");
            if kind.is_dir() {
                dirs.push(path);
            } else if let Some(expected) = package.files.remove(&name) {
                if !kind.is_file() {
                    result.unreadable.push(name);
                    continue;
                }
                match digest(&path) {
                    Ok(hash) if hash != expected => result.modified.push(name),
                    Ok(_) => (),
                    Err(_) => result.unreadable.push(name),
                }
            } else {
                result.added.push(name);
            }
        }
    }
    result.missing = package.files.into_keys().collect();
    result.modified.sort();
    result.added.sort();
    result.unreadable.sort();
    Ok(result)
}
