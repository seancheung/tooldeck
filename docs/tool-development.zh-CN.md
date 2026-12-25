# ToolDeck 工具包开发指南

[English](tool-development.md) | 简体中文 · [项目介绍](../README.zh-CN.md)

<a id="overview"></a>

## 1. 分类清单与阅读顺序

先通过分类清单定位需要的能力，再阅读对应章节的字段说明、调用规则和示例。`ctx` 的清单、属性和函数集中在第 6–9 节；hook 的触发时机单独在第 10 节说明。

| 章节 | 内容 |
| --- | --- |
| [2. 最小工具包](#quick-start) | 可导入的 manifest 与入口示例 |
| [3. 清单与运行环境](#manifest) | 工具身份、兼容性、运行时、依赖、操作与文档 |
| [4. 表单声明](#forms) | 字段清单、控件清单、路径与条件 |
| [5. 操作执行与入口](#execution) | 进程、超时、Python/Node.js 入口及 Shell 环境变量 |
| [6. ctx 分类清单](#ctx-reference) | 按输入、身份、路径、输出、控制分类的完整清单 |
| [7. ctx 属性逐项说明](#ctx-properties) | 逐个解释输入、元数据和路径 |
| [8. ctx 输出函数逐项说明](#ctx-output-functions) | log、json、progress、link、details、table |
| [9. ctx 表单与输出控制](#ctx-controls) | updateParams 与 clearOutput |
| [10. 操作 Hook 与事件](#hooks) | onParamsChange、onOpen、onClose、onReset |
| [11. 切换、重置与输出顺序](#session-state) | 状态保留、重置范围、消息排序 |
| [12. 本地化与发布验证](#localization) | 语言回退、文档声明、发布检查 |

<a id="quick-start"></a>

## 2. 最小工具包

创建一个目录，在其中放入两个 UTF-8 文件。先将以下内容保存为 `manifest.yaml`。这个工具只有一个操作，要求用户填写姓名。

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

在同一目录中创建入口文件 `greet.py`：

~~~python
def main(ctx):
    name = ctx.params["name"]
    message = {"en": "Hello", "zh-CN": "你好"}.get(ctx.locale, "Hello")
    ctx.json({"message": f"{message}, {name}!"})
~~~

将两个文件压缩成 ZIP，使 `manifest.yaml` 位于压缩包根目录。导入 ZIP，安装 Python 环境，选择**打招呼**，输入姓名并运行。结果区会按应用显示语言展示问候语。需要实现多个操作时，可以参考完整的 [Python](../examples/python-example/)、[Node.js](../examples/node-example/)、[Bash](../examples/bash-example/) 和 [PowerShell](../examples/pws-example/) 工具包。

<a id="manifest"></a>

## 3. 清单与运行环境

| 顶层字段 | 是否必填 | 类型与用途 |
| --- | --- | --- |
| `manifestVersion` | 是 | 整数 `1`，表示工具包格式版本。 |
| `id` | 是 | 稳定的工具标识，也用于关联设置和持久数据。ToolDeck 将 `.imports` 保留给导入临时目录，不能用作工具 ID。 |
| `name` | 是 | 工具显示名称，可以是文本或语言映射；映射缺少可用译文时显示工具 ID。 |
| `version` | 是 | 工具自身的 SemVer 版本字符串，例如 `"1.2.0"`。 |
| `description` | 否 | 工具名称下方的简短说明，支持多语言文本。 |
| `icon` | 否 | 包内图片的相对路径；缺省时界面使用工具名称的首字符。 |
| `hostApi` | 是 | 执行协议的 SemVer 版本范围，应包含当前版本 `0.1.0`。 |
| `platforms` | 否 | 非空的平台对象列表，声明操作系统和架构，见下文。 |
| `runtime` | 是 | 包含 `kind`、`version`（范围）和 `source` 的对象。 |
| `dependencies` | 否 | 对应运行时的包管理器及依赖文件。 |
| `settings` | 否 | 工具级持久设置的字段映射。 |
| `actions` | 是 | 非空映射，键为操作 ID，值为操作声明。 |
| `docs` | 否 | 包内 Markdown 文档列表，每项包含 `id`、`title`、`path`，可选填 `locale`。 |

### 身份、版本与包路径

每次发布沿用相同的 `id`，并递增符合 SemVer 的 `version`。工具 ID 使用小写反向域名，例如 `org.example.greeting`。操作、字段和文档的标识符以英文字母开头，可包含字母、数字和下划线。每个操作声明自己的 `name` 和独立的 `entry` 文件，多个入口可以导入共用模块。包内路径相对于工具根目录，使用 `/`；绝对路径和向上跳转的路径会被拒绝。

每个操作声明相对于工具目录的 `entry`。填写显示名称 `name`，按需提供 `description`、字段映射 `params`，以及 `execution: {timeoutSeconds: 60}` 等超时配置。每个入口都必须存在，且不同操作应指向不同文件。文档标题是字符串，翻译标题时在各语言的文档条目中分别填写。

### 操作声明清单

| 字段 | 必填 | 说明 |
| --- | --- | --- |
| `name` | 是 | 操作显示名称，支持语言映射。 |
| `entry` | 是 | 包内入口文件；不同操作使用不同入口文件，可导入共享代码。 |
| `description` | 否 | 操作说明，支持语言映射。 |
| `params` | 否 | 该操作的参数字段映射，见表单声明。 |
| `onParamsChange`、`onOpen`、`onClose`、`onReset` | 否 | 每个字段都是非空数组，用于声明[当前操作的 Hook](#hooks)。 |
| `execution.timeoutSeconds` | 否 | 超时秒数；零或省略表示不设置工具定义的超时。 |

### 运行时和安装配置

| manifest 字段 | 填写内容 |
| --- | --- |
| `manifestVersion`、`hostApi` | manifest 格式版本填写 1。另用 `hostApi` 指定兼容的执行协议版本范围，与工具自身的版本分别管理。 |
| `platforms` | 省略表示支持所有平台，也可列出 `{os: linux, arch: [amd64, arm64]}` 等条目。操作系统可选 `windows`、`macos`、`linux`。省略 `arch` 表示支持该系统的所有架构。 |
| `runtime` | 选择 `python`、`nodejs`、`bash` 或 `powershell`，声明 SemVer 版本范围和 `source: system`。PowerShell 使用 `pwsh`。 |
| `dependencies` | Python 使用 `{manager: pip, file: requirements.txt}`。即使省略依赖声明，uv 也会创建独立的 `.venv`。Node.js 使用 `{manager: npm, file: package.json}`，可选填 `lockfile: package-lock.json`。将声明的文件放在工具包根目录。 |

导入时，ToolDeck 会拒绝 `hostApi` 范围不包含当前 Host API 版本的工具包。加载工具库时，已导入但不兼容的工具仍会显示在列表中，详情页会显示要求的版本范围和当前版本。ToolDeck 会阻止该工具运行操作、触发 Hook 和安装依赖。其他工具照常加载。

<a id="host-api-versioning"></a>

### Host API 版本范围

ToolDeck 主应用、Host API、清单格式（`manifestVersion`）和工具自身（`version`）分别管理版本。当前 Host API 为 `0.1.0`。在工具的 `manifest.yaml` 中声明 `hostApi: "^0.1.0"`，脚本可通过 `ctx.apiVersion` 读取实际运行的协议版本。

在 `0.y.z` 阶段，ToolDeck 以次版本号 `y` 划分协议的兼容范围。建议用 `^` 加上工具所需的最低 Host API 版本，并在最低版本和当前版本上测试。例如，`^0.1.0` 接受 `0.1.0` 和 `0.1.99`，排除 `0.2.0`。

按 [npm 版本范围语法](https://github.com/npm/node-semver#ranges)，`^` 后接完整版本号时，从左数第一个非零分量及其左侧各段保持不变。`x` 是通配符。下表以不带预发布标识的版本为例。

| `hostApi` 声明 | 等价范围 | 含义 |
| --- | --- | --- |
| `^0.1.0` 或 `0.1.x` | `>=0.1.0 <0.2.0` | 接受所有 `0.1` 系列版本。 |
| `^0.1.2` | `>=0.1.2 <0.2.0` | 最低要求 `0.1.2`。 |
| `^0.0.3` | `>=0.0.3 <0.0.4` | 只接受 `0.0.3`。 |
| `0.x.x` | `>=0.0.0 <1.0.0` | 接受主版本为 `0` 的所有版本，包含其他次版本。 |

<a id="forms"></a>

## 4. 表单声明

将跨次运行共用的配置放在顶层 `settings` 中，将本次操作的输入放在对应操作的 `params` 中。两者都以字段名为键，每个字段都需要 `schema`。使用 `required: true` 要求字段必须提供。字段缺失时使用该字段的 `schema.default`；`ui.placeholder` 仅供输入提示。在设置字段上使用 `secret: true` 可以遮蔽界面上的值；保存的设置位于 `.tooldeck/settings.json`。

支持的类型有 string、number、integer、boolean、array、object 和 null。可使用 `enum`、`const`、数值上下限、字符串长度和正则、数组元素类型和数量、元素唯一性，以及对象属性、必填键和布尔型 `additionalProperties` 等约束。宿主会在执行前验证输入值。

### 字段声明参考

| 字段 | 含义 |
| --- | --- |
| `schema` | 必填，定义提交值的 JSON Schema。可使用 `type`、`default`、`const`、`enum`。字符串可用 `minLength`、`maxLength`、`pattern`，数值上下限使用 `minimum`、`maximum`。 |
| `schema.items`、`minItems`、`maxItems`、`uniqueItems` | 定义数组元素、数量和唯一性。对象使用 `properties`、属性名数组 `required` 及 `additionalProperties`。 |
| `required` | 字段级布尔值，默认 false，只检查是否提供。若要求非空字符串或非空数组，还应加 `minLength: 1` 或 `minItems: 1`。显式 null 按 schema 校验。 |
| `secret` | 布尔值，默认 false。配合密码框遮蔽输入值，并提供显示或隐藏按钮。 |
| `ui` | 控制展示，包括 `component`、`label`、`description`（显示在控件下方）、`placeholder`。选择器还可配置 `mode`、`multiple`、`filters`，下拉框可配置 `options` 和 `multiple`。 |
| `path` | 指定 `kind: file` 或 `directory`，可选填 `mustExist`（默认 false）。已存在的路径必须符合指定类型。路径数组会逐项校验。 |
| `availableWhen` | 仅用于操作参数，读取同一操作内的其他字段；字段缺失时使用其默认值。 |

### 选择 UI 组件

| 控件 | 适用类型和实际行为 |
| --- | --- |
| `text` | 单行字符串，适合标题、语言代码等。示例文字放在 placeholder，需要预填的值放在 `schema.default`。 |
| `textarea` | 多行字符串，保留输入的文字和换行，适合提示词或备注。 |
| `number` | 数值输入。整数使用 `type: integer`，允许小数使用 `number`。清空后移除该输入值。 |
| `checkbox` | 布尔开关。如果脚本要求未操作时也收到明确的 false，请设置 `default: false`。 |
| `select` | 按 `schema.enum` 的顺序显示选项，`ui.placeholder` 仅在未选择时显示。`ui.options` 可为每个枚举值指定一个标签。脚本收到原始 JSON 值。非必填且无默认选项时可清空，清空后不提交该字段。 |
| `select` 配合 `multiple: true` | 使用 `type: array`，在 `schema.items.enum` 中声明选项。`ui.options` 可为每一项设置标签。脚本按选择顺序收到原始值数组。必填或有非空默认选择时至少保留一项。其他情况可清空，提交 `[]`。 |
| `tags` | 字符串数组，元素声明为 `items: {type: string}`。在多行编辑框中输入 JSON 数组，例如 `["draft", "review"]`。 |
| `file` | 单路径字符串，支持手动输入或浏览。`mode: open` 选择输入文件，`save` 打开保存对话框。保存时，若文件名没有扩展名，会补上首个筛选器的首个后缀。 |
| `file` 配合 `multiple: true` | 仅支持 open 模式。再次选择会追加路径、去重并保留选择顺序，列表中的文件可逐个移除。 |
| `directory` | 单个目录路径。可浏览已有目录，也可直接输入绝对路径。要允许尚未创建的输出目录，请设 `mustExist: false` 并由脚本创建。 |
| `password` | 使用字符串 schema，并设置 **`secret: true`** 来遮蔽输入。脚本收到字符串原值。 |
| JSON 编辑框 | 数组或对象省略 component 时，会显示多行 JSON 编辑框；格式错误会在表单中提示。 |

省略 `component` 时，优先根据枚举生成下拉框，其次按类型选择控件：布尔值用开关，整数和数值用数字输入框，数组和对象用 JSON 编辑框，其余使用文本框。

### 文件选择与条件字段

在 `ui` 下按需设置标签、说明和占位文字。可选控件为 `text`、`textarea`、`number`、`checkbox`、`select`、`tags`、`file`、`directory`、`password`。以下示例可直接放在一个操作的 `params` 下。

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

- 文件和目录选择器返回绝对路径。`ui.mode` 默认为 `open`，支持拖放。工具要写入的文件或目录用 `mode: save`，包括同时存放输入和结果的已有目录。用户通过浏览按钮选择这些位置。文件多选需要在 open 模式的 file 控件上开启，并将字段声明为字符串数组。后缀筛选填写不带点的扩展名。`path.kind` 和 `path.mustExist` 只用于校验所选路径，不影响选择器模式。脚本决定如何创建或覆盖产物。
- select 提交原始枚举值，选项标签仅控制显示。操作参数的 `availableWhen` 可读取同一操作的其他参数。隐藏字段按非必填处理；已提供的值仍会经过校验，也可能传入脚本。

### 使用 `availableWhen` 控制字段显隐

上例中，脚本约定未选择时处理全部格式。因此，留空或选中 ASS 时都会显示「保留字幕位置」，选择顺序不影响结果。

字段比较读取 `key` 指定的参数。字段缺失时使用其 schema 默认值。显式传入的 `null` 或 `[]` 会优先于默认值。

| 运算符 | 匹配规则 | 示例 |
|---|---|---|
| `eq`、`ne` | 比较完整值是否相等或不相等。数组顺序会影响结果。 | `{op: ne, key: mode, value: copy}` |
| `not` | 对单个子条件的结果取反。 | `{op: not, cond: {op: empty, key: formats}}` |
| `gt`、`gte`、`lt`、`lte` | 比较两个数字的大小。 | `{op: gte, key: quality, value: 20}` |
| `null`、`notNull` | `null` 匹配缺失或 null，`notNull` 取反。YAML 中的运算符 `'null'` 要加引号。 | `{op: 'null', key: sources}` |
| `empty`、`notEmpty` | `empty` 匹配缺失、null、`""` 或 `[]`，`notEmpty` 取反。空格、`0` 和 `false` 都算有值。 | `{op: notEmpty, key: sources}` |
| `in`、`notIn` | `in` 判断字段的完整值是否属于给定数组，`notIn` 取反。 | `{op: in, key: mode, value: [copy, encode]}` |
| `includes`、`notIncludes` | `includes` 判断字段数组是否包含指定元素，`notIncludes` 取反。 | `{op: includes, key: formats, value: ass}` |
| `includesAny` | 字段数组包含给定数组中的至少一项。 | `{op: includesAny, key: formats, value: [srt, ass]}` |
| `includesAll` | 字段数组包含给定数组中的全部元素，顺序不限，可以包含其他元素。 | `{op: includesAll, key: formats, value: [srt, ass]}` |

成员匹配沿用 `eq` 的 JSON 比较规则，数字 `1` 和字符串 `"1"` 不相等。`in`、`notIn`、`includesAny` 和 `includesAll` 的 `value` 必须是数组。字段缺失或类型不是数组时，`includes`、`includesAny` 和 `includesAll` 均返回假。对于数组字段，条件中写 `value: []` 时，`includesAny` 返回假，`includesAll` 返回真。

`and` 和 `or` 的 `cond` 接受条件数组，分别表示所有条件成立和任一条件成立。`not` 的 `cond` 接受单个条件对象。这三种运算符可以嵌套。下面的条件将上例的判断结果取反，只有已选择至少一种格式且没有选中 ASS 时才显示字段。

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

## 5. 操作执行与入口

每个操作都会在工具目录中启动独立进程。可通过操作的 `execution.timeoutSeconds` 设置超时秒数，零或省略表示工具未指定超时。脚本从宿主接收输入，完成后退出。未捕获的异常或非零退出码会使运行失败。

**Python 与 Node.js。** Python 定义 `main(ctx)`，Node.js 导出 `main(ctx)`，两者均支持异步函数。读取 `ctx.params`、`ctx.settings` 和 `ctx.locale` 获取参数、设置和显示语言。运行信息包括 `apiVersion`、`runId`、`actionId`、`toolId`、`toolVersion`。用 `ctx.paths.tool` 查找包内文件，`ctx.paths.data` 保存持久状态，`ctx.paths.temp` 存放本次运行的临时文件。用户产物的保存位置应从操作参数获取。

<a id="shell"></a>

### Shell 入口与环境变量

**Bash 与 PowerShell。** 从环境变量读取 `TOOLDECK_LOCALE`、`TOOLDECK_PARAM_<KEY>` 和 `TOOLDECK_SETTING_<KEY>`。字段名直接转为大写，保留已有下划线。命名时应确保转换后仍唯一。字符串按原文传递，布尔值为 `true` 或 `false`，数值使用 JSON 数字格式，数组、对象和 null 使用紧凑 JSON。缺失的字段没有对应变量。在 Bash 中用引号包住变量展开，在 PowerShell 中用 `$env:NAME` 读取，布尔值显式比较。普通输出写入 stdout，诊断信息写入 stderr。宿主还提供 `TOOLDECK_TOOL_DIR`、`TOOLDECK_DATA_DIR`、`TOOLDECK_TEMP_DIR`、`TOOLDECK_RUN_ID`、`TOOLDECK_ACTION_ID`、`TOOLDECK_TOOL_ID`、`TOOLDECK_TOOL_VERSION` 和 `TOOLDECK_API_VERSION`。

<a id="ctx-reference"></a>

## 6. ctx 分类清单

Python 和 Node.js 的操作及 hook 均接收以下上下文。Python 的 `params`、`settings` 是字典（例如 `ctx.params["name"]`），Node.js 中是对象（例如 `ctx.params.name`）。路径在两种语言中都通过属性访问，例如 `ctx.paths.data`。hook 事件通过独立的第二个参数 `event` 传入，不是 `ctx` 属性。Shell 脚本使用环境变量，不提供 `ctx` 对象。

| 分类 | 属性 | 类型 | 含义 |
| --- | --- | --- | --- |
| 调用身份 | [`ctx.apiVersion`](#ctx-property-apiVersion) | 字符串 | Host API 版本，当前为 `0.1.0`。 |
| 调用身份 | [`ctx.runId`](#ctx-property-runId) | 字符串 | 本次调用的 ID；hook 有独立的运行 ID。 |
| 调用身份 | [`ctx.toolId`](#ctx-property-toolId) | 字符串 | 清单声明的工具 ID。 |
| 调用身份 | [`ctx.toolVersion`](#ctx-property-toolVersion) | 字符串 | 清单声明的工具版本。 |
| 调用身份 | [`ctx.actionId`](#ctx-property-actionId) | 字符串 | 本次调用所属的操作 ID。 |
| 输入与语言 | [`ctx.locale`](#ctx-property-locale) | 字符串 | 应用显示语言：`en` 或 `zh-CN`。 |
| 输入与语言 | [`ctx.params`](#ctx-property-params) | 对象／字典 | 包含已解析默认值的输入快照。hook 中无关的必填参数可能缺失；更新表单不会修改此快照。 |
| 输入与语言 | [`ctx.settings`](#ctx-property-settings) | 对象／字典 | 已解析的工具设置，包含已配置的秘密字段；不要将秘密写入日志。 |
| 路径 | [`ctx.paths.tool`](#ctx-property-paths-tool) | 字符串 | 工具包目录。 |
| 路径 | [`ctx.paths.data`](#ctx-property-paths-data) | 字符串 | 工具的持久数据目录。 |
| 路径 | [`ctx.paths.temp`](#ctx-property-paths-temp) | 字符串 | 本次调用的临时目录。 |

| 分类 | 函数 | 参数及行为 |
| --- | --- | --- |
| 结果与展示 | [`ctx.log(message, level)`](#ctx-log) | 输出字符串日志。级别可省略，默认为 `info`；也支持 `debug`、`warning`、`error`。 |
| 结果与展示 | [`ctx.json(value)`](#ctx-json) | 输出可 JSON 序列化的结果。 |
| 结果与展示 | [`ctx.progress(update)`](#ctx-progress) | 更新进度控件，传入 `{message}` 或 `{value, total, message?}`。数值必须有限，`total > 0`，且 `0 <= value <= total`。 |
| 结果与展示 | [`ctx.link(link)`](#ctx-link) | 添加链接，传入 `{kind, target, label?}`。`kind` 为 `file`、`directory` 或 `url`；文件系统路径须为绝对路径，网址须使用 HTTP(S)。 |
| 结果与展示 | [`ctx.table(table)`](#ctx-table) | 输出 `{columns, rows}`。列包含唯一的 `key` 字符串和可选的 `label` 字符串；每行是对象。详见下方表格说明。 |
| 结果与展示 | [`ctx.details(section)`](#ctx-details) | 向折叠区追加文本，传入 `{id, title, text}`。同一次调用中，相同 ID 的文本追加到同一折叠区。 |
| 表单与输出控制 | [`ctx.updateParams(patch)`](#ctx-updateparams) | 更新所属操作的表单值或展示属性。操作和 hook 均可调用；过期 hook 及 `close` 的表单更新会被忽略。详见后文表单更新说明。 |
| 表单与输出控制 | [`ctx.clearOutput()`](#ctx-clearoutput) | 清空所属操作的整个输出区，不重置表单或停止任务。 |

上表的对象写法用于说明字段，并非 Python 调用语法。Python 应传入字典，例如 `ctx.progress({"value": 1, "total": 2})`。这些输出函数用于发送事件，不返回服务结果或更新后的表单值。

<a id="ctx-properties"></a>

## 7. ctx 属性逐项说明

<a id="ctx-property-params"></a>

### `ctx.params`

本次操作或 hook 的输入快照，包含默认值。Node.js 用 `ctx.params.name`，Python 用 `ctx.params["name"]`。hook 中参数可能尚未填全，读取可选值时先检查是否存在；`updateParams` 不会反向修改这个快照。

<a id="ctx-property-settings"></a>

### `ctx.settings`

工具级设置，作用于该工具的所有操作。Node.js 通过属性读取，Python 通过字典读取。密钥字段也包含在内，密码遮罩不意味着脚本无法读取；不要输出这些值。

<a id="ctx-property-locale"></a>

### `ctx.locale`

应用当前显示语言，值为 `en` 或 `zh-CN`。用它选择脚本输出、表格列标题和链接标签；清单内的语言映射由宿主解析。

<a id="ctx-property-apiVersion"></a>

### `ctx.apiVersion`

执行协议版本，当前为 `0.1.0`。工具包的 `version` 独立管理，清单的 `hostApi` 声明兼容的协议范围。

<a id="ctx-property-runId"></a>

### `ctx.runId`

本次调用的标识。正式操作和每次 hook 调用均有各自的 ID，可用于关联调用级诊断；不要将它作为工具的持久身份。

<a id="ctx-property-actionId"></a>

### `ctx.actionId`

本次调用所属的操作 ID。多个操作复用同一个 Hook 脚本时，脚本可以通过 `ctx.actionId` 识别调用方。

<a id="ctx-property-toolId"></a>

### `ctx.toolId`

清单中稳定的工具 ID。升级时保持不变，用于区分不同工具；不要与显示名称混用。

<a id="ctx-property-toolVersion"></a>

### `ctx.toolVersion`

当前安装的工具包版本，即清单中的 SemVer `version`。可用于诊断中标识脚本版本。

<a id="ctx-property-paths-tool"></a>

### `ctx.paths.tool`

工具包根目录，也是操作进程的工作目录。用户可以在**应用设置**中选择其父目录，请使用宿主提供的路径定位随包分发的资源。

<a id="ctx-property-paths-data"></a>

### `ctx.paths.data`

工具的持久数据目录位于工具包根目录下的 `.tooldeck/data/`。ToolDeck 在执行操作或 hook 前创建该目录。Python 和 Node.js 通过 `ctx.paths.data` 访问，Bash 和 PowerShell 通过 `TOOLDECK_DATA_DIR` 访问。请使用宿主提供的路径保存会话、缓存和其他跨调用状态。用户指定的最终产物位置应从操作参数获取。

升级、覆盖安装、降级和卸载环境都会保留运行数据。删除工具时，用户可以单独勾选删除运行数据。重新导入同一 ID 的工具后，保留的数据直接可用，与是否恢复工具设置无关。

用户也可以在工具空闲时从右上角菜单选择**清理运行数据**。确认后，ToolDeck 会清空此工具的 `.tooldeck/data/` 并保留空目录，工具设置和依赖环境保持不变。操作和 Hook 应能在目录为空时初始化所需的文件和子目录。

<a id="ctx-property-paths-temp"></a>

### `ctx.paths.temp`

本次调用的临时工作目录，用于中间文件。需要后续调用读取的数据应写入 `ctx.paths.data`，不要依赖临时文件长期保留。

<a id="ctx-output-functions"></a>

## 8. ctx 输出函数逐项说明

<a id="ctx-log"></a>

### `ctx.log(message, level = "info")`

输出一条文本日志。`message` 必须为字符串；`level` 可选 `debug`、`info`、`warning`、`error`。普通 stdout/stderr 也会进入文本日志。输出会被记录，避免包含密钥。

~~~js
ctx.log("Processing");
ctx.log("No matching files", "warning");
~~~

<a id="ctx-json"></a>

### `ctx.json(value)`

用于展示 JSON 数据，宿主保留值的结构和类型；`ctx.log` 则用于带级别的文本日志。它不是操作返回值，也不代表下游数据传递机制。

输出一个 JSON 结果，用于字符串、列表或结构化数据。只能传递可 JSON 序列化的值，不要传入循环引用、函数或非有限数值。每次调用追加一条输出，不会替换之前的结果。

~~~js
ctx.json({count: 2, files: ["a.txt", "b.txt"]});
~~~

<a id="ctx-progress"></a>

### `ctx.progress(update)`

更新独立的进度控件。可只传 `{message}`；若提供 `value` 或 `total`，则必须同时提供两者，且均为有限数值，`total > 0`、`0 <= value <= total`。`message` 可与数值一起提供。

~~~js
ctx.progress({message: "Preparing"});
ctx.progress({value: 1, total: 2, message: "Processing files"});
~~~

<a id="ctx-link"></a>

### `ctx.link(link)`

在独立链接区添加入口。`kind` 为 `file`、`directory` 或 `url`，`target` 为绝对文件系统路径或 HTTP(S) 网址，`label` 可省略。文件链接在目录中定位文件，目录链接打开目录。

~~~js
ctx.link({kind: "directory", target: ctx.paths.data, label: "Data folder"});
ctx.link({kind: "url", target: "https://example.org", label: "Website"});
~~~

<a id="ctx-details"></a>

### `ctx.details(section)`

Python 和 Node.js 可通过 `ctx.details({id, title, text})` 向默认收起的区域追加纯文本。每次运行中，相同 ID 的片段按原样连续拼接，中间不会插入时间戳或分隔符。需要换行时，在 `text` 中传入换行符；要显示另一个区域，请使用不同的 ID。

~~~python
ctx.details({"id": "diagnostics", "title": "Diagnostics", "text": "Checking "})
ctx.details({"id": "diagnostics", "title": "Diagnostics", "text": "files…\n"})
~~~

<a id="ctx-table"></a>

### `ctx.table(table)`

一次操作产生多条同类结果时（例如一批文件及其大小），可将它们放进一张表。每次调用都会在结果区追加一张独立表格。Python 和 Node.js 使用相同的 JSON 数据结构。

| 成员 | 格式与展示规则 |
| --- | --- |
| `columns` | 非空数组，顺序即展示顺序。每列必须有唯一、非空的字符串 `key`，可选字符串 `label`。省略标签时显示键名。 |
| `rows` | 行对象数组，按数组顺序展示。空数组只显示表头。每个单元格按列键取值，行中额外的属性不展示。 |
| 单元格 | 缺失或 null 显示为空白。字符串、有限数值和布尔值按文本展示。数组及普通对象显示为 JSON。所有数据都必须能序列化为 JSON。 |
| 可点击单元格 | 使用对象，`kind` 填 `file` 或 `directory`，`target` 填绝对路径，`label` 可省略。点击可定位文件或打开目录，未指定标签时显示路径。网页链接使用单独的 `ctx.link`。 |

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

这个例子会生成两行可点击的结果。目录行没有提供 `bytes`，因此大小一栏留空。相同写法的 JavaScript 入口见 [Node.js 表格示例](../examples/node-example/table.mjs)。如需翻译列标题和链接标签，请在调用 `ctx.table` 前根据 `ctx.locale` 选择文字。

<a id="ctx-controls"></a>

## 9. ctx 表单与输出控制

<a id="ctx-updateparams"></a>

### `ctx.updateParams(patch)`

正式操作也可以调用 `ctx.updateParams(patch)`，例如在操作成功后复位一次性勾选框。

Python 和 Node.js 的 hook 可以调用 `ctx.updateParams(patch)`。补丁的键必须是当前操作已声明的参数名。一次调用中的修改一起生效，任一字段或值无效时整批拒绝。`ctx.params` 始终是本轮调用开始时的快照。写回会刷新表单并重新计算显隐条件，不会再次触发 `paramsChange`。过期 hook 调用不能写回。切换操作或工具会在本次应用会话内保留各操作的参数和动态修改。运行任务的参数更新会写回所属操作保存的表单，即使当前正在查看其他工具。替换或删除工具包时会清除保存的表单。

| 属性 | 行为 |
| --- | --- |
| `value` | 设置符合字段 schema 的 JSON 值。只有 schema 允许时才能显式设置 `null`。 |
| `unset: true` | 移除字段值，包括预填的默认值。要清空选择时使用它，不与 `value` 同时提供。 |
| `options` | 用 `{value, label?}` 对象数组替换下拉选项。值必须唯一且满足字段 schema；标签可省略，指定时须为非空字符串。空数组表示没有候选项。 |
| `visible` | 布尔值。只有该标志与 `availableWhen` 都允许时才显示。隐藏字段免于必填检查，已提供的值仍需校验。 |

若选项在运行时才能确定，声明 `ui.component: select` 和基础 schema，例如 `{type: string}`。若同时声明了 `schema.enum`，动态选项只能是它的子集。旧选中值不在新列表中时，须在同一个补丁里选定新值或提供 `unset: true`。正式运行前，宿主会再次按当前选项校验提交值。若显隐完全取决于其他参数的值，优先使用 `availableWhen`。

多选下拉的动态选项按 `schema.items` 校验，例如 `{type: array, items: {type: string}, default: []}`。如果声明了 `schema.items.enum`，动态选项须为其子集。替换选项时，已有选择必须全部有效，否则在同一补丁中提交新的 `value` 数组或使用 `unset: true`。

~~~js
ctx.updateParams({
  sourceFile: {
    options: names.map(value => ({value, label: value})),
    visible: names.length > 0,
    ...(names.length ? {value: names[0]} : {unset: true}),
  },
});
~~~

可在 [Node.js 示例 manifest](../examples/node-example/manifest.yaml) 中选择 **Inspect a folder**。[目录 hook](../examples/node-example/list-files.mjs) 会在切换目录时尽量保留同名文件，否则选中第一个文件；目录为空时清空选中值并隐藏下拉框。

<a id="ctx-clearoutput"></a>

### `ctx.clearOutput()`

`ctx.clearOutput()` 清空所属操作输出区当前已有的全部内容，包括所有 hook 输出、运行日志、JSON、表格、折叠区、进度、链接和系统完成提示。它不重置表单、不停止任务，也不删除磁盘文件或日志；之后到达的新输出继续展示。切换页面后，清空仍作用于发起调用的操作，不会清空其他工具或操作。过期 hook 的清空请求会被忽略。

~~~js
ctx.clearOutput();
ctx.log("Output cleared");
~~~

<a id="hooks"></a>

## 10. 操作 Hook 与事件

在需要自动执行脚本的操作下声明 Hook。导入确认弹窗会列出各个操作自动执行的脚本。

| `actions.<id>` 下的字段 | 脚本收到的 `event.type` | 触发时机 |
| --- | --- | --- |
| `onParamsChange` | `paramsChange` | 用户提交匹配的参数变化。 |
| `onOpen` | `open` | 进入操作页面，或页面可见时该操作的环境安装就绪。 |
| `onClose` | `close` | 用户离开操作页面。 |
| `onReset` | `reset` | 用户点击**重置**，宿主完成表单和输出重置后。 |

四个字段均可省略，填写时必须使用非空数组。每一项都要用 `entry` 指定相对于工具包根目录的入口文件。只有 `onParamsChange` 的数组项可选填 `paramKeys`。宿主根据字段名确定事件类型，按操作、事件和数组中的位置区分每个处理器。

同一事件可以注册多个处理器，不同操作和事件也可以分别引用同一个脚本。每项声明独立生效。下面的配置节选自 [Node.js 示例](../examples/node-example/manifest.yaml)。两个操作都用 [preview-name.mjs](../examples/node-example/preview-name.mjs) 监听各自的 `name` 参数，只有 `write` 在打开、离开和重置时调用 [lifecycle.mjs](../examples/node-example/lifecycle.mjs)。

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

### 处理器参数

Node.js 导出 `main(ctx, event)`，Python 定义 `main(ctx, event)`。事件对象包含 `type`，只有 `paramsChange` 事件还包含实际变化的参数名数组 `changedKeys`。Bash 和 PowerShell 从 `TOOLDECK_EVENT` 读取同一事件的 JSON。复用脚本时，可通过 `ctx.actionId` 或 `TOOLDECK_ACTION_ID` 识别操作。

Hook 收到的是应用默认值后的操作表单快照，此时必填字段可能尚未填全。每个处理器都需要兼容且已就绪的运行环境，超时为 30 秒。用户点击**运行**时单独执行正式操作。

### `onParamsChange`

省略 `paramKeys` 时监听当前操作的全部参数。填写时必须提供非空数组，键名不能重复，且每个键都必须在当前操作的 `params` 中声明。宿主在启动脚本前按实际变化的参数名过滤。其他操作的同名参数和工具设置都不会触发此处理器。

- 单行、多行、密码、数字、JSON 和 tags 输入框在离焦时提交。手动输入文件或目录路径也遵循此规则。改完又改回原值，离焦时不会触发。
- 下拉框、复选框、对话框确认选择及多选文件移除会立即提交。取消选择、填充默认值、切换操作和调用 `ctx.updateParams()` 都不会触发 `paramsChange`。

下面的脚本会先清空所属操作的输出区，再显示新名字。修改 `destination` 不会影响名字预览。

~~~js
export function main(ctx) {
  ctx.clearOutput();
  if (ctx.params.name) ctx.log(`Name for this greeting: ${ctx.params.name}`);
}
~~~

直接返回时，历史输出保留。再次输出时，内容追加。Python 和 Node.js 的 Hook 可调用 `ctx.clearOutput()` 清空所属操作的整个输出区。再次触发同一处理器后，宿主会忽略上一次调用迟到的输出和清空请求。

### `onOpen` 与 `onClose`

切换操作、选择其他工具，以及离开或返回“操作”标签页时，宿主会调用相应的处理器。编辑参数或重复选择当前操作不会重复触发。[Greeting on open 示例](../examples/node-example/greet-on-open.mjs) 为 `onOpen` 和**运行**按钮复用了同一个入口。

关闭处理器收到离开前的表单快照。输出归属原操作，宿主忽略对表单的写回。打开处理器收到进入时的表单快照。切换时先调度原操作的关闭，再调度新操作的打开，无需等待关闭脚本执行完毕。离开页面时，宿主取消尚未完成的参数变化处理器并忽略迟到的更新。

运行中切换工具仍会触发页面事件，原任务会继续执行。关闭处理器应保留任务仍在使用的资源。退出应用时不保证触发关闭事件。

### `onReset`

用户手动重置后，`ctx.params` 包含恢复后的默认值。此时宿主已移除动态选项和显隐修改，旧输出已清空。处理器可以输出重置提示或通过 `ctx.updateParams()` 初始化表单。切换页面、导入工具、调用 `ctx.clearOutput()` 或 `ctx.updateParams()` 都不会触发此事件。工具运行期间**重置**按钮不可用。

<a id="session-state"></a>

## 11. 切换、重置与输出顺序

在本次应用会话内，切换操作或工具会保留每个操作的表单和最近一次运行输出。点击**重置**会恢复当前操作在清单中声明的默认值、移除动态表单修改，并清空该操作的运行和 Hook 输出，不影响其他操作。宿主取消该操作尚未完成的 Hook 并忽略迟到的回复，随后向当前操作的 `onReset` 处理器发送 `reset` 事件，传入恢复默认值后的表单。重置不会触发 `paramsChange`、`open` 或 `close`。工具有任务运行时不可重置。重置不会删除工具生成的文件或磁盘日志。

前端按接收顺序混排 hook 与正式操作的日志、普通输出、表格和完成提示，并显示接收时间。同一毫秒内收到的消息也保持先后顺序。进度条和链接单独展示。折叠区保留在首次出现的位置，后续片段追加到该区。

<a id="localization"></a>

## 12. 本地化与发布验证

[Python 示例](../examples/python-example/manifest.yaml)和 [Bash 示例](../examples/bash-example/manifest.yaml)演示多语言写法：字段标签使用语言映射，文档分别提供英文和简体中文版，脚本也会根据应用语言选择输出文字。[Node.js 示例](../examples/node-example/manifest.yaml)和 [PowerShell 示例](../examples/pws-example/manifest.yaml)演示单语言写法：直接填写英文字符串，在两种应用语言下都显示相同的英文。

工具和操作的名称、描述，以及字段标签、说明、占位文字和选项标签都支持纯文本或语言映射。映射会先查找当前语言，再查英文。两者都缺失时，工具和操作名称使用 ID，字段标签使用字段名，选项标签使用枚举值；说明和占位文字留空。

同一篇 Markdown 文档的多个译本共用 ID，各自指定语言和文件。宿主依次选择当前语言、英文、未指定语言的通用文档。需要可点击的引用时，请使用显式 Markdown 链接。

~~~yaml
docs:
  - { id: guide, locale: en, title: User guide, path: README.md }
  - { id: guide, locale: zh-CN, title: 使用说明, path: README.zh.md }
~~~

### ZIP 导入过滤规则

首次导入、重新导入、升级、覆盖安装和降级时，ToolDeck 会在读取清单之前跳过以下内容。规则适用于 ZIP 内的每一层，名称匹配不区分大小写。被忽略目录中的所有内容都会跳过。

| 类型 | 忽略规则 |
| --- | --- |
| 文件和目录 | 所有名称以点号开头的条目，包括 `.tooldeck/`、`.git/`、`.venv/`、`.env` 和 `.npmrc` |
| 目录 | `node_modules/`、`test/`、`tests/`、`__pycache__/`、`__MACOSX/` |
| 文件 | `Thumbs.db`、`desktop.ini` |

将测试脚本、测试数据和仅用于测试的辅助文件统一放在工具根目录的 `tests/` 中，例如 `tests/test_extract.py` 或 `tests/convert.test.mjs`。在工具根目录运行 `python -m unittest discover -s tests` 或 `node --test tests/*.test.mjs`。入口脚本、图标、文档和运行资源应放在导入范围内。请在清单中声明依赖。

### 自定义导入规则

需要排除其他文件时，在 `manifest.yaml` 同级创建 UTF-8 编码的 `.tooldeckignore`，打包时将它放入 ZIP。ToolDeck 只读取工具根目录的这份规则文件，即使 ZIP 外面有一层目录，匹配路径仍相对于 `manifest.yaml` 所在目录。规则文件本身不会安装或记入文件清单。

使用 `.gitignore` 语法，每行一条规则，使用 `/` 分隔路径。自定义规则区分大小写，后面的匹配规则优先。开头的 `/` 锚定工具根目录，末尾的 `/` 只匹配目录。`*` 匹配单层名称，`**` 可以跨目录。`!` 可重新包含已排除的路径，但父目录也必须允许导入。系统默认规则始终优先，`!test/`、`!tests/` 或 `!.tooldeck/` 都无法取消系统排除。

~~~gitignore
# 忽略根目录的构建产物和任意层级的临时文件
/build/
*.tmp
assets/**/draft-*.png

# 保留示例配置
config/*.json
!config/example.json
~~~

### 导入优先级

1. **系统排除规则**优先级最高。如果清单引用的路径命中系统排除规则，或 ZIP 中缺少引用的文件，ToolDeck 会拒绝导入，提示文件路径和原因。请使用工具根目录内的相对文件路径。
2. **根目录的 `manifest.yaml` 和直接引用的文件**始终保留，包括 `icon`、`dependencies.file`、`dependencies.lockfile`、`actions.*.entry`、各操作的 `onOpen`、`onClose`、`onReset` 和 `onParamsChange` 数组中的全部入口，以及所有语言版本的 `docs[].path`。即使自定义规则排除了整个父目录，ToolDeck 也会导入这些文件。
3. **`.tooldeckignore`** 决定其余文件的取舍。默认导入没有命中排除规则的文件。

例如，`*.txt` 不会排除已声明的 `requirements.txt`。`docs/` 会保留清单中列出的每份指南，跳过该目录中的其他文件。脚本间接加载的模块、文档引用的图片等资源需要自行确保未被排除。

导入过滤不会修改原始 ZIP。打包前请移除本机设置、运行数据、日志和密钥，避免随 ZIP 分发。

### 导入文件清单与完整性

每次成功导入后，ToolDeck 在工具目录的 `.tooldeck/package.json` 中记录工具版本 `version`、UTC 导入时间 `importedAt` 和 `files`。其中 `files` 以使用 `/` 分隔的相对文件路径为键，值为 `sha256:` 加 64 位十六进制摘要。记录只包含实际导入的文件。升级、覆盖或降级成功后更新清单，卸载依赖时保留，删除工具时移除。

用户可在工具右上角的 **…** 菜单中手动选择**完整性检查**。检查只报告结果，不会自动运行或恢复文件。请将运行时状态写入 `ctx.paths.data`，避免修改包内文件。

发布前，将 ZIP 导入 ToolDeck，安装环境并逐个运行操作。验证遗漏必填项时的提示、两种显示语言和实际产物位置。发布更新时，验证升级流程并确认本地数据得到保留。[应用使用说明](user-guide.zh-CN.md)介绍了导入和升级的具体步骤。
