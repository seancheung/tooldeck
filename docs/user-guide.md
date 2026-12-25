# Using ToolDeck

English | [简体中文](user-guide.zh-CN.md) · [Project overview](../README.md)

## Import and run your first tool

1. Choose **Import tool** at the bottom of the sidebar, or drop one ZIP onto the sidebar. Review the tool details and confirm the import. To try a bundled example, follow the [example build instructions](../README.md#run-from-source).
2. Select the tool and open **Information**. Check the tool ID, version, supported platforms, host API, runtime version and package requirements before installing.
3. Select **Install** if the tool needs an environment. Every Python tool gets a private `.venv`; uv uses a compatible local Python and installs packages only when the tool declares them. Node.js tools with dependencies use npm. Bash and PowerShell tools use the system shell.
4. Open **Docs** to read the tool's instructions. If **Tool settings** is available, configure reusable values such as executable paths and save them.
5. Open **Actions**, select an action and fill in its parameters. Drop files or folders the tool will read onto the corresponding field, or use the browse button. Multi-file fields let you add several files at once and remove individual entries. Use the browse button to choose an output file or folder. Changing a parameter may reveal other required fields. Once the parameters are ready, select **Run**.
6. Follow progress and logs in the result pane. Depending on the tool, results can include tables and clickable file or directory links. **Stop run** cancels an active job. A tool's own instructions specify whether a later run can resume interrupted work.

Review the automatic hooks in the import dialog. Each hook belongs to a specific action and can run when you open, leave or reset that action, or change one of its parameters. For example, **Greeting on open** in the Node.js example prints a greeting as soon as you select it. **Show table** in the same tool waits for you to click **Run**.

Search the sidebar by name, tool ID or runtime. The star in the tool header adds it to **Favorites**.

Deleting a tool removes it from Favorites immediately. After a successful refresh, including at startup or when you switch libraries, ToolDeck also removes favorites whose IDs are missing from the current library. Tools listed with a load error stay in Favorites.

Select a tool and choose **… → Open directory** in the upper right to open its folder in the system file manager. This also works before installing dependencies and when the tool fails to load.

## Application settings

Open **App settings** from the sidebar. The lower left shows the current ToolDeck and Host API versions. Each tool’s **Information** tab lists its supported Host API range. The initial display language follows the system language when supported and otherwise defaults to English. Select English or Simplified Chinese and save to switch. A tool can supply translated field labels, documentation and script output.

Use **General** for language, tools directory and import settings. **Runtimes** shows the paths detected for Node.js, uv, PowerShell and Bash. Leave the Node.js and uv paths blank for automatic detection, select an executable manually or use **Detect again** after installing it. Python tools also need a local interpreter that satisfies the version range in **Information**. Bash and PowerShell must be available on `PATH` as `bash` or `pwsh`.

**Allow reinstalls and downgrades** is off by default. When a ZIP has the same tool ID as an existing tool, ToolDeck normally accepts only a newer version. To import the same version or an older one, enable **Allow reinstalls and downgrades** in **App settings** and save. Import the ZIP and review both versions before confirming.

### Set environment variables for all tools

In **App settings → Environment variables**, enter or paste one `NAME=value` pair per line. For example, the following settings limit concurrent uv downloads, increase retries and extend the timeout.

```text
UV_CONCURRENT_DOWNLOADS=2
UV_HTTP_RETRIES=5
UV_HTTP_TIMEOUT=300
```

Select **Save** to apply these values to future dependency installations (including uv and npm), hooks and actions for every tool. No restart is needed. Values override inherited variables in tool processes and leave your system environment unchanged. Delete a line and save to remove the override. Use `NAME=` to set an empty value.

- Use letters A–Z or a–z, digits and underscores. Start with a letter or underscore. The `TOOLDECK_` prefix is reserved. Names are case-insensitive on Windows.
- Everything after the first equals sign is literal, including spaces and other equals signs. Omit quotes, `$env:`, `export` and references to other variables.
- A custom `PATH` replaces the inherited search path. Python tools still search their virtual environment first, and npm searches the selected Node.js directory first. ToolDeck sets `VIRTUAL_ENV` and removes `PYTHONHOME` and `PYTHONPATH` for Python tools.
- **All tools can read these values.** ToolDeck stores them in plain text in the app's `config.json`. Keep passwords and keys out of this list.

### Choose the tools directory

In **App settings**, **Tools directory** defaults to the `tools/` folder in the application data directory. Choose the folder that directly contains the tool ID folders. For example, if a tool lives at `D:\MyTools\org.tooldeck.subtitle-tool`, select `D:\MyTools`.

- **Use default location** resets the field to the default path. The button is disabled when that path is already selected.
- **Open in File Explorer** on Windows or **Open in file manager** on other platforms opens the displayed folder, even before you save.

Saving switches libraries immediately without moving files. Select the previous directory and save to switch back. Application logs and `config.json` keep their fixed locations.

## Import, uninstall or delete

ToolDeck checks every file directly referenced by the manifest, including all translations of each guide. Custom import rules cannot exclude these files. If a file is missing or blocked by a built-in rule, ToolDeck reports the path and reason and leaves the installed tool untouched.

ToolDeck uses randomly named subfolders of `.imports/` in the active tools directory to preview packages, install confirmed imports and roll back failed replacements. ToolDeck manages these temporary files and keeps the `.imports/` folder for reuse. No manual cleanup is needed.

| Operation | Effect |
| --- | --- |
| Upgrade, reinstall or downgrade a tool package | After confirmation, ToolDeck replaces the tool files and keeps settings, persistent data and logs. Changes to the runtime or dependencies may require reinstalling the environment. |
| Uninstall | Removes the installed environment. Scripts, settings and persistent data remain available for a later installation. |
| Delete | Removes the tool's scripts and environment. Select **Tool settings**, **Run data** (sessions, history and caches) or **Run logs for this tool** to delete them too. All three are kept by default. Files saved to user-selected locations are unaffected. |

If you kept the tool's settings, **Restore previous settings** is checked by default when you reimport a tool with the same ID. Uncheck it to use defaults and discard the saved settings after a successful import. If you cancel or the import fails, the settings stay intact. The tool automatically reuses retained run data. The settings choice does not affect run data or logs.

## Troubleshoot a tool that fails to load

At startup and when you switch libraries, ToolDeck loads each tool independently. If one tool fails to load, the others remain usable. Select the tool with a warning icon in the sidebar to see its **Load error** badge, tool ID and failure reason. The application log also records the tool ID and error category.

ToolDeck blocks actions, automatic hooks and dependency installation for that tool. The **…** menu in the upper right still lets you check integrity, clear the tool’s logs or run data, and delete the tool.

- **Incompatible Host API** — The details show the required range and the current version. Use a ToolDeck release that meets the requirement, or choose **Reimport tool** and select a compatible ZIP with the same tool ID. ToolDeck rejects incompatible incoming packages and leaves the installed copy untouched.
- **Damaged manifest or missing entry file** — Reimport a complete package. If the incoming version is the same or older, or ToolDeck cannot determine the installed version, first enable **Allow reinstalls and downgrades** in **App settings**. You may need to reinstall dependencies afterward.
- **Unreadable settings** — Back up `.tooldeck/settings.json` and uncheck **Restore previous settings** when confirming the reimport. ToolDeck removes the old settings only after a successful import.

## Check tool integrity

When the tool is idle, open **…** in the upper right and choose **Check integrity**. You can do this before installing dependencies. ToolDeck compares file paths and SHA-256 hashes with the last successful import. It lists modified, missing and unreadable files. Additional files appear separately and do not affect the result. Settings, run data, logs and dependency environments are excluded.

This read-only check runs only when you select it. It never repairs or restores files. The file list is stored locally, so a match cannot establish who published the tool or whether it is trustworthy.

## Find outputs and logs

Each tool has its own `<id>/` folder directly inside the selected tools directory. Its `.tooldeck/` folder holds the following items.

| Path relative to `<id>/` | Contents |
| --- | --- |
| `.tooldeck/data/` | Persistent run data, including sessions, history and caches |
| `.tooldeck/settings.json` | Saved tool settings |
| `.tooldeck/package.json` | Tool version, import time, relative file paths and SHA-256 hashes |
| `.tooldeck/logs/` | Tool run logs |

Retained items stay in place when you delete the tool.

Application and tool logs use the local date and roll over at midnight.

- **Application logs** are stored in `logs/YYYY-MM-DD.log` under the application data directory. Each entry includes a timestamp, level (INFO, WARN or ERROR), module and event. They cover startup and exit, configuration changes, imports, runtimes, job outcomes and errors. The first write each day removes application logs older than 30 days.
- **Tool logs** are stored in `<id>/.tooldeck/logs/YYYY-MM-DD.log` under the tools directory. They contain one JSON event per line, including script output. Use `runId` to distinguish runs and find the corresponding application log entries. Tool logs are exempt from the 30-day cleanup.

### Clear run data

Select a tool, open the **…** menu in the upper right and choose **Clear run data**. Review the tool name and ID, then select **Confirm cleanup**. Wait for any actions, hooks or dependency changes on that tool to finish first. Other tools can keep running.

**This cannot be undone.** ToolDeck removes all files and subdirectories in the selected tool’s `.tooldeck/data/`, including sessions, history and caches. It leaves the directory empty. Back up anything you want to keep outside this directory before confirming.

Tool files, installed dependencies, settings, run logs and all files outside this directory remain in place. ToolDeck records the result in the application log. Cleanup applies only to the selected tool.

### Clear logs

- To clear one tool's logs, open its **…** menu in the upper right, choose **Clear logs** and confirm. Wait for any active job on that tool to finish first. When deleting a tool, you can also select **Run logs for this tool**.
- In **App settings** under **Logs**, choose **Clear application logs** to delete only application logs. **Clear all tool logs** deletes logs in the last saved tools directory, including logs retained for deleted tools.

Cleanup removes only files named `YYYY-MM-DD.log` with a valid date directly in each selected log directory. Other files and subdirectories remain untouched. The result shows the number of files deleted.

Find generated files at the destination chosen for the action. Clearing logs keeps these files. Each run also has a temporary directory that ToolDeck cleans up when the run ends.
