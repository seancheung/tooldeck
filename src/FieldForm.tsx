import InputNumber from './components/ui/input-number';
import Tooltip from './components/ui/tooltip';
import Checkbox from './components/ui/checkbox';
import { Button, Input, Textarea, FormSelect } from './components/controls';
import { equal } from './paramForm';
import { PathDropZone } from './PathDropZone';
import { mergeFilePaths } from './pathDrop';
import { useTranslator } from './i18n';
import { FolderOpenIcon, XIcon } from '@phosphor-icons/react';
import { open, save } from '@tauri-apps/plugin-dialog';
import { useLayoutEffect, useRef, useState } from 'react';
import type { Condition, Field, Json } from './types';

export function defaults(fields: Record<string, Field> = {}) {
  return Object.fromEntries(Object.entries(fields).filter(([, f]) => f.schema.default !== undefined).map(([k, f]) => [k, f.schema.default])) as Record<string, Json>;
}
function contains(items: Json | undefined, value: Json | undefined): boolean {
  return Array.isArray(items) && items.some(item => equal(item, value));
}
function matches(condition: Condition, fields: Record<string, Field>, values: Record<string, Json>): boolean {
  switch (condition.op) {
    case 'not': return !matches(condition.cond, fields, values);
    case 'and': return condition.cond.every(child => matches(child, fields, values));
    case 'or': return condition.cond.some(child => matches(child, fields, values));
  }
  const actual: Json | undefined = Object.hasOwn(values, condition.key) ? values[condition.key] : fields[condition.key]?.schema.default;
  switch (condition.op) {
    case 'null': return actual == null;
    case 'notNull': return actual != null;
    case 'empty':
    case 'notEmpty': {
      const empty = actual == null || actual === '' || (Array.isArray(actual) && actual.length === 0);
      return condition.op === 'empty' ? empty : !empty;
    }
    case 'eq': return equal(actual, condition.value);
    case 'ne': return !equal(actual, condition.value);
    case 'in': return contains(condition.value, actual);
    case 'notIn': return !contains(condition.value, actual);
    case 'includes': return contains(actual, condition.value);
    case 'notIncludes': return !contains(actual, condition.value);
    case 'includesAny': return condition.value.some(item => contains(actual, item));
    case 'includesAll': return Array.isArray(actual) && condition.value.every(item => contains(actual, item));
    case 'gt': return typeof actual === 'number' && actual > condition.value;
    case 'gte': return typeof actual === 'number' && actual >= condition.value;
    case 'lt': return typeof actual === 'number' && actual < condition.value;
    case 'lte': return typeof actual === 'number' && actual <= condition.value;
  }
}

