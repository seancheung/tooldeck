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

Open **App settings** from the sidebar. The initial display language follows the system language when supported and otherwise defaults to English. Select English or Simplified Chinese and save to switch. A tool can supply translated field labels, documentation and script output.

Leave the Node.js and uv paths blank for automatic detection. If detection fails, select the executable or use **Detect again** after installing it. For Python tools, also check that a local interpreter satisfies the version range in **Information**. Bash and PowerShell must be available on the system path (`bash` or `pwsh`).

**Allow reinstalls and downgrades** is off by default. When a ZIP has the same tool ID as an existing tool, ToolDeck normally accepts only a newer version. To import the same version or an older one, enable **Allow reinstalls and downgrades** in **App settings** and save. Import the ZIP and review both versions before confirming.

## Import, uninstall or delete

| Operation | Effect |
| --- | --- |
| Upgrade, reinstall or downgrade a tool package | After confirmation, ToolDeck replaces the tool files and keeps settings and persistent data. Changes to the runtime or dependencies may require reinstalling the environment. |
| Uninstall | Removes the installed environment. Scripts, settings and persistent data remain available for a later installation. |
| Delete | Removes the tool, its scripts and environment. Tool settings are retained by default and restored on a later import. Select **Tool settings** to delete them. Optionally select **Run data** (sessions, history and caches) and **Run logs for this tool** to delete them too. Unchecked items are retained; files saved to user-selected locations are unaffected. |

## Find outputs and logs

The **Application data directory** contains `tools/<id>/` for installed tool files, `data/<id>/` for persistent script data and `logs/` for run records. Changing this setting switches libraries; existing files stay in the old directory. To return to the previous library, select its directory again.

Find generated files at the destination chosen for the action. Each run also has a temporary directory that ToolDeck cleans up when the run ends. **Clear run logs** removes saved run records and keeps generated files.
