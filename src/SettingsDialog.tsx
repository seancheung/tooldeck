import { useCallback, useEffect, useRef, useState } from 'react';
import { ArrowClockwiseIcon, BracketsCurlyIcon, BroomIcon, FolderIcon, ScrollIcon, SlidersHorizontalIcon, TerminalIcon } from '@phosphor-icons/react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { Button, Input } from './components/controls';
import Checkbox from './components/ui/checkbox';
import Dialog from './components/ui/dialog';
import Select from './components/ui/select';
import Tabs from './components/ui/tab';
import Textarea from './components/ui/textarea';
import { useConfirmation } from './components/useConfirmation';
import { formatEnvironment, parseEnvironment, type EnvironmentError } from './environment';
import { translate, useTranslator } from './i18n';
import { PathDropZone } from './PathDropZone';
import { ToolsDirectorySetting } from './ToolsDirectorySetting';
import type { Config, Detection } from './types';

type Props = {
  config: Config;
  busy: boolean;
  close: () => void;
  error: (message: string) => void;
  saved: (config: Config) => Promise<void>;
};
type Section = 'general' | 'runtimes' | 'environment' | 'logs';
type LogScope = 'app' | 'tools';

export function SettingsDialog({config, busy, close, error, saved}: Props) {
  const tr = useTranslator();
  const {confirm, confirmationDialog} = useConfirmation();
  const [section, setSection] = useState<Section>('general');
  const [draft, setDraft] = useState(config);
  const [environment, setEnvironment] = useState(() => formatEnvironment(config.environmentVariables ?? {}));
  const [problem, setProblem] = useState<EnvironmentError>();
  const editor = useRef<HTMLTextAreaElement>(null);
  const [versions, setVersions] = useState<{app: string; hostApi: string}>();
  const [found, setFound] = useState<Detection>({});
  const [saving, setSaving] = useState(false);
  const [clearing, setClearing] = useState<LogScope>();
  const [logMessage, setLogMessage] = useState('');
  const locked = saving || !!clearing || !!confirmationDialog;
  const detect = useCallback(() => {
    invoke<Detection>('detect_runtimes').then(setFound).catch(e => error(String(e)));
  }, [error]);
  useEffect(() => {
    invoke<{app: string; hostApi: string}>('get_versions').then(setVersions).catch(e => error(String(e)));
    detect();
  }, [detect, error]);

  useEffect(() => {
    if (!problem || !editor.current) return;
    const lines = editor.current.value.split('\n');
    const end = lines.slice(0, problem.line).join('\n').length;
    editor.current.focus();
    editor.current.setSelectionRange(end - lines[problem.line - 1].length, end);
  }, [problem]);

  function update(change: Partial<Config>) {
    setDraft(current => ({...current, ...change}));
  }
  async function choose(field: 'nodePath' | 'uvPath') {
    try {
      const path = await open({multiple: false, title: tr("Choose executable")});
      if (typeof path === 'string') update({[field]: path});
    } catch (e) { error(String(e)); }
  }
  async function submit() {
    const parsed = parseEnvironment(environment, navigator.userAgent.includes('Windows'));
    if ('error' in parsed) {
      setSection('environment');
      setProblem(parsed.error);
      return;
    }
    setSaving(true);
    try {
      const value = await invoke<Config>('save_config', {config: {...draft, environmentVariables: parsed.variables}});
      await saved(value);
      close();
    } catch (e) { error(String(e)); } finally { setSaving(false); }
  }
  const logLabels = {app: tr("Clear application logs"), tools: tr("Clear all tool logs")};
  async function clearLogs(scope: LogScope) {
    const message = scope === 'app' ? tr("Clear ToolDeck application logs? Tool logs will be kept.")
      : tr("Clear logs for all tools, including deleted tools? Application logs will be kept.");
    if (!await confirm(message, {title: logLabels[scope], kind: 'warning', okLabel: tr("Clear"), cancelLabel: tr("Cancel")})) return;
    setClearing(scope);
    setLogMessage('');
    try {
      const count = await invoke<number>(scope === 'app' ? 'clear_app_logs' : 'clear_run_logs');
      setLogMessage(scope === 'app' ? tr("Cleared {count} application log files", {count}) : tr("Cleared {count} tool log files", {count}));
    } catch (e) { error(String(e)); } finally { setClearing(undefined); }
  }

  const sections = [
    ['general', SlidersHorizontalIcon, tr("General")],
    ['runtimes', TerminalIcon, tr("Runtimes")],
    ['environment', BracketsCurlyIcon, tr("Environment variables")],
    ['logs', ScrollIcon, tr("Logs")],
  ] as const;
  return <>
    <Dialog open size="lg" title={tr("App settings")} className="app-dialog app-settings dialog-controls"
      closeLabel={tr("Close settings")} closable={!locked} onOpenChange={open => { if (!open && !locked) close(); }}
      footer={<>
        {versions && <div className="mr-auto flex flex-wrap gap-x-3 self-center select-text text-xs text-content-300">
          <span>ToolDeck v{versions.app}</span><span>Host API v{versions.hostApi}</span>
        </div>}
        <Button variant="secondary" disabled={locked} onClick={close}>{tr("Cancel")}</Button>
        <Button variant="primary" disabled={busy || locked} onClick={submit}>{saving ? tr("Saving…") : tr("Save")}</Button>
      </>}>
      <Tabs<Section> value={section} onChange={setSection} aria-label={tr("App settings")} className="settings-tabs"
        items={sections.map(([value, Icon, label]) => ({value, label: <><Icon size={16} aria-hidden="true"/>{label}</>}))}/>
      {/* Keep the fixed-height panel mounted so the centered dialog stays put while Motion measures the tabs. */}
      <section className="dialog-body settings-panel" role="tabpanel"
        aria-label={sections.find(([value]) => value === section)?.[2]}>
        {section === 'general' && <>
          <div className="flex items-center justify-between gap-4">
            <label className="font-medium" htmlFor="display-language">{tr("Display language")}</label>
            <Select<Config['locale']> id="display-language" menuClassName="dialog-controls" className="w-52"
              value={draft.locale} disabled={locked} onChange={locale => update({locale})}
              options={[{value: 'en', label: 'English'}, {value: 'zh-CN', label: translate('zh-CN', 'Simplified Chinese')}]}/>
          </div>
          <div className="section-divider"/>
          <ToolsDirectorySetting value={draft.toolsDir} defaultPath={config.defaultToolsDir} disabled={locked}
            onChange={toolsDir => update({toolsDir})} onError={error}/>
          <div className="section-divider"/>
          <Checkbox label={tr("Allow reinstalls and downgrades")} value={draft.allowOverwriteInstall}
            disabled={locked} aria-describedby="overwrite-install-hint" onChange={allowOverwriteInstall => update({allowOverwriteInstall})}/>
          <p className="hint" id="overwrite-install-hint">{tr("When importing a ZIP package, you can install the same or an earlier version of an existing tool.")}</p>
        </>}
        {section === 'runtimes' && <>
          <div className="mb-4 flex items-center justify-between gap-4">
            <p className="text-xs text-content-300">{tr("Leave a path blank to use the detected executable.")}</p>
            <Button variant="secondary" disabled={locked} onClick={detect}><ArrowClockwiseIcon size={16}/>{tr("Detect again")}</Button>
          </div>
          {([['nodePath', 'Node.js', found.node], ['uvPath', 'uv', found.uv]] as const).map(([key, label, detected]) =>
            <div className="field" key={key}>
              <label htmlFor={key}>{label}</label>
              <PathDropZone className="input-group" kind="file" disabled={locked} onPaths={([path]) => update({[key]: path})} onError={error}>
                <Input id={key} placeholder={detected || tr("Not detected")} title={draft[key] || detected || undefined}
                  value={draft[key]} readOnly disabled={locked}/>
                {draft[key] && <Button variant="secondary" shape="square" disabled={locked} aria-label={tr("Auto-detect")}
                  title={tr("Auto-detect")} onClick={() => update({[key]: ''})}><ArrowClockwiseIcon size={16}/></Button>}
                <Button variant="secondary" shape="square" disabled={locked} title={tr("Choose {name}", {name: label})}
                  aria-label={tr("Choose {name}", {name: label})} onClick={() => choose(key)}><FolderIcon size={18}/></Button>
              </PathDropZone>
            </div>)}
          <div className="section-divider"/>
          <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-6 gap-y-3 text-xs">
            {([['PowerShell', found.powershell], ['Bash', found.bash]] as const).map(([name, path]) =>
              <div className="contents" key={name}>
                <dt>{name}</dt><dd className="truncate select-text font-mono text-content-300" title={path || undefined}>{path || tr("Not detected")}</dd>
              </div>)}
          </dl>
        </>}
        {section === 'environment' && <div className="settings-environment">
          <label htmlFor="global-environment">{tr("Enter one NAME=value pair per line.")}</label>
          <p className="hint" id="environment-scope">{tr("Applies to installs, hooks and runs of every tool after saving. System settings stay unchanged.")}</p>
          <Textarea ref={editor} id="global-environment" spellCheck={false} autoCapitalize="off" autoCorrect="off"
            className="my-3 w-full flex-1 resize-none font-mono text-base leading-5" placeholder={'UV_CONCURRENT_DOWNLOADS=2\nUV_HTTP_TIMEOUT=300'}
            aria-describedby="environment-scope environment-storage" aria-invalid={!!problem} error={!!problem}
            aria-errormessage={problem ? 'environment-error' : undefined}
            value={environment} disabled={locked} onChange={value => { setEnvironment(value); setProblem(undefined); }}/>
          {problem && <p className="error-text" id="environment-error" role="alert">{tr(problem.message, {line: problem.line})}</p>}
          <p className="text-xs leading-5 text-content-300" id="environment-storage">{tr("Values are stored in plain text and visible to every tool. Keep passwords and keys out of this list.")}</p>
        </div>}
        {section === 'logs' && <>
          <Checkbox label={tr("Show output timestamps")} value={draft.showOutputTimestamps} disabled={locked}
            onChange={showOutputTimestamps => update({showOutputTimestamps})}/>
          {(['app', 'tools'] as const).map(scope => <div key={scope}>
            <div className="section-divider"/>
            <div className="flex items-center justify-between gap-6">
              <div>
                <h3>{scope === 'app' ? tr("Application logs") : tr("Tool logs")}</h3>
                <p className="hint">{scope === 'app' ? tr("Startup, configuration changes and task results. ToolDeck keeps the last 30 days.")
                  : tr("Output from all tools in the saved tools directory, including logs kept after deleting a tool.")}</p>
              </div>
              <Button variant="secondary" disabled={busy || locked} aria-label={logLabels[scope]} onClick={() => clearLogs(scope)}>
                <BroomIcon size={16}/>{clearing === scope ? tr("Clearing…") : tr("Clear")}
              </Button>
            </div>
          </div>)}
          {logMessage && <p role="status" className="hint">{logMessage}</p>}
        </>}
      </section>
    </Dialog>
    {confirmationDialog}
  </>;
}
