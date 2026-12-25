import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { ArrowClockwiseIcon, ArrowSquareOutIcon, FolderIcon } from '@phosphor-icons/react';
import { Button, Input } from './components/controls';
import { useTranslator } from './i18n';

function directoryKey(path: string) {
  const windows = /^[a-z]:[\\/]|^\\\\/i.test(path);
  return (windows ? path.replaceAll('\\', '/').toLowerCase() : path).replace(/\/+$/, '');
}

type Props = {
  value: string;
  defaultPath: string;
  disabled: boolean;
  onChange: (path: string) => void;
  onError: (message: string) => void;
};

export function ToolsDirectorySetting({value, defaultPath, disabled, onChange, onError}: Props) {
  const tr = useTranslator();
  const isDefault = directoryKey(value) === directoryKey(defaultPath);
  async function choose() {
    try {
      const path = await open({directory: true, multiple: false, title: tr("Choose tools directory")});
      if (typeof path === 'string') onChange(directoryKey(path) === directoryKey(defaultPath) ? defaultPath : path);
    } catch (e) { onError(String(e)); }
  }
  return <>
    <h3>{tr("Tools directory")}</h3>
    <div className="input-group">
      <Input aria-label={tr("Tools directory")} aria-describedby="tools-directory-hint" value={value} readOnly disabled={disabled}/>
      <Button type="button" variant="secondary" shape="square" disabled={disabled} title={tr("Choose tools directory")}
        aria-label={tr("Choose tools directory")} onClick={choose}><FolderIcon size={20}/></Button>
    </div>
    <p className="hint" id="tools-directory-hint">{tr("Choose the folder containing the tool subfolders. Saving switches to it immediately without moving files.")}</p>
    <div className="mt-3 flex flex-wrap gap-2">
      <Button type="button" variant="secondary" disabled={disabled || isDefault} onClick={() => onChange(defaultPath)}>
        <ArrowClockwiseIcon size={16} aria-hidden="true"/>{tr("Use default location")}
      </Button>
      <Button type="button" variant="secondary" disabled={disabled || !value}
        onClick={() => invoke('open_target', {target: value}).catch(e => onError(String(e)))}>
        <ArrowSquareOutIcon size={16} aria-hidden="true"/>
        {navigator.userAgent.includes('Windows') ? tr("Open in File Explorer") : tr("Open in file manager")}
      </Button>
    </div>
  </>;
}
