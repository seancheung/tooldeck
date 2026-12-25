import { useContext } from 'react';
import { ArrowClockwiseIcon, WarningCircleIcon } from '@phosphor-icons/react';
import { Button } from './components/controls';
import { LocaleContext, useTranslator } from './i18n';
import { nativeMessage } from './nativeMessages';

interface Props {
  id: string;
  issue: string;
  busy: boolean;
  reimport: () => void;
}

export function ToolIssuePanel({ id, issue, busy, reimport }: Props) {
  const tr = useTranslator();
  const locale = useContext(LocaleContext);
  return <section className="min-h-0 overflow-auto rounded-lg border border-base-400 bg-base-100 p-5" aria-labelledby="tool-issue-title">
    <h2 id="tool-issue-title" className="flex items-center gap-2">
      <WarningCircleIcon className="warning-text" size={20} aria-hidden="true"/>
      {tr("Unable to load this tool")}
    </h2>
    <p className="mt-3 select-text wrap-anywhere whitespace-pre-wrap leading-relaxed">{nativeMessage(locale, issue)}</p>
    <p className="mt-2 text-sm text-content-300">{tr("Tool ID")} <code className="select-text wrap-anywhere">{id}</code></p>
    <p className="mt-4 max-w-prose leading-relaxed text-content-200">
      {tr("You can’t run this tool or install its dependencies. Reimport a compatible ZIP with the same tool ID, or delete the tool from the menu in the upper right.")}
    </p>
    <Button type="button" className="mt-4" variant="secondary" disabled={busy} onClick={reimport}>
      <ArrowClockwiseIcon size={17} aria-hidden="true"/>{tr("Reimport tool")}
    </Button>
  </section>;
}
