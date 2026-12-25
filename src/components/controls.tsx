// Adapters for the vendored Retuned controls and native form validation.
import { useRef, useState, type ComponentProps } from 'react';
import { XIcon } from 'lucide-react';
import RetunedButton from './ui/button';
import RetunedInput from './ui/input';
import RetunedPassword from './ui/input-password';
import RetunedTextarea from './ui/textarea';
import RetunedSelect from './ui/select';
import RetunedMultiSelect from './ui/multi-select';
import { useTranslator } from '../i18n';

export function Button(props: ComponentProps<typeof RetunedButton>) {
  return <RetunedButton variant="ghost" {...props}/>;
}

function ClearText({ onClear, multiline }: { onClear: () => void; multiline?: boolean }) {
  const tr = useTranslator();
  return <button type="button" aria-label={tr("Clear text")}
    className={`inline-flex size-5 shrink-0 items-center justify-center rounded-sm text-content-400 hover:text-content-200 focus-visible:text-content-200 ${multiline ? 'absolute top-1.5 right-3' : ''}`}
    onMouseDown={event => event.preventDefault()} onClick={onClear}>
    <XIcon className="size-3.5"/>
  </button>;
}

type InputProps = Omit<ComponentProps<typeof RetunedInput>, 'ref' | 'suffix' | 'type'> & {
  secret?: boolean; onClear?: () => void;
};

export function Input({ secret, onClear, ...props }: InputProps) {
  const tr = useTranslator();
  const ref = useRef<HTMLInputElement>(null);
  const suffix = props.value && !props.disabled && !props.readOnly && (onClear || props.onChange)
    ? <ClearText onClear={() => {
        ref.current?.focus();
        if (onClear) onClear(); else props.onChange?.('');
      }}/> : null;
  return secret
    ? <RetunedPassword {...props} ref={ref} suffix={suffix} visibilityLabel={tr("Show or hide")}/>
    : <RetunedInput {...props} ref={ref} suffix={suffix}/>;
}

export function Textarea({ onChange, onClear, ...props }: Omit<ComponentProps<typeof RetunedTextarea>, 'onChange' | 'ref'> & {
  onChange: React.ChangeEventHandler<HTMLTextAreaElement>; onClear: () => void;
}) {
  const ref = useRef<HTMLTextAreaElement>(null);
  return <div className="relative">
    <RetunedTextarea {...props} ref={ref} className="w-full min-w-0 pr-10" onNativeChange={onChange}/>
    {props.value && !props.disabled && !props.readOnly && <ClearText multiline onClear={() => {
      ref.current?.focus();
      ref.current?.setCustomValidity('');
      onClear();
    }}/>}
  </div>;
}

// Both controls use enum indices so even null and empty strings are real choices.
type SelectProps = {
  id: string; 'aria-labelledby'?: string; 'aria-describedby'?: string; value: string[]; options: { value: string; label: string }[];
  placeholder: string; required?: boolean; disabled?: boolean; multiple?: boolean;
  onChange: (value: string[]) => void;
};

export function FormSelect({ value, options, multiple, required, disabled, onChange, ...props }: SelectProps) {
  const tr = useTranslator();
  const root = useRef<HTMLDivElement>(null);
  const [invalid, setInvalid] = useState(false);
  const showError = invalid && !value.length;
  function change(next: string[]) {
    setInvalid(false);
    onChange(next);
  }
  const shared = {
    ...props, options, disabled, className: "w-full min-w-0", clearable: !required,
    clearLabel: tr("Clear selection"), emptyMessage: tr("No options"),
    'aria-required': required, 'aria-invalid': showError, error: showError,
  };
  return <div ref={root} className="relative">
    {multiple
      ? <RetunedMultiSelect {...shared} value={value} onChange={change} removeLabel={name => tr("Remove {name}", {name})}
          options={required && value.length === 1 ? options.map(o => ({...o, disabled: o.value === value[0]})) : options}/>
      : <RetunedSelect {...shared} value={value[0] ?? null} onChange={index => change([index])} onClear={() => change([])}
          onKeyDown={event => {
            if (!required && value.length && (event.key === 'Backspace' || event.key === 'Delete')) {
              event.preventDefault();
              change([]);
            }
          }}/>}
    {/* Native single selects auto-select the first option. Multiple mode lets
        the validation proxy represent no selection without a synthetic option. */}
    <select multiple aria-hidden="true" tabIndex={-1} className="sr-only" value={value} required={required} disabled={disabled}
      onChange={event => change(multiple ? Array.from(event.target.selectedOptions, o => o.value) : [event.target.value])}
      onInvalid={event => {
        event.preventDefault(); setInvalid(true); root.current?.querySelector('button')?.focus();
      }}>
      {options.map(option => <option key={option.value} value={option.value}>{option.label}</option>)}
    </select>
  </div>;
}
