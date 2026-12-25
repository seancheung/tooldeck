import Dialog from './components/ui/dialog';
import { Button } from './components/controls';
import { useTranslator } from './i18n';

interface Props {
  target: { id: string; name: string };
  clearing: boolean;
  disabled: boolean;
  close: () => void;
  submit: () => void;
}

export function ClearToolDataDialog({ target, clearing, disabled, close, submit }: Props) {
  const tr = useTranslator();
  return <Dialog open className="app-dialog dialog-controls" title={tr("Clear run data")}
    description={<span className="wrap-anywhere">{target.name} · {target.id}</span>}
    closable={!clearing} closeLabel={tr("Cancel")} onOpenChange={open => { if (!open && !clearing) close(); }}
    footer={<>
      <Button type="button" variant="secondary" autoFocus disabled={clearing} onClick={close}>{tr("Cancel")}</Button>
      <Button type="button" variant="danger" disabled={disabled || clearing} onClick={submit}>
        {clearing ? tr("Clearing…") : tr("Confirm cleanup")}
      </Button>
    </>}>
    <div className="dialog-body">
      <p>{tr("This permanently deletes all run data for this tool, including sessions, history and caches.")}</p>
      <p>{tr("Tool files, installed dependencies, settings and run logs will be kept.")}</p>
      <strong className="warning-text">{tr("This cannot be undone.")}</strong>
    </div>
  </Dialog>;
}
