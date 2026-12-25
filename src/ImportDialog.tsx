import Dialog from './components/ui/dialog';
import Checkbox from './components/ui/checkbox';
import { useState } from 'react';
import { Button } from './components/controls';
import { useTranslator } from './i18n';
import { actionHooks } from './actionHooks';
import { WarningCircleIcon } from '@phosphor-icons/react';

import type { Tool } from './types';
export interface ImportResult {
  id: string;
  name: string;
  version: string;
  previousVersion: string | null;
  versionChange: 'upgrade' | 'reinstall' | 'downgrade' | null;
  needsConfirmation: boolean;
  restoreSettings: boolean | null;
  manifest: Tool['manifest'];
}

export interface HostApiMismatch {
  kind: 'incompatibleHostApi';
  name: string;
  version: string;
  required: string;
  current: string;
}

export function isHostApiMismatch(error: unknown): error is HostApiMismatch {
  return typeof error === 'object' && error !== null && 'kind' in error && error.kind === 'incompatibleHostApi';
}

export function HostApiDialog({ details, close }: { details: HostApiMismatch; close: () => void }) {
  const tr = useTranslator();
  return <Dialog open closeOnOutsidePress className="app-dialog" closeLabel={tr("Close")} onOpenChange={open => { if (!open) close(); }}
    title={<span className="flex items-center gap-2"><WarningCircleIcon className="warning-text" size={22} aria-hidden="true"/>{tr("Incompatible Host API version")}</span>}
    description={tr("Cannot import “{name}” v{version}.", {name:details.name, version:details.version})}
    footer={<Button type="button" variant="primary" autoFocus onClick={close}>{tr("OK")}</Button>}>
    <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-5 gap-y-2 rounded-md border border-base-400 bg-base-100 p-4">
      <dt className="text-content-300">{tr("Required Host API")}</dt>
      <dd className="select-text wrap-anywhere font-mono font-medium">{details.required}</dd>
      <dt className="text-content-300">{tr("Current Host API")}</dt>
      <dd className="select-text wrap-anywhere font-mono">{details.current}</dd>
    </dl>
    <p className="mt-4 leading-relaxed text-content-200">{tr("Use a ToolDeck release that supports the required Host API, or choose a tool package compatible with your current Host API.")}</p>
  </Dialog>;
}

const labels = {
  import: ['Confirm tool import', 'Import'],
  upgrade: ['Confirm tool upgrade', 'Upgrade'],
  reinstall: ['Confirm tool reinstall', 'Reinstall'],
  downgrade: ['Confirm tool downgrade', 'Downgrade'],
};

export function ImportDialog({ details, busy, close, submit }: { details: ImportResult; busy: boolean; close: () => void; submit: (confirmation: ImportResult) => void }) {
  const tr = useTranslator();
  const m = details.manifest;
  const hooks = Object.entries(m.actions).flatMap(([id, action]) =>
    actionHooks(action).map(hook => ({ id, name: action.name, hook })));
  const [restoreSettings, setRestoreSettings] = useState(details.restoreSettings);
  const [title, confirm] = labels[details.versionChange ?? 'import'];
  return <Dialog closeLabel={tr("Cancel")} open onOpenChange={open => { if (!open && !busy) close(); }} closable={!busy} title={tr(title)} className="app-dialog" footer={<>
    <Button variant="secondary" className="secondary" autoFocus disabled={busy} onClick={close}>{tr("Cancel")}</Button>
    <Button variant="primary" className="primary compact" disabled={busy} onClick={() => submit({...details, restoreSettings})}>{busy ? tr("Importing…") : tr(confirm)}</Button>
  </>}>
    <div className="dialog-body"><h3>{m.name}</h3><p className="import-description">{m.description || tr("No description")}</p>
      <dl className="import-details"><dt>{tr("Tool ID")}</dt><dd>{m.id}</dd><dt>{tr("Version")}</dt><dd>{details.previousVersion ? 'v' + details.previousVersion + ' → ' : ''}v{m.version}</dd><dt>{tr("Runtime")}</dt><dd>{m.runtime.kind} {m.runtime.version}</dd><dt>{tr("Package manager")}</dt><dd>{m.dependencies?.manager || tr("No dependencies required")}</dd><dt>{tr("Actions")}</dt><dd>{Object.values(m.actions).map(a => a.name).join(tr(", "))}</dd>{hooks.length > 0 && <>
        <dt>{tr("Automatic hooks")}</dt>
        <dd className="space-y-2">{hooks.map(({ id, name, hook }) =>
          <div key={JSON.stringify([id, hook.event, hook.hookIndex])}>
            {name} · {hook.field}
            {hook.event === 'paramsChange' && <> ({hook.paramKeys?.join(tr(", ")) ?? tr("All parameters")})</>}
            <code className="block select-text text-xs text-content-300">{hook.entry}</code>
          </div>
        )}</dd>
      </>}</dl>
      {restoreSettings != null && <div className="mt-4">
        {details.versionChange && <p className="warning-text mb-2">{tr("ToolDeck could not read the saved settings. Keeping them may prevent the tool from loading.")}</p>}
        <Checkbox value={restoreSettings} disabled={busy} onChange={setRestoreSettings} label={tr("Restore previous settings")}/>
        <p className="hint">{tr("Uncheck to use defaults and delete the saved settings after a successful import.")}</p>
      </div>}
      {details.versionChange && !details.previousVersion && <p className="warning-text">{tr("The installed version is unknown. This will replace the existing tool.")}</p>}
      {details.versionChange && restoreSettings == null && <p className="hint">{tr("This replaces the tool files and keeps your settings. The environment is kept only if ToolDeck can verify that the runtime and dependencies match.")}</p>}</div>
  </Dialog>;
}
