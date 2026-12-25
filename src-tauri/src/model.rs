use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{collections::{BTreeMap, HashSet}, ffi::OsString, fs, path::{Path, PathBuf}};

pub const HOST_API_VERSION: &str = "1.3.1";

pub type Result<T> = std::result::Result<T, String>;
pub fn error(e: impl std::fmt::Display) -> String { e.to_string() }


#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    // Only the host can set the application data root. It never comes from JSON or IPC.
    #[serde(skip)] pub data_dir: String,
    #[serde(default)] pub tools_dir: PathBuf,
    #[serde(default)] pub show_output_timestamps: bool,
    #[serde(default)] pub allow_overwrite_install: bool,
    #[serde(default = "crate::locale::system_locale")] pub locale: String,
    #[serde(default)] pub node_path: String,
    #[serde(default)] pub uv_path: String,
    #[serde(default)] pub environment_variables: BTreeMap<String, String>,
}

impl Config {
    pub fn with_data_dir(mut self, data_dir: String) -> Self {
        self.data_dir = data_dir;
        if self.tools_dir.as_os_str().is_empty() {
            self.tools_dir = self.default_tools_dir();
        }
        self
    }

    pub fn default_tools_dir(&self) -> PathBuf {
        Path::new(&self.data_dir).join("tools")
    }

    pub fn tools_root(&self) -> Result<&Path> {
        if !self.tools_dir.is_absolute() { return Err("Tools directory must be an absolute path".into()); }
        Ok(&self.tools_dir)
    }

