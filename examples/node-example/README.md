# Node.js Example

This example uses Host API 1.2.0 and Node.js 22. After importing the example, click **Install** to prepare its Node.js environment. Then set the greeting prefix and uppercase option in **Tool settings** and choose an action.

- **Preview greeting** takes a name and shows the greeting as structured output and a log entry.
- **Greeting on open** logs a greeting each time you select it. Its `onOpen` hook and **Run** both call `greet-on-open.mjs`. The hook clears previous output before printing the greeting.
- **Save greeting** writes the greeting to a new UTF-8 file. Select a destination in an existing directory. The result includes links to the file and its directory.
- **Show table** lists this guide and the tool directory as clickable rows and shows the guide size in bytes.
- **Inspect a folder** lists its regular files in a dropdown. Changing the folder keeps the previous filename when available or selects the first file. An empty folder hides the dropdown and clears the selection. Run the action to see the selected file's size and link.

## Try the action hooks

Select **Save greeting** and try **Reset**. Switch to **Show table** and back. Only **Save greeting** binds `lifecycle.mjs` to `onOpen`, `onClose` and `onReset`. The script receives `open`, `close` and `reset` respectively in `event.type`. Each call clears the output for **Save greeting** and logs the event and action ID. **Show table** has no automatic hooks.

Choose **Preview greeting** or **Save greeting**, edit **Name**, then press Tab. Each action binds `preview-name.mjs` to its own `onParamsChange` event. The hook clears the selected action’s output before displaying the new name. Clearing the name leaves the output empty. Changing **Destination** leaves the name preview untouched.
