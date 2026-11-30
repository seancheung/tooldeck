import type { DragDropEvent } from '@tauri-apps/api/webview';
import type { Field, Json } from './types';

export type PathKind = 'file' | 'directory';
export interface PathDropOptions {
  kind: PathKind;
  multiple?: boolean;
  filters?: NonNullable<Field['ui']>['filters'];
}

export const pathDropEvent = 'tooldeck:path-drop';

export function hitTestDrop(position: { x: number; y: number }) {
  // WebView2 reports physical pixels. Wry passes through view coordinates on GTK and Cocoa.
  const scale = navigator.userAgent.includes('Windows') ? window.devicePixelRatio : 1;
  return document.elementFromPoint(position.x / scale, position.y / scale);
}

export function createDropHandler(sidebar: HTMLElement | null, hoverSidebar: (over: boolean) => void, dropOnSidebar: (paths: string[]) => void) {
  let highlighted: HTMLElement | null = null;
  return (event: DragDropEvent) => {
    const hit = event.type === 'leave' ? null : hitTestDrop(event.position);
    const zone = hit?.closest<HTMLElement>('[data-path-drop]') ?? null;
    const hovering = event.type === 'enter' || event.type === 'over';
    const next = hovering ? zone : null;
    if (highlighted !== next) {
      highlighted?.removeAttribute('data-drop-active');
      next?.setAttribute('data-drop-active', '');
      highlighted = next;
    }
    const overSidebar = !!hit && !zone && !!sidebar?.contains(hit);
    hoverSidebar(hovering && overSidebar);
    if (event.type === 'drop') {
      if (zone) zone.dispatchEvent(new CustomEvent(pathDropEvent, {detail: event.paths}));
      else if (overSidebar) dropOnSidebar(event.paths);
    }
  };
}

export function dropError(paths: string[], kinds: (PathKind | null)[], {kind, multiple, filters}: PathDropOptions) {
  if (!multiple && paths.length !== 1) {
    return kind === 'directory' ? 'Drop one folder at a time.' : 'Drop one file at a time.';
  }
  if (!paths.length || kinds.length !== paths.length || kinds.includes(null)) return 'A dropped item is unavailable.';
  if (kinds.some(item => item !== kind)) return kind === 'directory' ? 'This field accepts folders only.' : 'This field accepts files only.';

  const extensions = filters?.flatMap(filter => filter.extensions.map(ext => ext.toLowerCase()));
  if (kind === 'file' && extensions?.length && !extensions.includes('*') &&
      paths.some(path => !extensions.some(ext => path.toLowerCase().endsWith(`.${ext}`)))) {
    return 'Accepted file extensions are {extensions}.';
  }
}

export function mergeFilePaths(value: Json | undefined, paths: string[]): string[] {
  return [...new Set([...(Array.isArray(value) ? value as string[] : []), ...paths])];
}