    pub fn validate_environment(&self) -> Result<()> {
        let mut names = HashSet::new();
        for (name, value) in &self.environment_variables {
            if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit())
                || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || value.contains(['\0', '\n', '\r']) {
                return Err("Invalid environment variable name or value".into());
            }
            let upper = name.to_ascii_uppercase();
            if upper.starts_with("TOOLDECK_") {
                return Err("Variable names starting with TOOLDECK_ are reserved".into());
            }
            if cfg!(windows) && !names.insert(upper) {
                return Err("Duplicate environment variable name".into());
            }
        }
        Ok(())
    }

    pub fn search_path(&self) -> Option<OsString> {
        self.environment_variables.iter()
            .find(|(key, _)| *key == "PATH" || cfg!(windows) && key.eq_ignore_ascii_case("PATH"))
            .map(|(_, value)| OsString::from(value))
            .or_else(|| std::env::var_os("PATH"))
    }

    pub fn view(self) -> ConfigView {
        ConfigView { default_tools_dir: self.default_tools_dir(), config: self }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigView {
    #[serde(flatten)] config: Config,
    default_tools_dir: PathBuf,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub manifest_version: u32,
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub version: String,
    #[serde(default)] pub description: String,
    pub host_api: String,
    pub runtime: Runtime,
    pub platforms: Option<Vec<Platform>>,
    pub dependencies: Option<Dependencies>,
    #[serde(default)] pub settings: Map<String, Value>,
    pub actions: Map<String, Value>,
    #[serde(default)] pub docs: Vec<Document>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Runtime { pub kind: String, pub version: String, pub source: String }
#[derive(Clone, Serialize, Deserialize)]
pub struct Platform { pub os: String, pub arch: Option<Vec<String>> }
#[derive(Clone, Serialize, Deserialize)]
pub struct Dependencies { pub manager: String, pub file: String, pub lockfile: Option<String> }
#[derive(Clone, Serialize, Deserialize)]
pub struct Document { #[serde(skip_serializing_if = "Option::is_none")] pub locale: Option<String>, pub id: String, pub title: String, pub path: String }
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub manifest: Manifest,
    pub directory: String,
    pub installed: bool,
    pub compatible: bool,
    pub settings: Value,
    pub issue: Option<String>,
}

// Keep ordinary import errors as strings for the existing diagnostic catalog.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ImportError {
    IncompatibleHostApi { name: String, version: String, required: String, current: &'static str },
    #[serde(untagged)]
    Message(String),
}

impl From<String> for ImportError {
    fn from(message: String) -> Self { Self::Message(message) }
}
impl From<&str> for ImportError {
    fn from(message: &str) -> Self { Self::Message(message.into()) }
}
impl ImportError {
    pub fn into_message(self) -> String {
        match self {
            Self::Message(message) => message,
            Self::IncompatibleHostApi { required, current, .. } =>
                format!("This tool requires host API {required}. Current host API: {current}."),
        }
    }
}

pub const IMPORTS_DIR: &str = ".imports";

pub fn valid_tool_id(id: &str) -> bool {
    !matches!(id, "" | "." | "..") && !id.trim_end_matches('.').eq_ignore_ascii_case(IMPORTS_DIR)
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

pub fn read_manifest(dir: &Path) -> Result<Manifest> {
    read_manifest_for(dir, "en")
}
pub fn read_manifest_for(dir: &Path, locale: &str) -> Result<Manifest> {
    load_manifest(dir, locale).map_err(ImportError::into_message)
}

pub fn manifest_data(dir: &Path) -> Result<Value> {
    let text = fs::read_to_string(dir.join("manifest.yaml")).map_err(|e| format!("Cannot read manifest.yaml: {e}"))?;
    serde_yaml::from_str(&text).map_err(|e| format!("Invalid manifest.yaml: {e}"))
}

pub fn load_manifest(dir: &Path, locale: &str) -> std::result::Result<Manifest, ImportError> {
    let m = parse_import_manifest(manifest_data(dir)?, locale)?;
    validate_manifest_entries(dir, &m)?;
    Ok(m)
}

pub fn parse_import_manifest(raw: Value, locale: &str) -> std::result::Result<Manifest, ImportError> {
    if raw.get("hooks").is_some() {
        return Err("Declare hooks on individual actions. Root-level hooks are unsupported.".into());
    }
    let m: Manifest = serde_json::from_value(crate::locale::localize_manifest(raw, locale)?)
        .map_err(|e| format!("Invalid manifest.yaml: {e}"))?;
    if m.manifest_version != 1 { return Err("Only manifestVersion 1 is supported".into()); }
    let _: node_semver::Version = m.version.parse().map_err(|e| format!("Invalid tool version: {e}"))?;
    if !valid_tool_id(&m.id) { return Err("Invalid tool ID".into()); }
    if m.actions.is_empty() { return Err("The tool must define at least one action".into()); }
    if !matches!(m.runtime.kind.as_str(), "python"|"nodejs"|"bash"|"powershell") || m.runtime.source != "system" { return Err("Invalid runtime declaration".into()); }
    let _: node_semver::Range = m.runtime.version.parse().map_err(error)?;
    if !version_matches(HOST_API_VERSION, &m.host_api)? {
        return Err(ImportError::IncompatibleHostApi {
            name: m.name, version: m.version, required: m.host_api, current: HOST_API_VERSION,
        });
    }
    Ok(m)
}

// Indices are local to an action and event. A shared entry file is never an identifier.
pub struct ActionHook<'a> {
    pub event: &'static str,
    pub index: usize,
    pub entry: &'a str,
    pub param_keys: Option<Vec<&'a str>>,
}

pub fn action_hooks<'a>(id: &str, action: &'a Value) -> Result<Vec<ActionHook<'a>>> {
    let mut hooks = Vec::new();
    for (field, event) in [
        ("onOpen", "open"), ("onClose", "close"),
        ("onReset", "reset"), ("onParamsChange", "paramsChange"),
    ] {
        let Some(value) = action.get(field) else { continue };
        let handlers = value.as_array().filter(|items| !items.is_empty())
            .ok_or_else(|| format!("Expected a nonempty hook array at {id}.{field}"))?;
        for (index, handler) in handlers.iter().enumerate() {
            let invalid = || format!("Invalid hook: {id}.{field}[{index}]");
            let handler = handler.as_object().ok_or_else(invalid)?;
            let entry = handler.get("entry").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).ok_or_else(invalid)?;
            if handler.keys().any(|k| k != "entry" && k != "paramKeys") {
                return Err(invalid());
            }
            let param_keys = if let Some(keys) = handler.get("paramKeys") {
                let invalid_keys = || format!("Invalid paramKeys for hook {id}.{field}[{index}]");
                let keys = keys.as_array().filter(|keys| event == "paramsChange" && !keys.is_empty())
                    .ok_or_else(invalid_keys)?;
                let mut seen = HashSet::new();
                let mut names = Vec::with_capacity(keys.len());
                for key in keys {
                    let name = key.as_str().ok_or_else(invalid_keys)?;
                    if !seen.insert(name) || action["params"].get(name).is_none() {
                        return Err(invalid_keys());
                    }
                    names.push(name);
                }
                Some(names)
            } else { None };
            hooks.push(ActionHook { event, index, entry, param_keys });
        }
    }
    Ok(hooks)
}

