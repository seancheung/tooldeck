import { invoke } from '@tauri-apps/api/core';
import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { useTranslator } from './i18n';
import { dropError, pathDropEvent, type PathDropOptions, type PathKind } from './pathDrop';

interface PathDropZoneProps extends PathDropOptions {
  className: string;
  disabled?: boolean;
  onPaths: (paths: string[]) => void;
  onError: (message: string) => void;
  children: ReactNode;
}

export function PathDropZone({kind, multiple, filters, disabled, onPaths, onError, className, children}: PathDropZoneProps) {
  const root = useRef<HTMLDivElement>(null);
  const tr = useTranslator();
  const latest = useRef({onPaths, onError, tr});
  useLayoutEffect(() => { latest.current = {onPaths, onError, tr}; });

  useLayoutEffect(() => {
    const element = root.current;
    if (!element || disabled) return;
    let revision = 0;
    let pending = Promise.resolve();
    function cancelPending() {
      revision++;
      pending = Promise.resolve();
    }
    function onPickerClick(event: MouseEvent) {
      // Browsing, clearing or removing a file takes precedence over an earlier drop.
      if ((event.target as Element).closest?.('button')) cancelPending();
    }
    function onDrop(event: Event) {
      const paths = (event as CustomEvent<string[]>).detail;
      const atDrop = revision;
      // Preserve drop order even when inspecting a network path takes longer.
      pending = pending.then(async () => {
        if (atDrop !== revision) return;
        const kinds = await invoke<(PathKind | null)[]>('dropped_path_kinds', {paths});
        if (atDrop !== revision) return;
        const error = dropError(paths, kinds, {kind, multiple, filters});
        if (error) {
          const extensions = filters?.flatMap(filter => filter.extensions).join(', ') ?? '';
          latest.current.onError(latest.current.tr(error, {extensions}));
          return;
        }
        latest.current.onPaths(paths);
      }).catch(error => { if (atDrop === revision) latest.current.onError(String(error)); });
    }
    element.addEventListener('click', onPickerClick, true);
    element.addEventListener(pathDropEvent, onDrop);
    return () => {
      cancelPending();
      element.removeEventListener('click', onPickerClick, true);
      element.removeEventListener(pathDropEvent, onDrop);
      element.removeAttribute('data-drop-active');
    };
  }, [kind, multiple, filters, disabled]);

  return <div ref={root} className={className} data-path-drop={disabled ? undefined : ''}>{children}</div>;
}
