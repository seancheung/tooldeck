import { CheckCircleIcon, CircleNotchIcon, WarningCircleIcon } from '@phosphor-icons/react';
import { Button } from './components/controls';
import Dialog from './components/ui/dialog';
import { useTranslator } from './i18n';

export type IntegrityReport = {
  total: number;
  modified: string[];
  missing: string[];
  unreadable: string[];
  added: string[];
};

export type IntegrityCheck = { name: string; report?: IntegrityReport; error?: string };

export function IntegrityDialog({check, close}: {check: IntegrityCheck; close: () => void}) {
  const tr = useTranslator();
  const {name, report, error} = check;
  const pending = !report && error === undefined;
  const failed = report && report.modified.length + report.missing.length + report.unreadable.length;
  const groups = report && [
    [tr('Modified files'), report.modified],
    [tr('Missing files'), report.missing],
    [tr('Unreadable files'), report.unreadable],
    [tr('Additional files'), report.added],
  ] as const;

  return <Dialog open closeOnOutsidePress className="app-dialog" title={tr('Check integrity')} description={name}
    closeLabel={tr('Close')} closable={!pending} onOpenChange={open => { if (!open && !pending) close(); }}
    footer={!pending && <Button type="button" variant="primary" autoFocus onClick={close}>{tr('OK')}</Button>}>
    <div role="status" className="flex items-center gap-2 font-medium">
      {pending ? <CircleNotchIcon className="spin" size={20} aria-hidden="true"/>
        : error !== undefined || failed ? <WarningCircleIcon className="warning-text" size={20} aria-hidden="true"/>
        : <CheckCircleIcon className="text-success" size={20} aria-hidden="true"/>}
      {report ? failed
        ? tr('{failed} of {total} imported files failed verification.', {failed, total:report.total})
        : tr('All {count} imported files match.', {count:report.total})
        : pending ? tr('Checking imported files…') : tr('Could not check integrity.')}
    </div>
    {error && <p className="mt-3 select-text wrap-anywhere">{error}</p>}
    {groups?.map(([label, files]) => files.length > 0 && <section className="mt-4" key={label}>
      <h3>{label} ({files.length})</h3>
      <ul className="mt-2 rounded-md border border-base-400 bg-base-100 px-3 py-2 font-mono text-xs leading-6 select-text">
        {files.map(path => <li className="wrap-anywhere whitespace-pre-wrap" key={path}>{path}</li>)}
      </ul>
    </section>)}
    {!!report?.added.length && <p className="hint">{tr('Additional files are outside the imported file list and do not affect verification.')}</p>}
  </Dialog>;
}