pub fn validate_manifest_entries(dir: &Path, m: &Manifest) -> Result<()> {
    if let Some(platforms) = &m.platforms {
        if platforms.is_empty() { return Err("platforms cannot be empty".into()); }
        for p in platforms { if p.arch.as_ref().is_some_and(|v| v.is_empty()) { return Err("arch cannot be empty".into()); } }
    }
    if m.settings.values().any(|field| field.get("availableWhen").is_some()) {
        return Err("availableWhen applies only to action parameters".into());
    }
    validate_fields(&m.settings, matches!(m.runtime.kind.as_str(), "bash"|"powershell"))?;
    let root = fs::canonicalize(dir).map_err(error)?;
    let mut entries = HashSet::new();
    for (key, action) in &m.actions {
        if !valid_key(key) { return Err(format!("Invalid action key: {key}")); }
        let entry = action["entry"].as_str().ok_or("Action is missing its entry")?;
        let file = fs::canonicalize(dir.join(entry)).map_err(|e| format!("Entry {entry}: {e}"))?;
        if !file.is_file() || !entries.insert(file) { return Err("Each action requires its own entry file".into()); }
        if let Some(fields) = action.get("params").and_then(Value::as_object) { validate_fields(fields, matches!(m.runtime.kind.as_str(), "bash"|"powershell"))?; }
        for hook in action_hooks(key, action)? {
            let entry = fs::canonicalize(dir.join(hook.entry)).map_err(|e| format!("Entry {}: {e}", hook.entry))?;
            if Path::new(hook.entry).is_absolute() || !entry.starts_with(&root) || !entry.is_file() {
                return Err(format!("Invalid hook entry: {}", hook.entry));
            }
        }
    }
    if let Some(d) = &m.dependencies {
        if !matches!((m.runtime.kind.as_str(), d.manager.as_str()), ("python", "pip")|("nodejs", "npm")) { return Err("Dependency manager does not match the runtime".into()); }
        if !dir.join(&d.file).is_file() { return Err(format!("Dependency file does not exist: {0}", d.file)); }
        if let Some(lock) = &d.lockfile { if !dir.join(lock).is_file() { return Err(format!("Lockfile does not exist: {lock}")); } }
    }
    Ok(())
}
fn valid_key(key: &str) -> bool { key.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') }
fn condition_matches(condition: &Value, fields: &Map<String, Value>, supplied: &Value) -> Result<bool> {
    let op = condition["op"].as_str().ok_or("Condition is missing op")?;
    if op == "not" {
        if !condition["cond"].is_object() || condition.get("key").is_some() || condition.get("value").is_some() {
            return Err("not requires a single condition object in cond. Use ne for inequality.".into());
        }
        return Ok(!condition_matches(&condition["cond"], fields, supplied)?);
    }
    if matches!(op, "and" | "or") {
        let children = condition["cond"].as_array().ok_or("Compound conditions require a cond array")?;
        let mut result = op == "and";
        for child in children {
            let matches = condition_matches(child, fields, supplied)?;
            if op == "and" { result &= matches; } else { result |= matches; }
        }
        return Ok(result);
    }
    let key = condition["key"].as_str().ok_or("Condition is missing key")?;
    let field = fields.get(key).ok_or_else(|| format!("Unknown parameter {key}"))?;
    let actual = supplied.get(key).or_else(|| field["schema"].get("default"));
    let expected_list = || condition["value"].as_array()
        .ok_or_else(|| format!("Condition {op} requires an array value"));
    let includes = |item: &Value| actual.and_then(Value::as_array)
        .is_some_and(|items| items.iter().any(|v| json_equal(v, item)));
    match op {
        "null" => Ok(actual.is_none_or(Value::is_null)),
        "notNull" => Ok(actual.is_some_and(|v| !v.is_null())),
        "empty" | "notEmpty" => {
            let empty = actual.is_none_or(|v| v.is_null() || v.as_str() == Some("") || v.as_array().is_some_and(Vec::is_empty));
            Ok(if op == "empty" { empty } else { !empty })
        }
        "eq" | "ne" => {
            let expected = condition.get("value").ok_or("Comparison is missing value")?;
            // JSON numbers have one type in the form, including nested values.
            let equal = actual.is_some_and(|v| json_equal(v, expected));
            Ok(if op == "eq" { equal } else { !equal })
        }
        "in" | "notIn" => {
            let choices = expected_list()?;
            let found = actual.is_some_and(|v| choices.iter().any(|item| json_equal(v, item)));
            Ok(if op == "in" { found } else { !found })
        }
        "includes" | "notIncludes" => {
            let expected = condition.get("value").ok_or("Comparison is missing value")?;
            let found = includes(expected);
            Ok(if op == "includes" { found } else { !found })
        }
        "includesAny" => Ok(expected_list()?.iter().any(includes)),
        "includesAll" => {
            let expected = expected_list()?;
            Ok(actual.is_some_and(Value::is_array) && expected.iter().all(includes))
        }
        "gt" | "gte" | "lt" | "lte" => {
            let expected = condition["value"].as_f64().ok_or("Numeric comparisons require a numeric value")?;
            let Some(number) = actual.and_then(Value::as_f64) else { return Ok(false); };
            Ok(match op { "gt" => number > expected, "gte" => number >= expected,
                          "lt" => number < expected, _ => number <= expected })
        }
        _ => Err(format!("Unknown condition operator {op}")),
    }
}

pub(crate) fn json_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(i,j)| json_equal(i,j)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k,v)| y.get(k).is_some_and(|w| json_equal(v,w))),
        _ => a == b,
    }
}

