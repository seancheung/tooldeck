# Developing a ToolDeck tool package

English | [简体中文](tool-development.zh-CN.md) · [Project overview](../README.md)

<a id="overview"></a>

## 1. Categories and reading order

Start with the inventory, then read the relevant declarations, call contracts and examples. Sections 6–9 collect the ctx inventory, properties and functions; section 10 explains hook triggers.

| Section | Contents |
| --- | --- |
| [2. Minimal package](#quick-start) | Importable manifest and entry example |
| [3. Manifest and environment](#manifest) | Identity, compatibility, runtime, dependencies, actions and docs |
| [4. Form declarations](#forms) | Field inventory, component inventory, paths and conditions |
| [5. Execution and entry points](#execution) | Processes, timeouts, Python/Node.js entries and shell variables |
| [6. ctx inventory by category](#ctx-reference) | Complete inventories grouped by input, identity, paths, output and control |
| [7. ctx properties](#ctx-properties) | Individual input, metadata and path properties |
| [8. ctx output functions](#ctx-output-functions) | log, json, progress, link, details and table |
| [9. ctx form and output controls](#ctx-controls) | updateParams and clearOutput |
| [10. Action hooks and events](#hooks) | onParamsChange, onOpen, onClose and onReset |
| [11. Navigation, reset and output order](#session-state) | Retained state, reset scope and message ordering |
| [12. Localization and release checks](#localization) | Locale fallback, bundled docs and release checks |

<a id="quick-start"></a>

## 2. Minimal package

Create a folder with two UTF-8 files. Save the following as `manifest.yaml`. It declares one action with a required text field.

~~~yaml
manifestVersion: 1
id: org.example.greeting
name: { en: Greeting, zh-CN: 问候 }
version: "1.0.0"
hostApi: "^0.1.0"
runtime: { kind: python, version: ">=3.10.0 <4.0.0", source: system }
actions:
  greet:
    name: { en: Greet, zh-CN: 打招呼 }
    entry: greet.py
    params:
      name:
        required: true
        schema: { type: string, minLength: 1 }
        ui:
          label: { en: Name, zh-CN: 姓名 }
          placeholder: { en: Enter a name, zh-CN: 请输入姓名 }
~~~

Save its entry point as `greet.py` next to the manifest:

~~~python
def main(ctx):
    name = ctx.params["name"]
    message = {"en": "Hello", "zh-CN": "你好"}.get(ctx.locale, "Hello")
    ctx.json({"message": f"{message}, {name}!"})
~~~

Zip the two files with `manifest.yaml` at the archive root. Import the ZIP, install the Python environment, choose **Greet**, enter a name and run. The result pane will show a message in the application's display language. For working packages with multiple actions, see the [Python](../examples/python-example/), [Node.js](../examples/node-example/), [Bash](../examples/bash-example/) and [PowerShell](../examples/pws-example/) examples.

<a id="manifest"></a>

## 3. Manifest and environment

| Top-level key | Required | Value and purpose |
| --- | --- | --- |
| `manifestVersion` | Yes | Integer `1`, the package format version. |
| `id` | Yes | Stable identifier for the tool, its settings and its persistent data. ToolDeck reserves `.imports` for temporary import files. |
| `name` | Yes | Display text or a locale map; a map with no matching translation falls back to the ID. |
| `version` | Yes | Tool release as a SemVer string, e.g. `"1.2.0"`. |
| `description` | No | Summary shown under the tool name; accepts translated text. |
| `icon` | No | Relative image path inside the package; otherwise the UI uses the tool initial. |
| `hostApi` | Yes | SemVer range that includes the current execution protocol version, `0.1.0`. |
| `platforms` | No | Nonempty list of OS/architecture objects. See below. |
| `runtime` | Yes | One object with `kind`, `version` (range) and `source`. |
| `dependencies` | No | Package manager and dependency files for the chosen runtime. |
| `settings` | No | Field map for persistent, tool-wide settings. |
| `actions` | Yes | Nonempty map of action IDs to declarations. |
| `docs` | No | List of bundled Markdown documents; each has `id`, `title`, `path` and optional `locale`. |

### Identity, versions and package paths

Keep the same `id` across releases and increase the SemVer `version` for each upgrade. Use a lowercase reverse-domain ID such as `org.example.greeting`. Action, field and document keys start with an ASCII letter and can contain letters, digits and underscores. Each action has its own `name` and unique `entry` file. Entries can import shared code. Package paths are relative to the root and use `/`; absolute paths and parent traversal are rejected.

Each action declares a package-relative `entry`. Give it a display `name`, an optional `description`, a `params` field map and, if needed, `execution: {timeoutSeconds: 60}`. The entry must exist and resolve to a different file for every action. Document titles are strings; localize a title by declaring it in the corresponding document entry.

### Action declaration inventory

| Field | Required | Meaning |
| --- | --- | --- |
| `name` | Yes | Action display name; supports locale maps. |
| `entry` | Yes | Bundled entry file; each action uses a distinct file and may import shared code. |
| `description` | No | Action description; supports locale maps. |
| `params` | No | This action’s input field map; see form declarations. |
| `onParamsChange`, `onOpen`, `onClose`, `onReset` | No | Each field is a nonempty array of [hooks for this action](#hooks). |
| `execution.timeoutSeconds` | No | Time limit in seconds; zero or omitted means no tool-defined limit. |

### Runtime and installation details

| Manifest field | What to declare |
| --- | --- |
| `manifestVersion`, `hostApi` | Use manifest version 1. Set the compatible execution protocol range separately from the tool version. |
| `platforms` | Omit for all platforms, or list entries such as `{os: linux, arch: [amd64, arm64]}`. Systems are `windows`, `macos` and `linux`. Omitting `arch` allows all architectures for that system. |
| `runtime` | Choose one of `python`, `nodejs`, `bash`, `powershell`. Declare a SemVer range and `source: system`. PowerShell uses `pwsh`. |
| `dependencies` | For Python use `{manager: pip, file: requirements.txt}`. uv creates a private `.venv` even when this section is omitted. For Node.js use `{manager: npm, file: package.json}` and optionally `lockfile: package-lock.json`. Put declared files at the package root. |

ToolDeck rejects incoming packages whose `hostApi` range excludes the current Host API version. An already imported tool with an incompatible range stays visible in the library. Its details show the required range and current version. ToolDeck blocks actions, hooks and dependency installation for that tool. Other tools load independently.

<a id="host-api-versioning"></a>

### Host API version ranges

ToolDeck versions the desktop app, the Host API, the manifest format (`manifestVersion`) and each tool (`version`) independently. The current Host API is `0.1.0`. Declare `hostApi: "^0.1.0"` in your tool’s `manifest.yaml`. Scripts can read the running protocol version from `ctx.apiVersion`.

During `0.y.z` development, ToolDeck uses the minor version `y` as the compatibility boundary. Use `^` with the earliest Host API version your tool needs. Test that minimum and the current version. For example, `^0.1.0` accepts `0.1.0` and `0.1.99` and excludes `0.2.0`.

In [npm range syntax](https://github.com/npm/node-semver#ranges), `^` followed by a full version keeps all components through the first nonzero component fixed. A literal `x` is a wildcard. The table covers versions without prerelease suffixes.

| `hostApi` range | Equivalent bounds | Meaning |
| --- | --- | --- |
| `^0.1.0` or `0.1.x` | `>=0.1.0 <0.2.0` | Accepts all `0.1` releases. |
| `^0.1.2` | `>=0.1.2 <0.2.0` | Requires at least `0.1.2` within the `0.1` series. |
| `^0.0.3` | `>=0.0.3 <0.0.4` | Accepts only `0.0.3`. |
| `0.x.x` | `>=0.0.0 <1.0.0` | Accepts every minor version under major version `0`. |

<a id="forms"></a>

## 4. Form declarations

Put reusable configuration in top-level `settings` and per-run inputs in an action's `params`. Both are maps from field key to declaration. Each field needs a `schema`. Set `required: true` to require its presence. A top-level `schema.default` fills a missing value; `ui.placeholder` only supplies a hint. Use `secret: true` to mask a setting in the UI; saved tool settings are stored in `.tooldeck/settings.json`.

Supported schema types are string, number, integer, boolean, array, object and null. Constraints include `enum`, `const`, numeric bounds, string length and pattern, array item type, item counts and uniqueness, and object properties, required keys and boolean `additionalProperties`. The host validates supplied values before running the script.

### Field declaration reference

| Key | Meaning |
| --- | --- |
| `schema` | Required JSON Schema for the submitted value. Use `type`, `default`, `const` or `enum`; string constraints include `minLength`, `maxLength`, `pattern`; numeric bounds are `minimum`, `maximum`. |
| `schema.items`, `minItems`, `maxItems`, `uniqueItems` | Define array elements, cardinality and uniqueness. For objects use `properties`, a `required` array of property names, and `additionalProperties`. |
| `required` | Field-level boolean, default false. Tests presence; pair it with `minLength: 1` or `minItems: 1` when an empty value is unacceptable. Explicit null is validated against the schema. |
| `secret` | Boolean, default false. Enables masking and a visibility toggle for a password input. |
| `ui` | Controls presentation: `component`, `label`, `description` (below the control), `placeholder`, plus picker-specific `mode`, `multiple`, `filters`, or select-specific `options` and `multiple`. |
| `path` | `kind: file` or `directory` plus optional `mustExist` (default false). Existing targets must match the declared kind. Each path in an array is checked. |
| `availableWhen` | Action parameters only. Reads values from the same action, including defaults for missing keys. |

### Choosing a UI component

| Component | Schema and behavior |
| --- | --- |
| `text` | Single-line string, e.g. a title or language code. Use a placeholder for an example and `schema.default` for a prefilled value. |
| `textarea` | Multiline string; preserves entered text and line breaks. Useful for prompts or notes. |
| `number` | Numeric input. Use `type: integer` for whole numbers or `number` for decimals. Clearing it removes the supplied value. |
| `checkbox` | Boolean toggle. Set `default: false` if the script needs an explicit false when untouched. |
| `select` | Shows choices in `schema.enum` order. The placeholder appears only when nothing is selected. Use `ui.options` to label each value once. The script receives the original JSON type. Clearing an optional select with no default omits the field. |
| `select` with `multiple: true` | Use `type: array` and declare choices in `schema.items.enum`. Set labels with `ui.options`. The script receives typed values in selection order. Required fields and fields with nonempty defaults keep at least one selection. Other fields can be cleared to `[]`. |
| `tags` | For a string array, use `items: {type: string}`. Enter a JSON array such as `["draft", "review"]` in the multiline editor. |
| `file` | Single path string, typed or chosen. `mode: open` picks an input; `save` opens a save dialog. In save mode, a filename without an extension gets the first configured filter extension. |
| `file` with `multiple: true` | Open mode only. Picking again appends new paths, removes duplicates and preserves selection order. Each list entry can be removed individually. |
| `directory` | Single directory path. Browse to an existing directory or type an absolute destination. Allow a future directory with `mustExist: false` and create it in the script. |
| `password` | Use a string schema **and** `secret: true` to mask the input. The script receives its string value. |
| JSON editor | With no explicit component, arrays and objects use a multiline editor that parses JSON. Malformed JSON is reported in the form. |

When `component` is omitted, an enum takes precedence, followed by checkbox for booleans, number for numbers/integers, JSON for arrays/objects, and text otherwise.

### File selection and conditional fields

Under `ui`, set a label, description and placeholder as needed. Available components are `text`, `textarea`, `number`, `checkbox`, `select`, `tags`, `file`, `directory` and `password`. These examples can go directly under an action’s `params`.

~~~yaml
sources:
  required: true
  schema: { type: array, items: { type: string }, minItems: 1, uniqueItems: true }
  ui:
    component: file
    mode: open
    multiple: true
    filters: [{ name: Audio, extensions: [mp3, wav] }]
  path: { kind: file, mustExist: true }
mode:
  schema: { type: string, enum: [copy, encode], default: copy }
  ui:
    component: select
    options:
      - { value: encode, label: { en: Re-encode, zh-CN: 重新编码 } }
formats:
  schema:
    type: array
    items: { type: string, enum: [srt, ass, pgs] }
    uniqueItems: true
    default: []
  ui:
    component: select
    multiple: true
    options:
      - { value: srt, label: SRT }
      - { value: ass, label: ASS }
      - { value: pgs, label: PGS }
quality:
  required: true
  availableWhen: { op: eq, key: mode, value: encode }
  schema: { type: integer, minimum: 0, maximum: 51 }
keepPosition:
  availableWhen:
    op: or
    cond:
      - { op: empty, key: formats }
      - { op: includes, key: formats, value: ass }
  schema: { type: boolean, default: true }
  ui: { component: checkbox, label: { en: Keep position, zh-CN: 保留字幕位置 } }
~~~

- File and directory pickers return absolute paths. The default `ui.mode` is `open`, which accepts drag and drop. Use `mode: save` for a file or directory the tool writes to, including an existing directory that also supplies input. Users select these destinations with the browse button. Selecting multiple files requires a file picker in open mode and an array of strings. Filter extensions omit the leading dot. The `path.kind` and `path.mustExist` rules validate the selected paths without changing the picker mode. The script decides whether to create or overwrite outputs.
- A select submits the original enum value. Option labels affect display only. An action parameter's `availableWhen` reads other parameters from the same action. Hidden parameters are optional; supplied values still undergo validation and can reach the script.

### Conditional visibility with `availableWhen`

In the example above, the script treats no selection as all formats. The form shows `keepPosition` when the selection is empty or includes `ass`, in any order.

Field comparisons read the parameter named by `key`. A missing parameter uses its schema default if defined. An explicit `null` or `[]` takes precedence over the default.

| Operator | Match | Example |
|---|---|---|
| `eq`, `ne` | Equal or unequal to the entire value. Array order matters. | `{op: ne, key: mode, value: copy}` |
| `not` | Negates the result of one condition. | `{op: not, cond: {op: empty, key: formats}}` |
| `gt`, `gte`, `lt`, `lte` | Numeric comparison. Both operands must be numbers. | `{op: gte, key: quality, value: 20}` |
| `null`, `notNull` | Missing or null, or the inverse. Quote `'null'` in YAML. | `{op: 'null', key: sources}` |
| `empty`, `notEmpty` | Missing, null, `""` or `[]`, or the inverse. Whitespace, `0` and `false` count as values. | `{op: notEmpty, key: sources}` |
| `in`, `notIn` | The whole field value matches one of the entries in the supplied array, or the inverse. | `{op: in, key: mode, value: [copy, encode]}` |
| `includes`, `notIncludes` | The field array contains the specified item, or the inverse. | `{op: includes, key: formats, value: ass}` |
| `includesAny` | The field array contains at least one item from the supplied array. | `{op: includesAny, key: formats, value: [srt, ass]}` |
| `includesAll` | The field array contains every item from the supplied array, in any order. Extra items are allowed. | `{op: includesAll, key: formats, value: [srt, ass]}` |

Membership uses the same JSON equality as `eq`. For instance, `1` and `"1"` are distinct. `in`, `notIn`, `includesAny` and `includesAll` require an array in `value`. The three positive `includes` operators return false for a missing field or a non-array. For an array field and `value: []`, `includesAny` is false and `includesAll` is true.

`and` and `or` take an array of conditions in `cond`. The `not` operator takes a single condition object in `cond`. These operators can nest. The following condition reverses the example above and shows a field only when at least one format is selected and ASS is absent.

~~~yaml
availableWhen:
  op: not
  cond:
    op: or
    cond:
      - { op: empty, key: formats }
      - { op: includes, key: formats, value: ass }
~~~

<a id="execution"></a>

## 5. Execution and entry points

Each action starts a separate process in the tool directory. Use `execution.timeoutSeconds` on the action for a time limit (zero or omitted means no tool-defined limit). Scripts should take inputs from the host and finish after completing the action. An uncaught exception or nonzero exit fails a run.

**Python and Node.js.** Define `main(ctx)` in Python or export `main(ctx)` in Node.js. Both can be asynchronous. Read `ctx.params`, `ctx.settings` and `ctx.locale`. Metadata includes `apiVersion`, `runId`, `actionId`, `toolId` and `toolVersion`. Use `ctx.paths.tool` for package files, `ctx.paths.data` for persistent state and `ctx.paths.temp` for scratch files. Take the destination for user outputs from an action parameter.

<a id="shell"></a>

### Shell entries and environment variables

**Bash and PowerShell.** Read `TOOLDECK_LOCALE`, `TOOLDECK_PARAM_<KEY>` and `TOOLDECK_SETTING_<KEY>` from the environment. Keys are uppercased without inserting separators. Choose keys that remain unique after uppercasing. Strings pass through as text, booleans as `true`/`false`, numbers as JSON numbers and arrays, objects or null as compact JSON. Missing fields have no variable. Use quoted shell expansions or PowerShell's `$env:NAME`; compare booleans explicitly. Write normal output to stdout and diagnostics to stderr. The host also supplies `TOOLDECK_TOOL_DIR`, `TOOLDECK_DATA_DIR`, `TOOLDECK_TEMP_DIR`, `TOOLDECK_RUN_ID`, `TOOLDECK_ACTION_ID`, `TOOLDECK_TOOL_ID`, `TOOLDECK_TOOL_VERSION` and `TOOLDECK_API_VERSION`.

<a id="ctx-reference"></a>

## 6. ctx inventory by category

Python and Node.js actions and hooks receive the following context. Python uses dictionaries for `params` and `settings` (for example, `ctx.params["name"]`); Node.js uses objects (`ctx.params.name`). Both use attribute access for paths, such as `ctx.paths.data`. Hook event information is the separate second argument `event`, not a `ctx` property. Shell entries use environment variables instead; see [Shell scripts](#shell).

| Category | Property | Type | Meaning |
| --- | --- | --- | --- |
| Invocation identity | [`ctx.apiVersion`](#ctx-property-apiVersion) | string | Host API version, currently `0.1.0`. |
| Invocation identity | [`ctx.runId`](#ctx-property-runId) | string | ID of this invocation; hooks have their own run IDs. |
| Invocation identity | [`ctx.toolId`](#ctx-property-toolId) | string | Tool ID from the manifest. |
| Invocation identity | [`ctx.toolVersion`](#ctx-property-toolVersion) | string | Tool version from the manifest. |
| Invocation identity | [`ctx.actionId`](#ctx-property-actionId) | string | Action associated with this invocation. |
| Input and locale | [`ctx.locale`](#ctx-property-locale) | string | Application display language: `en` or `zh-CN`. |
| Input and locale | [`ctx.params`](#ctx-property-params) | object / dict | Input snapshot with resolved defaults. Unrelated required inputs may be absent in hooks. Form updates do not mutate this snapshot. |
| Input and locale | [`ctx.settings`](#ctx-property-settings) | object / dict | Resolved tool settings, including configured secrets. Do not log secrets. |
| Paths | [`ctx.paths.tool`](#ctx-property-paths-tool) | string | Tool package directory. |
| Paths | [`ctx.paths.data`](#ctx-property-paths-data) | string | Tool's persistent data directory. |
| Paths | [`ctx.paths.temp`](#ctx-property-paths-temp) | string | Temporary directory for this invocation. |

| Category | Function | Arguments and behavior |
| --- | --- | --- |
| Results and presentation | [`ctx.log(message, level)`](#ctx-log) | Log a string. Optional level defaults to `info`; also accepts `debug`, `warning`, `error`. |
| Results and presentation | [`ctx.json(value)`](#ctx-json) | Emit a JSON-compatible result. |
| Results and presentation | [`ctx.progress(update)`](#ctx-progress) | Update the progress control with `{message}` or `{value, total, message?}`. Numbers must be finite, `total > 0`, and `0 <= value <= total`. |
| Results and presentation | [`ctx.link(link)`](#ctx-link) | Add a link: `{kind, target, label?}`. Kind is `file`, `directory`, or `url`; filesystem targets must be absolute and URLs must use HTTP(S). |
| Results and presentation | [`ctx.table(table)`](#ctx-table) | Emit `{columns, rows}`. Columns contain unique `key` strings and optional `label` strings; rows are objects. See [table details](#ctx-table). |
| Results and presentation | [`ctx.details(section)`](#ctx-details) | Append text to a collapsible section: `{id, title, text}`. Repeated IDs within one invocation append to the same section. |
| Form and output control | [`ctx.updateParams(patch)`](#ctx-updateparams) | Update the owning action's form values or presentation. Available in actions and hooks; stale hook updates and `close` form updates are ignored. See [form updates](#ctx-updateparams). |
| Form and output control | [`ctx.clearOutput()`](#ctx-clearoutput) | Clear the owning action’s entire output area without resetting its form or stopping tasks. |

The object notation above describes payload fields, not Python call syntax. In Python pass dictionaries, for example `ctx.progress({"value": 1, "total": 2})`. These output functions report events; they do not return service results or updated form values.

<a id="ctx-properties"></a>

## 7. ctx properties

<a id="ctx-property-params"></a>

### `ctx.params`

Input snapshot with defaults. Use `ctx.params.name` in Node.js or `ctx.params["name"]` in Python. Hooks may run before required fields are filled; check optional keys before reading. `updateParams` does not mutate this snapshot.

<a id="ctx-property-settings"></a>

### `ctx.settings`

Tool-wide settings shared by its actions, accessed as an object in Node.js and a dictionary in Python. Secret settings are included: UI masking does not hide them from the script. Keep them out of output.

<a id="ctx-property-locale"></a>

### `ctx.locale`

Current application language, `en` or `zh-CN`. Use it to choose script output, column headings and link labels. The host resolves locale maps in the manifest.

<a id="ctx-property-apiVersion"></a>

### `ctx.apiVersion`

Execution protocol version, currently `0.1.0`, distinct from the package version. The manifest’s `hostApi` declares its compatible protocol range.

<a id="ctx-property-runId"></a>

### `ctx.runId`

Identifier for this invocation. Actions and each hook invocation have separate IDs. Use it to correlate diagnostics, not as a persistent tool identity.

<a id="ctx-property-actionId"></a>

### `ctx.actionId`

The ID of the action that owns this invocation. When multiple actions reference the same hook script, the script can use `ctx.actionId` to identify the caller.

<a id="ctx-property-toolId"></a>

### `ctx.toolId`

Stable tool ID from the manifest. Keep it unchanged across upgrades; it is distinct from the display name.

<a id="ctx-property-toolVersion"></a>

### `ctx.toolVersion`

Installed package’s SemVer `version` from the manifest. Use it to identify the script version in diagnostics.

<a id="ctx-property-paths-tool"></a>

### `ctx.paths.tool`

The package root is the action process’s working directory. Users can choose its parent directory in **App settings**. Use `ctx.paths.tool` to locate bundled resources.

<a id="ctx-property-paths-data"></a>

### `ctx.paths.data`

ToolDeck creates `.tooldeck/data/` inside the package root before running an action or hook. Access this persistent directory through `ctx.paths.data` in Python and Node.js or `TOOLDECK_DATA_DIR` in Bash and PowerShell. Use the supplied path for sessions, caches and state across invocations. Read user-selected final output destinations from action parameters.

Upgrades, reinstalls, downgrades and environment removal preserve run data. When deleting a tool, users can choose to delete its run data separately. Reimporting the same tool ID automatically makes retained data available, regardless of the settings restoration choice.

When the tool is idle, users can also choose **Clear run data** from its upper-right menu. After confirmation, ToolDeck empties this tool’s `.tooldeck/data/` directory and leaves it in place, with settings and dependencies unchanged. Actions and hooks should initialize any files and subdirectories they need when the directory is empty.

<a id="ctx-property-paths-temp"></a>

### `ctx.paths.temp`

Scratch directory for this invocation. Store data needed by later calls in `ctx.paths.data`; do not rely on scratch files remaining available.

<a id="ctx-output-functions"></a>

## 8. ctx output functions

<a id="ctx-log"></a>

### `ctx.log(message, level = "info")`

Append a text log. `message` must be a string; `level` accepts `debug`, `info`, `warning` or `error`. Ordinary stdout/stderr also becomes text logs. Output is recorded, so keep secrets out.

~~~js
ctx.log("Processing");
ctx.log("No matching files", "warning");
~~~

<a id="ctx-json"></a>

### `ctx.json(value)`

Displays JSON data while preserving its structure and types; `ctx.log` reports text with a log level. This is not an action return value or a downstream data-transfer mechanism.

Append a JSON result such as a string, list or structured object. Pass JSON-compatible values, not circular references, functions or non-finite numbers. Each call appends rather than replacing earlier results.

~~~js
ctx.json({count: 2, files: ["a.txt", "b.txt"]});
~~~

<a id="ctx-progress"></a>

### `ctx.progress(update)`

Update the separate progress control. Supply `{message}` alone, or both finite `value` and `total` with `total > 0` and `0 <= value <= total`. A message can accompany the numeric values.

~~~js
ctx.progress({message: "Preparing"});
ctx.progress({value: 1, total: 2, message: "Processing files"});
~~~

<a id="ctx-link"></a>

### `ctx.link(link)`

Add an entry to the separate links area. Set `kind` to `file`, `directory` or `url`, and `target` to an absolute filesystem path or HTTP(S) URL. `label` is optional. File links reveal files in their directory; directory links open directories.

~~~js
ctx.link({kind: "directory", target: ctx.paths.data, label: "Data folder"});
ctx.link({kind: "url", target: "https://example.org", label: "Website"});
~~~

<a id="ctx-details"></a>

### `ctx.details(section)`

Use `ctx.details({id, title, text})` in Python or Node.js to append plain text to an initially collapsed section. Within one invocation, repeated calls with the same ID append fragments verbatim, without timestamps or separators. Include line breaks in `text` when needed. Use a different ID for another section.

~~~python
ctx.details({"id": "diagnostics", "title": "Diagnostics", "text": "Checking "})
ctx.details({"id": "diagnostics", "title": "Diagnostics", "text": "files…\n"})
~~~

<a id="ctx-table"></a>

### `ctx.table(table)`

Use a table when one action produces a list, such as generated files and their sizes. Each call appends a separate table to the run output. Python and Node.js use the same JSON shape.

| Member | Contract |
| --- | --- |
| `columns` | Nonempty array in display order. Each column requires a unique, nonempty string `key` and can have a string `label`. Omitting the label displays the key. |
| `rows` | Array of objects in display order. An empty array displays the header. The renderer looks up each cell by column key and skips extra properties. |
| Cell | Missing or null is blank. Strings, finite numbers and booleans display as text. Arrays and ordinary objects display as JSON. All data must be JSON-serializable. |
| Clickable cell | Supply `{kind: "file" or "directory", target: absolutePath, label: optionalText}`. Clicking reveals a file or opens a directory. The path is displayed when no label is supplied. Use a standalone `ctx.link` for a website URL. |

~~~python
from pathlib import Path

def main(ctx):
    folder = Path(ctx.paths.data)
    report = folder / "report.txt"
    report.write_text("Done\n", encoding="utf-8")
    ctx.table({
        "columns": [
            {"key": "artifact", "label": "Artifact"},
            {"key": "bytes", "label": "Bytes"},
        ],
        "rows": [
            {"artifact": {"kind": "file", "target": str(report), "label": report.name},
             "bytes": report.stat().st_size},
            {"artifact": {"kind": "directory", "target": str(folder), "label": "Folder"}},
        ],
    })
~~~

This creates two clickable rows. The folder's size is blank because its row omits `bytes`. For the equivalent JavaScript entry, see the [Node.js table example](../examples/node-example/table.mjs). To translate column headings and link labels, choose their strings using `ctx.locale` before calling `ctx.table`.

<a id="ctx-controls"></a>

## 9. ctx form and output controls

<a id="ctx-updateparams"></a>

### `ctx.updateParams(patch)`

An action can also call `ctx.updateParams(patch)` to reset a one-shot input after the requested operation succeeds.

Python and Node.js hooks can call `ctx.updateParams(patch)`. Each key names an existing parameter of the current action. One call applies all its changes together; an invalid field or value rejects the whole patch. `ctx.params` remains the snapshot the hook received. Updates refresh the form and its conditions without triggering another `paramsChange`. A superseded hook cannot write back. Switching actions or tools preserves each action’s values and dynamic changes for the current app session. Action updates are routed to that action’s saved form even while another tool is visible. Package replacement or deletion clears the saved forms.

| Property | Effect |
| --- | --- |
| `value` | Sets a JSON value that satisfies the field schema. An explicit `null` is valid only if the schema allows it. |
| `unset: true` | Removes the value, including a prefilled default. Use instead of `value` to clear a selection. |
| `options` | Replaces a select's choices with an array of `{value, label?}` objects. Use unique schema-valid values and optional nonempty string labels. An empty array provides no choices. |
| `visible` | Boolean. A field is shown only when both this flag and any `availableWhen` condition permit it. Hiding waives presence; a supplied value is still validated. |

For a list discovered at runtime, declare `ui.component: select` and a base schema such as `{type: string}`. If you also declare `schema.enum`, the runtime options must be a subset. When the current selection is outside the replacement list, supply a new value or `unset: true` in the same patch. The host checks the selected value against the active choices again before running. For visibility driven entirely by other parameter values, prefer declarative `availableWhen`.

For a multi-select, dynamic choices must match `schema.items`, as in `{type: array, items: {type: string}, default: []}`. If `schema.items.enum` is present, runtime options must be a subset. Every selected item must remain available after a change. Otherwise send a replacement `value` array or `unset: true` in the same patch.

~~~js
ctx.updateParams({
  sourceFile: {
    options: names.map(value => ({value, label: value})),
    visible: names.length > 0,
    ...(names.length ? {value: names[0]} : {unset: true}),
  },
});
~~~

Try **Inspect a folder** in the [Node.js manifest](../examples/node-example/manifest.yaml). Its [directory hook](../examples/node-example/list-files.mjs) keeps a matching filename when switching directories, selects the first file otherwise, and hides the dropdown for an empty directory.

<a id="ctx-clearoutput"></a>

### `ctx.clearOutput()`

`ctx.clearOutput()` clears all existing content in the owning action’s output area: all hook output, run logs, JSON, tables, collapsible sections, progress, links and system completion messages. It does not reset the form, stop tasks or delete on-disk files or logs; subsequent output is displayed normally. After navigation, clearing still targets the originating action, never another tool or action. Clear requests from superseded hooks are ignored.

~~~js
ctx.clearOutput();
ctx.log("Output cleared");
~~~

<a id="hooks"></a>

## 10. Action hooks and events

Declare hooks on the action that owns them. ToolDeck lists the automatic entries by action when you review an import.

| Field under `actions.<id>` | Script’s `event.type` | Trigger |
| --- | --- | --- |
| `onParamsChange` | `paramsChange` | The user commits a change to a matching parameter. |
| `onOpen` | `open` | The action becomes visible or its environment becomes ready while visible. |
| `onClose` | `close` | The user leaves the action page. |
| `onReset` | `reset` | The user clicks **Reset** and the host finishes resetting the form and output. |

Each field is optional. When present, it must be a nonempty array. Every item requires an `entry` path relative to the package root. Only `onParamsChange` items accept the optional `paramKeys` field. ToolDeck determines the event from the field name and identifies each handler by its action, event and position in the array.

You can register multiple handlers for an event and reuse a script across actions or events. Each registration runs independently. In this excerpt from the [Node.js example](../examples/node-example/manifest.yaml), both actions use [preview-name.mjs](../examples/node-example/preview-name.mjs) for their own `name` field. Only `write` runs [lifecycle.mjs](../examples/node-example/lifecycle.mjs) when opened, closed or reset.

~~~yaml
hostApi: "^0.1.0"
actions:
  preview:
    name: Preview greeting
    entry: preview.mjs
    params:
      name:
        schema: { type: string }
    onParamsChange:
      - entry: preview-name.mjs
        paramKeys: [name]
  write:
    name: Save greeting
    entry: write.mjs
    params:
      name:
        schema: { type: string }
      destination:
        schema: { type: string }
    onParamsChange:
      - entry: preview-name.mjs
        paramKeys: [name]
    onOpen:
      - entry: lifecycle.mjs
    onClose:
      - entry: lifecycle.mjs
    onReset:
      - entry: lifecycle.mjs
~~~

### Handler arguments

In Node.js, export `main(ctx, event)`. In Python, define `main(ctx, event)`. The event object contains `type` and, for `paramsChange`, a `changedKeys` array. Bash and PowerShell receive the same event as JSON in `TOOLDECK_EVENT`. Use `ctx.actionId` or `TOOLDECK_ACTION_ID` to identify the action in a shared script.

A hook receives the action’s form values with defaults applied. Required inputs can still be missing. Each handler needs a compatible, ready environment and has a 30-second timeout. Clicking **Run** starts the action separately.

### `onParamsChange`

Omit `paramKeys` to watch every parameter of this action. If supplied, it must be a nonempty array of distinct keys declared in this action’s `params`. ToolDeck checks the changed keys before starting the script. A matching name in another action cannot trigger this handler. Editing tool settings cannot trigger it either.

- Text, password, numeric, multiline, JSON and tags inputs commit on blur. Typed file and directory paths follow the same rule. Leaving the field with its original value does not trigger a hook.
- Selects, checkboxes, confirmed picker selections and file removals commit immediately. Cancelling a picker, loading defaults, switching actions and calling `ctx.updateParams()` do not trigger `paramsChange`.

The example below clears the owning action’s output before displaying the new name. Changing `destination` leaves the name preview untouched.

~~~js
export function main(ctx) {
  ctx.clearOutput();
  if (ctx.params.name) ctx.log(`Name for this greeting: ${ctx.params.name}`);
}
~~~

Returning without output preserves previous output. Output calls append. Python and Node.js hooks can clear the action’s entire output area with `ctx.clearOutput()`. A new invocation of the same handler supersedes the previous one. ToolDeck ignores late messages and clear requests from the superseded invocation.

### `onOpen` and `onClose`

Switching actions, selecting another tool, or leaving and returning to the Actions tab triggers the corresponding handlers. Editing parameters or reselecting the visible action does not. The [Greeting on open](../examples/node-example/greet-on-open.mjs) example uses the same entry for `onOpen` and **Run**.

The close handler receives the outgoing action’s last form snapshot. Its output belongs to that action, and ToolDeck ignores its form updates. The open handler receives the incoming action’s form snapshot. ToolDeck schedules close before open, without waiting for the close script to finish. Leaving the page cancels pending parameter-change hooks and discards their late updates.

Switching tools during a run still triggers page events and allows the task to continue. A close handler must leave resources needed by the running task intact. Application shutdown does not guarantee a close event.

### `onReset`

After a manual reset, `ctx.params` contains the restored defaults. ToolDeck has removed dynamic options and visibility overrides and cleared prior output. A handler can report completion or initialize fields using `ctx.updateParams()`. Navigation, importing a tool, `ctx.clearOutput()` and `ctx.updateParams()` do not trigger this event. **Reset** is disabled while the tool is running.

<a id="session-state"></a>

## 11. Navigation, reset and output order

Each action retains its form and latest run output when switching actions or tools during the current app session. **Reset** restores the current action's manifest defaults, removes dynamic form overrides, and clears its run and hook output without affecting other actions. ToolDeck cancels pending hooks for that action and ignores their late replies. It then sends `reset` with the restored form to the action’s `onReset` handlers. Resetting does not trigger `paramsChange`, `open` or `close`. **Reset** is disabled while the tool has a running task. Saved tool files and on-disk logs remain in place.

The frontend displays logs, ordinary results, tables and completion messages from hooks and actions together in the order it receives them. Each message shows its receipt time. Messages received in the same millisecond retain their order. Progress and links use separate controls. A collapsible section stays in its original position as new fragments are appended.

<a id="localization"></a>

## 12. Localization and release checks

The [Python example](../examples/python-example/manifest.yaml) and [Bash example](../examples/bash-example/manifest.yaml) use locale maps for labels and provide English and Simplified Chinese guides. Their scripts select output text using the application locale. The [Node.js example](../examples/node-example/manifest.yaml) and [PowerShell example](../examples/pws-example/manifest.yaml) use plain English strings that display in either locale.

Tool and action names and descriptions, field labels, descriptions, placeholders and option labels accept either plain text or a locale map. A map resolves the current locale first, then English. If both are missing, names fall back to IDs, field labels to keys and option labels to values. Descriptions and placeholders are left blank.

For each translated Markdown document, reuse its ID and declare a separate locale and file. The reader chooses the current locale, then English, then a document with no locale. Use explicit Markdown links for clickable references.

~~~yaml
docs:
  - { id: guide, locale: en, title: User guide, path: README.md }
  - { id: guide, locale: zh-CN, title: 使用说明, path: README.zh.md }
~~~

### ZIP import filters

ToolDeck skips the following entries before reading the manifest on every import, reimport, upgrade, reinstall and downgrade. Names are matched case-insensitively at every depth. Ignoring a directory skips its entire contents.

| Entry type | Ignored names |
| --- | --- |
| Files and directories | All names starting with a dot, including `.tooldeck/`, `.git/`, `.venv/`, `.env` and `.npmrc` |
| Directories | `node_modules/`, `test/`, `tests/`, `__pycache__/`, `__MACOSX/` |
| Files | `Thumbs.db`, `desktop.ini` |

Keep test scripts, fixtures and test-only helpers in the package root's `tests/` directory, for example `tests/test_extract.py` or `tests/convert.test.mjs`. Run `python -m unittest discover -s tests` or `node --test tests/*.test.mjs` from the tool root. Keep entry scripts, icons, documentation and runtime assets outside ignored paths. Declare dependencies in the manifest.

### Custom import rules

To exclude more files, place a UTF-8 `.tooldeckignore` next to `manifest.yaml` and include it in the ZIP. ToolDeck reads only this root rules file. Paths are relative to the directory containing `manifest.yaml`, even inside a top-level ZIP folder. The rules file itself is excluded from installation and the file list.

Use `.gitignore` syntax with one pattern per line and `/` as the path separator. Custom patterns are case-sensitive. The last matching rule wins. A leading `/` anchors a path to the tool root. A trailing `/` matches directories only. Use `*` within one path segment and `**` across directories. A leading `!` can re-include an entry if its parent directories are included. Built-in exclusions always take precedence, even with `!test/`, `!tests/` or `!.tooldeck/`.

~~~gitignore
# Skip the root build directory and temporary files at any depth
/build/
*.tmp
assets/**/draft-*.png

# Keep the sample configuration
config/*.json
!config/example.json
~~~

### Import precedence

1. **Built-in exclusions** take priority. If a referenced file is excluded by a system rule or missing from the ZIP, ToolDeck rejects the import and reports the path and reason. Use file paths relative to the tool root.
2. **The root `manifest.yaml` and its direct references** are protected from custom exclusions, including rules that match a parent directory. This covers `icon`, `dependencies.file`, `dependencies.lockfile`, `actions.*.entry`, all hook entries under each action (`onOpen`, `onClose`, `onReset` and `onParamsChange`) and every language variant of `docs[].path`.
3. **`.tooldeckignore`** controls all other files. ToolDeck includes files by default.

For example, `*.txt` keeps a declared `requirements.txt`. A `docs/` rule keeps each declared guide while excluding other files in that directory. Check that your patterns allow indirectly referenced resources such as modules loaded by scripts and images linked from Markdown.

Import filtering leaves the original ZIP intact. Remove local settings, run data, logs and credentials before distributing the archive.

### Imported files and integrity

On each successful import ToolDeck writes `.tooldeck/package.json` in the tool directory. It records the tool version (`version`), UTC import time (`importedAt`) and a `files` map. Each key is a relative path with `/` separators. Each value is `sha256:` followed by 64 hexadecimal digits. Only imported files are listed. Upgrades, reinstalls and downgrades replace the list on success. Uninstalling dependencies keeps it. Deleting the tool removes it.

Users can choose **Check integrity** from the tool's **…** menu. The check is manual and read-only. Store runtime state under `ctx.paths.data` to avoid modifying package files.

Before distributing a ZIP, import it into ToolDeck, install the environment and run each action. Check a missing required input, both display languages and the saved output location. For updates, verify the upgrade flow and confirm that local data is preserved. The [application guide](user-guide.md) describes the import and upgrade flow.
