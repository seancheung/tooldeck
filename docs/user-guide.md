# Using ToolDeck

English | [简体中文](user-guide.zh-CN.md) · [Project overview](../README.md)

## Import and run your first tool

1. Choose **Import tool** at the bottom of the sidebar, or drop one ZIP onto the sidebar. Review the tool details and confirm the import. To try a bundled example, follow the [example build instructions](../README.md#run-from-source).
2. Select the tool and open **Information**. Check the tool ID, version, supported platforms, host API, runtime version and package requirements before installing.
3. Select **Install** if the tool needs an environment. Every Python tool gets a private `.venv`; uv uses a compatible local Python and installs packages only when the tool declares them. Node.js tools with dependencies use npm. Bash and PowerShell tools use the system shell.
4. Open **Docs** to read the tool's instructions. If **Tool settings** is available, configure reusable values such as executable paths and save them.
5. Open **Actions**, select an action and fill in its parameters. Drop files or folders the tool will read onto the corresponding field, or use the browse button. Multi-file fields let you add several files at once and remove individual entries. Use the browse button to choose an output file or folder. Changing a parameter may reveal other required fields. Once the parameters are ready, select **Run**.
6. Follow progress and logs in the result pane. Depending on the tool, results can include tables and clickable file or directory links. **Stop run** cancels an active job. A tool's own instructions specify whether a later run can resume interrupted work.

Use the sidebar search to find an imported tool. The star in the tool header adds it to **Favorites**.

## Application settings

Open **App settings** from the sidebar. The lower left shows the current ToolDeck and Host API versions. Each tool’s **Information** tab lists its supported Host API range. The initial display language follows the system language when supported and otherwise defaults to English. Select English or Simplified Chinese and save to switch. A tool can supply translated field labels, documentation and script output.

Leave the Node.js and uv paths blank for automatic detection. If detection fails, select the executable or use **Detect again** after installing it. For Python tools, also check that a local interpreter satisfies the version range in **Information**. Bash and PowerShell must be available on the system path (`bash` or `pwsh`).

**Allow reinstalls and downgrades** is off by default. When a ZIP has the same tool ID as an existing tool, ToolDeck normally accepts only a newer version. To import the same version or an older one, enable **Allow reinstalls and downgrades** in **App settings** and save. Import the ZIP and review both versions before confirming.

## Import, uninstall or delete

ToolDeck checks every file directly referenced by the manifest, including all translations of each guide. Custom import rules cannot exclude these files. If a file is missing or blocked by a built-in rule, ToolDeck reports the path and reason and leaves the installed tool untouched.

| Operation | Effect |
| --- | --- |
| Upgrade, reinstall or downgrade a tool package | After confirmation, ToolDeck replaces the tool files and keeps settings, persistent data and logs. Changes to the runtime or dependencies may require reinstalling the environment. |
| Uninstall | Removes the installed environment. Scripts, settings and persistent data remain available for a later installation. |
| Delete | Removes the tool's scripts and environment. Select **Tool settings**, **Run data** (sessions, history and caches) or **Run logs for this tool** to delete them too. All three are kept by default. Files saved to user-selected locations are unaffected. |

If you kept the tool's settings, **Restore previous settings** is checked by default when you reimport a tool with the same ID. Uncheck it to use defaults and discard the saved settings after a successful import. If you cancel or the import fails, the settings stay intact. The tool automatically reuses retained run data. The settings choice does not affect run data or logs.

## Check tool integrity

When the tool is idle, open **…** in the upper right and choose **Check integrity**. You can do this before installing dependencies. ToolDeck compares file paths and SHA-256 hashes with the last successful import. It lists modified, missing and unreadable files. Additional files appear separately and do not affect the result. Settings, run data, logs and dependency environments are excluded.

This read-only check runs only when you select it. It never repairs or restores files. The file list is stored locally, so a match cannot establish who published the tool or whether it is trustworthy.

## Find outputs and logs

Each tool has a directory under `tools/<id>/` in the **Application data directory**. Its `.tooldeck/` directory holds the following items.

| Path relative to the tool directory | Contents |
| --- | --- |
| `.tooldeck/data/` | Persistent run data, including sessions, history and caches |
| `.tooldeck/settings.json` | Saved tool settings |
| `.tooldeck/package.json` | Tool version, import time, relative file paths and SHA-256 hashes |
| `.tooldeck/logs/` | Tool run logs |

Retained items stay in place when you delete the tool. Changing the application data directory switches libraries and leaves existing files in place. To return to a library, select its directory again.

In **App settings**, select **Open in File Explorer** on Windows or **Open in file manager** on other platforms under **Application data directory**. This opens the displayed folder even before you save a new selection. Log cleanup uses the saved data directory.

Application and tool logs use the local date and roll over at midnight.

- **Application logs** in `logs/YYYY-MM-DD.log` include a timestamp, level (INFO, WARN or ERROR), module and event. They cover startup and exit, configuration changes, imports, runtimes, job outcomes and errors. The first write each day removes application logs older than 30 days.
- **Tool logs** in `tools/<id>/.tooldeck/logs/YYYY-MM-DD.log` contain one JSON event per line, including script output. Use `runId` to distinguish runs and find the corresponding application log entries. Tool logs are exempt from the 30-day cleanup.

### Clear logs

- To clear one tool's logs, open its **…** menu in the upper right, choose **Clear logs** and confirm. Wait for any active job on that tool to finish first. When deleting a tool, you can also select **Run logs for this tool**.
- In **App settings** under **Logs**, choose **Clear application logs** to delete only application logs. Choose **Clear all tool logs** to delete logs for all tools, including deleted tools.

Cleanup removes only files named `YYYY-MM-DD.log` with a valid date directly in each selected log directory. Other files and subdirectories remain untouched. The result shows the number of files deleted.

Find generated files at the destination chosen for the action. Clearing logs keeps these files. Each run also has a temporary directory that ToolDeck cleans up when the run ends.