pub(crate) fn multi_select(field: &Value) -> bool {
    field["ui"]["component"] == "select" && field["ui"]["multiple"] == true
}

pub(crate) fn option_schema(field: &Value) -> &Value {
    if multi_select(field) { &field["schema"]["items"] } else { &field["schema"] }
}

fn validate_fields(fields: &Map<String, Value>, shell: bool) -> Result<()> {
    let mut keys = HashSet::new();
    for (key, field) in fields {
        if !valid_key(key) { return Err(format!("Invalid field key: {key}")); }
        if shell && !keys.insert(key.to_ascii_uppercase()) { return Err(format!("Conflicting environment variable name: {key}")); }
        if let Some(condition) = field.get("availableWhen") {
            condition_matches(condition, fields, &Value::Null)
                .map_err(|e| format!("Invalid availableWhen on {key}: {e}"))?;
        }
        if field.get("env").is_some() { return Err(format!("Unknown property on {key}")); }
        if let Some(multiple) = field["ui"].get("multiple") {
            if !multiple.is_boolean() || !matches!(field["ui"]["component"].as_str(), Some("file" | "select")) {
                return Err(format!("{key}: ui.multiple must be a boolean on a file or select field"));
            }
        }
        if multi_select(field) {
            if field["schema"]["type"] != "array" || !field["schema"]["items"].is_object() ||
                field["schema"].get("enum").is_some() || field["schema"].get("prefixItems").is_some() {
                return Err(format!("{key}: multiple select requires an array schema with an items schema"));
            }
        } else if field["ui"]["multiple"] == true {
            if field["schema"]["type"] != "array" || field["schema"]["items"]["type"] != "string" {
                return Err(format!("{key}: multiple files require a string array schema"));
            }
            if field["ui"].get("mode").is_some_and(|v| v != "open") {
                return Err(format!("{key}: multiple files require open mode"));
            }
        }
        let validator = jsonschema::validator_for(field.get("schema").ok_or(format!("Missing schema for {key}"))?).map_err(error)?;
        if multi_select(field) && field["schema"].get("default").is_some_and(|v| !validator.is_valid(v)) {
            return Err(format!("{key}: invalid multiple select default"));
        }
        if let Some(options) = field["ui"].get("options") {
            if field["ui"].get("component").is_some_and(|c| c != "select") {
                return Err(format!("{key}: ui.options applies only to select"));
            }
            let choices = option_schema(field)["enum"].as_array().ok_or_else(|| {
                if multi_select(field) { format!("{key}: ui.options requires schema.items.enum") }
                else { format!("{key}: ui.options requires schema.enum") }
            })?;
            let options = options.as_array().ok_or(format!("{key}: ui.options must be an array"))?;
            let mut seen = Vec::new();
            for option in options {
                let value = option.get("value").ok_or(format!("{key}: option is missing value"))?;
                if option.get("label").is_some_and(|v| v.as_str().is_none_or(|s| s.trim().is_empty())) {
                    return Err(format!("{key}: option label must be a nonempty string"));
                }
                if !choices.iter().any(|v| json_equal(v, value)) || seen.iter().any(|&v| json_equal(v, value)) {
                    return Err(format!("{key}: option values must be unique members of the enum"));
                }
                seen.push(value);
            }
        }
    }
    Ok(())
}
pub fn values(fields: &Map<String, Value>, supplied: &Value, check_required: bool) -> Result<Value> {
    let mut result = Map::new();
    for (key, field) in fields {
        let value = supplied.get(key).or_else(|| field["schema"].get("default"));
        if let Some(value) = value {
            if check_required {
                let validator = jsonschema::validator_for(&field["schema"]).map_err(error)?;
                if let Err(e) = validator.validate(value) { return Err(format!("{key}: {e}")); }
                if multi_select(field) && field["required"] == true && value.as_array().is_some_and(Vec::is_empty) {
                    let visible = field.get("availableWhen").map(|c| condition_matches(c, fields, supplied)).transpose()?.unwrap_or(true);
                    if visible { return Err(format!("Enter a value for {key}")); }
                }
                if let Some(rule) = field.get("path") {
                    let paths: Vec<&Value> = if let Some(items) = value.as_array() { items.iter().collect() } else { vec![value] };
                    for item in paths {
                    let p = Path::new(item.as_str().ok_or("Expected a path or an array of paths")?);
                    if !p.is_absolute() { return Err(format!("{key}: choose an absolute path")); }
                    if rule["mustExist"] == true && !p.exists() { return Err(format!("{key}: path does not exist")); }
                    if p.exists() && ((rule["kind"] == "directory" && !p.is_dir()) || (rule["kind"] == "file" && !p.is_file())) { return Err(format!("{key}: unexpected path type")); }
                    }
                }
            }
            result.insert(key.clone(), value.clone());
        } else if check_required && field["required"] == true {
            let visible = match field.get("availableWhen") {
                Some(condition) => condition_matches(condition, fields, supplied)?,
                None => true,
            };
            if visible { return Err(format!("Enter a value for {key}")); }
        }
    }
    Ok(Value::Object(result))
}
pub fn compatible(m: &Manifest) -> bool {
    let os = match std::env::consts::OS { "macos"=>"macos", "windows"=>"windows", _=>"linux" };
    let arch = match std::env::consts::ARCH { "x86_64"=>"amd64", "aarch64"=>"arm64", a=>a };
    m.platforms.as_ref().is_none_or(|ps| ps.iter().any(|p| p.os == os && p.arch.as_ref().is_none_or(|a| a.iter().any(|v| v == arch))))
}
pub fn version_matches(version: &str, range: &str) -> Result<bool> {
    let version: node_semver::Version = version.trim().trim_start_matches('v').parse().map_err(error)?;
    let range: node_semver::Range = range.parse().map_err(error)?;
    Ok(range.satisfies(&version))
}
#[cfg(test)]
pub fn read_json(path: &Path) -> Value { fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| serde_json::json!({})) }
pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    if let Some(parent) = path.parent() { fs::create_dir_all(parent).map_err(error)?; }
    fs::write(path, serde_json::to_vec_pretty(value).map_err(error)?).map_err(error)
}
pub fn python_venv(dir: &Path) -> PathBuf { dir.join(if cfg!(windows) { ".venv/Scripts/python.exe" } else { ".venv/bin/python" }) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_arrays_are_scoped_to_one_action_and_event() {
        use serde_json::json;
        let action = json!({
            "params": {"name": {}, "folder": {}},
            "onOpen": [{"entry":"shared.mjs"}],
            "onParamsChange": [{"entry":"shared.mjs","paramKeys":["folder","name"]},{"entry":"other.mjs"}]
        });
        let hooks = action_hooks("preview", &action).unwrap();
        assert_eq!(hooks.len(), 3);
        assert_eq!((hooks[0].event, hooks[0].index), ("open", 0));
        assert_eq!((hooks[1].event, hooks[1].index), ("paramsChange", 0));
        assert_eq!(hooks[1].param_keys.as_deref(), Some(["folder","name"].as_slice()));
        assert_eq!((hooks[2].event, hooks[2].index), ("paramsChange", 1));
        assert_eq!(hooks[2].param_keys, None);
        for declaration in [
            json!([]), json!(null), json!({"entry":"a"}), json!([null]), json!(["a"]),
            json!([{}]), json!([{"entry":"  "}]), json!([{"entry":"a","event":"open"}]),
            json!([{"entry":"a","id":"other"}]), json!([{"entry":"a","paramKeys":null}]),
            json!([{"entry":"a","paramKeys":[]}]), json!([{"entry":"a","paramKeys":"name"}]),
            json!([{"entry":"a","paramKeys":["name","name"]}]), json!([{"entry":"a","paramKeys":[1]}]),
        ] {
            let mut invalid = action.clone();
            invalid["onParamsChange"] = declaration;
            assert!(action_hooks("preview", &invalid).is_err(), "{invalid}");
        }
        for field in ["onOpen","onClose","onReset"] {
            let mut invalid = action.clone();
            invalid[field] = json!([{"entry":"a","paramKeys":["name"]}]);
            assert!(action_hooks("preview", &invalid).is_err());
        }
    }

    #[test] fn empty_condition_controls_required() {
        use serde_json::json;
        let mut fields = json!({"name":{"schema":{}}, "note":{"required":true,"schema":{"type":"string"},
            "availableWhen":{"op":"empty","key":"name"}}});
        assert!(validate_fields(fields.as_object().unwrap(), false).is_ok());
        for input in [json!({}), json!({"name":null}), json!({"name":""}), json!({"name":[]})] {
            assert!(values(fields.as_object().unwrap(), &input, true).is_err());
        }
        for name in [json!(" "), json!("text"), json!(0), json!(false), json!([null])] {
            assert!(values(fields.as_object().unwrap(), &json!({"name":name}), true).is_ok());
        }
        fields["name"]["schema"]["default"] = json!("default");
        assert!(values(fields.as_object().unwrap(), &json!({}), true).is_ok());
    }

    #[test]
    fn typed_conditions_agree_with_form_visibility() {
        use serde_json::json;
        let cases: Vec<Value> = serde_json::from_str(include_str!("../../tests/fixtures/available-when.json")).unwrap();
        for case in cases {
            let condition = &case["condition"];
            let fields = json!({
                "input":{"schema":{}},
                "note":{"schema":{"type":"string"},"required":true,"availableWhen":condition}
            });
            let fields = fields.as_object().unwrap();
            validate_fields(fields, false).unwrap();
            for (key, visible) in [("show", true), ("hide", false)] {
                for input in case[key].as_array().unwrap() {
                    let error = values(fields, input, true).err();
                    assert_eq!(error.as_deref(), visible.then_some("Enter a value for note"), "{condition} with {input}");
                }
            }
        }
    }

    #[test]
    fn list_operators_validate_operands_even_in_unused_branches() {
        use serde_json::json;
        let mut fields = json!({
            "formats":{"schema":{"type":"array","items":{"type":"string"},"default":[]}},
            "note":{"schema":{},"availableWhen":{"op":"or","cond":[{"op":"empty","key":"formats"},null]}}
        });
        for op in ["in", "notIn", "includesAny", "includesAll", "includes", "notIncludes"] {
            let mut condition = json!({"op":op,"key":"formats"});
            fields["note"]["availableWhen"]["cond"][1] = condition.clone();
            assert!(validate_fields(fields.as_object().unwrap(), false).is_err(), "{op}");
            condition["value"] = json!("ass");
            fields["note"]["availableWhen"]["cond"][1] = condition;
            let result = validate_fields(fields.as_object().unwrap(), false);
            if matches!(op, "includes" | "notIncludes") {
                result.unwrap();
            } else {
                assert_eq!(result.unwrap_err(), format!("Invalid availableWhen on note: Condition {op} requires an array value"));
            }
        }
    }

    #[test]
    fn not_requires_one_valid_condition_and_propagates_child_errors() {
        use serde_json::json;
        let mut fields = json!({"mode":{"schema":{}}, "note":{"schema":{}}});
        for condition in [
            json!({"op":"not"}), json!({"op":"not","key":"mode","value":"basic"}),
            json!({"op":"not","cond":null}), json!({"op":"not","cond":false}),
            json!({"op":"not","cond":[{"op":"empty","key":"mode"}]}),
            json!({"op":"not","key":"mode","cond":{"op":"empty","key":"mode"}}),
        ] {
            fields["note"]["availableWhen"] = condition;
            let err = validate_fields(fields.as_object().unwrap(), false).unwrap_err();
            assert!(err.contains("single condition object") && err.contains("ne for inequality"), "{err}");
        }
        for (child, reason) in [
            (json!({}), "Condition is missing op"),
            (json!({"op":"ne","key":"mode"}), "Comparison is missing value"),
            (json!({"op":"empty","key":"missing"}), "Unknown parameter missing"),
            (json!({"op":"or","cond":[{"op":"empty","key":"mode"},{"op":"in","key":"mode","value":1}]}),
             "Condition in requires an array value"),
        ] {
            fields["note"]["availableWhen"] = json!({"op":"not","cond":child});
            assert_eq!(validate_fields(fields.as_object().unwrap(), false).unwrap_err(),
                       format!("Invalid availableWhen on note: {reason}"));
        }
    }

    #[test] fn conditional_required() {
        use serde_json::json;
        let fields = json!({
            "name":{"required":true,"schema":{"type":"string","minLength":1},"availableWhen":{"op":"and","cond":[
                {"op":"ne","key":"mode","value":"basic"},
                {"op":"or","cond":[{"op":"gte","key":"count","value":2},{"op":"null","key":"count"}]}
            ]}},
            "mode":{"schema":{"type":"string","default":"basic"}},
            "count":{"schema":{"type":["integer","null"],"default":1}}
        });
        let fields = fields.as_object().unwrap();
        assert!(validate_fields(fields, false).is_ok());
        assert!(values(fields, &json!({}), true).is_ok());
        assert!(values(fields, &json!({"mode":"advanced","count":2}), true).is_err());
        assert!(values(fields, &json!({"mode":"advanced","count":null}), true).is_err());
        assert!(values(fields, &json!({"mode":"advanced","count":1}), true).is_ok());
        assert!(values(fields, &json!({"name":""}), true).is_err());
        assert_eq!(values(fields, &json!({"name":"saved"}), true).unwrap()["name"], "saved");
        assert!(condition_matches(&json!({"op":"eq","key":"missing","value":1}),fields,&Value::Null).is_err());
    }

    #[test] fn multiple_file_paths() {
        let fields = serde_json::json!({"files":{"required":true,"schema":{"type":"array","items":{"type":"string"},"minItems":1,"uniqueItems":true},"ui":{"component":"file","multiple":true,"mode":"open"},"path":{"kind":"file","mustExist":true}}});
        let fields = fields.as_object().unwrap();
        assert!(validate_fields(fields, false).is_ok());
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(values(fields, &serde_json::json!({"files":[path]}), true).is_ok());
        for input in [serde_json::json!({}), serde_json::json!({"files":[]}), serde_json::json!({"files":[path,"relative.mp3"]}), serde_json::json!({"files":[path,path]}), serde_json::json!({"files":[path,env!("CARGO_MANIFEST_DIR")]}), serde_json::json!({"files":[path, path.join("missing.wav")]})] {
            assert!(values(fields, &input, true).is_err());
        }
    }
    #[test]
    fn multiple_select_schema_and_values() {
        use serde_json::json;
        let mut fields = json!({"formats":{
            "schema":{"type":"array","items":{"enum":["srt","ass",1,"1"]},"uniqueItems":true,"default":[]},
            "ui":{"component":"select","multiple":true,"options":[{"value":"srt","label":"SRT"}]}
        }});
        assert!(validate_fields(fields.as_object().unwrap(), false).is_ok());
        assert_eq!(values(fields.as_object().unwrap(), &json!({}), true).unwrap()["formats"], json!([]));
        let input = json!({"formats":[1,"1","ass"]});
        assert_eq!(values(fields.as_object().unwrap(), &input, true).unwrap(), input);
        for invalid in [json!("srt"), json!(["srt","srt"]), json!(["unknown"])] {
            assert!(values(fields.as_object().unwrap(), &json!({"formats":invalid}), true).is_err());
        }
        fields["formats"]["required"] = json!(true);
        assert!(values(fields.as_object().unwrap(), &json!({}), true).is_err());
        for change in [
            json!({"schema":{"type":"string","enum":["srt"]}}),
            json!({"schema":{"type":"array"}}),
            json!({"schema":{"type":"array","items":{"enum":["srt"]},"default":["bad"]}}),
            json!({"ui":{"component":"select","multiple":true,"options":[{"value":"bad"}]}}),
            json!({"ui":{"component":"directory","multiple":true}}),
        ] {
            let mut invalid = fields.clone();
            invalid["formats"].as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
            assert!(validate_fields(invalid.as_object().unwrap(), false).is_err());
        }
    }
    #[test] fn select_option_labels() {
        let mut fields = serde_json::json!({"mode": {"schema": {"enum": ["render", "extract", 1, true, null]}, "ui": {"options": [{"value": "render", "label": "Render page"}, {"value": 1, "label": "One"}, {"value": null, "label": "None"}]}}});
        assert!(validate_fields(fields.as_object().unwrap(), false).is_ok());
        assert_eq!(values(fields.as_object().unwrap(), &serde_json::json!({"mode":"render"}), true).unwrap()["mode"], "render");
        for options in [serde_json::json!([{"value":"other","label":"Unknown"}]), serde_json::json!([{"value":"render","label":""}]), serde_json::json!([{"label":"Missing"}]), serde_json::json!([{"value":1,"label":"One"},{"value":1,"label":"Duplicate"}]), serde_json::json!({})] {
            fields["mode"]["ui"]["options"] = options;
            assert!(validate_fields(fields.as_object().unwrap(), false).is_err());
        }
    }
    #[test] fn version_ranges() { assert!(version_matches("3.12.1", ">=3.10.0 <4.0.0").unwrap()); assert!(!version_matches("18.0.0", ">=22 <23").unwrap()); }
    #[test] fn defaults_and_validation() {
        let fields = serde_json::json!({"count":{"schema":{"type":"integer","minimum":1,"default":2}}, "name":{"schema":{"type":"string"},"required":true}});
        assert!(values(fields.as_object().unwrap(), &serde_json::json!({}), true).is_err());
        assert_eq!(values(fields.as_object().unwrap(), &serde_json::json!({"name":"test"}), true).unwrap()["count"], 2);
    }
}