export function FieldForm({ fields = {}, values, onChange, onCommit, disabled = false }: { fields?: Record<string, Field>; values: Record<string, Json>; onChange: (v: Record<string, Json>) => void; onCommit?: (key: string, values: Record<string, Json>) => void; disabled?: boolean }) {
  const latestValues = useRef(values);
  latestValues.current = values;
  function snapshot(key: string, value: Json | undefined) {
    const next = { ...latestValues.current };
    if (value === undefined) delete next[key]; else next[key] = value;
    return next;
  }
  function setValue(key: string, value: Json | undefined) {
    const next = snapshot(key, value);
    latestValues.current = next;
    onChange(next);
  }
  return <div className="fields">{Object.entries(fields).filter(([, field]) => field.visible !== false && (!field.availableWhen || matches(field.availableWhen, fields, values))).map(([key, field]) => <FieldInput key={JSON.stringify([key, field.revision])} name={key} field={field} value={values[key]} disabled={disabled} set={value => setValue(key, value)} commit={value => onCommit?.(key, snapshot(key, value))} />)}</div>;
}
function FieldInput({ name, field, value, set, commit, disabled }: { name: string; field: Field; value: Json|undefined; set: (v: Json|undefined) => void; commit: (v: Json|undefined) => void; disabled: boolean }) {
  const tr = useTranslator();
  const [raw, setRaw] = useState<string>();
  const [error, setError] = useState('');
  const schema = field.schema;
  const component = field.ui?.component || (schema.enum ? 'select' : schema.type === 'boolean' ? 'checkbox' : ['number', 'integer'].includes(schema.type) ? 'number' : ['array', 'object'].includes(schema.type) ? 'json' : 'text');
  const pathPicker = component === 'file' || component === 'directory';
  const multiple = component === 'file' && field.ui?.multiple === true;
  const mode = field.ui?.mode ?? 'open';
  const saveFile = component === 'file' && !multiple && mode === 'save';
  const acceptsDrop = pathPicker && mode === 'open';
  const filters = component === 'file' ? field.ui?.filters : undefined;
  const label = field.ui?.label || name;
  const id = `field-${name}`;
  const description = field.ui?.description?.trim();
  const descriptionId = description ? `description-${id}` : undefined;
  // Keep the accessible name without a label's implicit click on the control.
  const titleId = `title-${id}`;
  const controlProps = {id, 'aria-labelledby': titleId, 'aria-describedby': descriptionId};
  const committed = useRef(value);
  useLayoutEffect(() => { if (pathPicker) committed.current = value; }, [pathPicker, value]);
  function commitValue(next: Json | undefined) {
    if (equal(committed.current, next)) return;
    committed.current = next;
    commit(next);
  }
  function choose(next: Json | undefined) {
    set(next);
    commitValue(next);
  }
  function choosePaths(paths: string[]) {
    if (multiple) {
      choose(mergeFilePaths(committed.current, paths));
    } else {
      const [path] = paths;
      const extension = filters?.[0]?.extensions[0];
      const filename = path.split(/[\\/]/).pop() || '';
      choose(saveFile && extension && extension !== '*' && !filename.includes('.') ? `${path}.${extension}` : path);
    }
    setError('');
  }
  async function browse() {
    try {
      const picked = saveFile ? await save({ title: label, defaultPath: typeof value === 'string' ? value : undefined, filters }) : await open({ title: label, directory: component === 'directory', multiple, filters });
      if (picked) choosePaths(Array.isArray(picked) ? picked : [picked]);
    } catch (e) { setError(String(e)); }
  }
  const textProps = {
    ...controlProps, placeholder: field.ui?.placeholder ?? (acceptsDrop ? tr(component === 'directory' ? 'Drop a folder here' : 'Drop a file here') : undefined), required: field.required,
    minLength: schema.minLength, maxLength: schema.maxLength, value: value === undefined ? '' : String(value),
    disabled, readOnly: pathPicker, autoComplete: 'off', onBlur: () => commitValue(value),
  };
  function renderSelect() {
    const multi = field.ui?.multiple;
    const choices: Json[] = (multi ? schema.items?.enum : schema.enum) ?? [];
    const options = choices.map((option, index) => ({
      value: String(index),
      label: field.ui?.options?.find(item => equal(item.value, option))?.label ?? String(option),
    }));
    const hasDefault = multi ? Array.isArray(schema.default) && schema.default.length > 0
      : choices.some(option => equal(option, schema.default));
    const current = value === undefined ? schema.default : value;
    const selected = multi ? (Array.isArray(current) ? current : []) : current === undefined ? [] : [current];
    const indices = selected.map(item => choices.findIndex(option => equal(option, item))).filter(i => i >= 0).map(String);
    return <FormSelect {...controlProps} multiple={multi} required={field.required || hasDefault}
      disabled={disabled} options={options} placeholder={field.ui?.placeholder || tr("Select…")}
      value={indices} onChange={next => {
        const items = next.map(index => choices[Number(index)]);
        choose(multi ? items : items[0]);
      }}/>;
  }
  function editTextarea(input: HTMLTextAreaElement) {
    const text = input.value;
    setRaw(text);
    try {
      set(schema.type === 'string' ? text : text.trim() ? JSON.parse(text) : undefined);
      setError('');
      input.setCustomValidity('');
    } catch {
      const message = tr("Enter valid JSON");
      setError(message);
      input.setCustomValidity(message);
    }
  }
  const fieldLabel = <span id={titleId} className="field-title">{label}{field.required && <span className="required" aria-hidden="true"> *</span>}</span>;
  const contents = <>
    {component !== 'checkbox' && fieldLabel}
    {component === 'checkbox' ? <div className="flex items-center gap-2 text-sm">
          <Checkbox {...controlProps} value={value === true} disabled={disabled} onChange={choose}/>
          {fieldLabel}
        </div>
      : component === 'select' ? renderSelect()
      : multiple ? <div className="file-selection">
          <div className="input-group w-full">
            <Input {...controlProps} readOnly disabled={disabled}
              placeholder={field.ui?.placeholder ?? tr(acceptsDrop ? "Drop files here" : "No files selected")}
              value={Array.isArray(value) && value.length > 0 ? tr("{count} files selected", {count: value.length}) : ''}/>
            <Tooltip content={tr("Choose files")}>
              <Button type="button" variant="secondary" shape="square" aria-label={tr("Choose files")} disabled={disabled} onClick={browse}>
                <FolderOpenIcon size={21} aria-hidden="true"/>
              </Button>
            </Tooltip>
          </div>
        </div>
      : component === 'number' ? <InputNumber
          {...controlProps} className="w-full" placeholder={field.ui?.placeholder} required={field.required}
          value={typeof value === 'number' ? value : null} integer={schema.type === 'integer'}
          min={schema.minimum} max={schema.maximum} disabled={disabled}
          clearable onClear={() => choose(undefined)} onChange={choose}
        />
      : ['textarea', 'json', 'tags'].includes(component) || schema.type === 'object' || schema.type === 'array' ? <Textarea
          {...controlProps} error={!!error} aria-invalid={!!error} placeholder={field.ui?.placeholder}
          disabled={disabled} required={field.required} rows={4}
          value={raw ?? (typeof value === 'string' ? value : value === undefined ? '' : JSON.stringify(value, null, 2))}
          onChange={e => editTextarea(e.currentTarget)} onBlur={e => { if (e.target.validity.valid) commitValue(value); }}
          onClear={() => { setRaw(''); setError(''); choose(schema.type === 'string' ? '' : undefined); }}/>
      : <div className="input-group">
          <Input {...textProps} secret={field.secret} onChange={set} onClear={pathPicker ? undefined : () => choose('')}/>
          {pathPicker && !field.required && !!value && <Button type="button" variant="secondary" shape="square" disabled={disabled} aria-label={tr("Clear")} onClick={()=>choose(undefined)}><XIcon size={16}/></Button>}
          {pathPicker && <Tooltip content={tr("Choose {name}", {name:label})}><Button variant="secondary" shape="square" aria-label={tr("Choose {name}", {name:label})} type="button" onClick={browse} disabled={disabled}><FolderOpenIcon size={21} /></Button></Tooltip>}
        </div>}
    {description && <p id={descriptionId} className="hint">{description}</p>}
    {multiple && Array.isArray(value) && value.length > 0 && (
      <div className="file-selection mt-2">
        {value.map((path, index) => <div className="selected-file" key={String(path)}><Tooltip content={String(path)} className="break-all"><span tabIndex={0}>{String(path)}</span></Tooltip><Tooltip content={tr("Remove file")}><Button type="button" className="file-remove" aria-label={tr("Remove {name}", {name:String(path)})} disabled={disabled} onClick={() => choose(value.filter((_, i) => i !== index))}><XIcon size={16} aria-hidden="true"/></Button></Tooltip></div>)}
      </div>
    )}
    {error && <p className="error-text" role="alert">{error}</p>}
  </>;
  return acceptsDrop
    ? <PathDropZone className="field" kind={component} multiple={multiple} filters={filters} disabled={disabled}
        onPaths={choosePaths} onError={setError}>{contents}</PathDropZone>
    : <div className="field">{contents}</div>;
}
