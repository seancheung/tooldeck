import test from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { loadComponent } from './load-component.mjs';

const { dropError, hitTestDrop, createDropHandler, pathDropEvent } = loadComponent('src/pathDrop.ts');
const filters = [
  { name: 'PDF', extensions: ['pdf'] },
  { name: 'Images', extensions: ['png', 'jpeg'] },
];

test('native drop positions hit the visible element in the webview at 200% display scaling', t => {
  const field = {};
  globalThis.window = { devicePixelRatio: 2 };
  globalThis.document = { elementFromPoint: (x, y) => x === 100 && y === 150 ? field : null };
  t.after(() => { delete globalThis.window; delete globalThis.document; });
  const platform = t.mock.getter(navigator, 'userAgent', () => 'Windows NT 10.0');
  assert.equal(hitTestDrop({ x: 200, y: 300 }), field);
  platform.mock.mockImplementation(() => 'Macintosh');
  assert.equal(hitTestDrop({ x: 100, y: 150 }), field);
});

test('hover follows the visible target and a release reaches only that picker or the sidebar', t => {
  const attrs = new Set(), dropped = [], imports = [];
  const zone = Object.assign(new EventTarget(), {
    setAttribute: attr => attrs.add(attr), removeAttribute: attr => attrs.delete(attr),
  });
  zone.addEventListener(pathDropEvent, event => dropped.push(event.detail));
  const input = { closest: selector => selector === '[data-path-drop]' ? zone : null };
  const sidebarButton = { closest: () => null };
  const overlay = { closest: () => null };
  let topmost = input, sidebarActive;
  globalThis.document = { elementFromPoint: () => topmost };
  t.after(() => { delete globalThis.document; });
  const handle = createDropHandler({ contains: el => el === sidebarButton },
    over => { sidebarActive = over; }, paths => imports.push(paths));
  const position = { x: 100, y: 100 }, paths = ['/fixture.zip'];
  handle({ type: 'enter', position, paths });
  assert.ok(attrs.has('data-drop-active'));
  handle({ type: 'leave' });
  assert.equal(attrs.size, 0);

  handle({ type: 'over', position });
  handle({ type: 'drop', position, paths });
  assert.equal(attrs.size, 0);
  assert.deepEqual(dropped, [paths]);
  assert.deepEqual(imports, []);

  topmost = sidebarButton;
  handle({ type: 'over', position });
  assert.equal(sidebarActive, true);
  topmost = overlay;
  handle({ type: 'drop', position, paths });
  assert.equal(sidebarActive, false);
  assert.deepEqual(imports, []);
  assert.deepEqual(dropped, [paths]);
  topmost = sidebarButton;
  handle({ type: 'drop', position, paths });
  assert.deepEqual(imports, [paths]);
});

test('file drops accept every filter group and reject an invalid batch as a whole', () => {
  const options = { kind: 'file', multiple: true, filters };
  const paths = ['C:\\Docs\\报告.PdF', '/home/me/cover.PNG'];
  assert.equal(dropError(paths, ['file', 'file'], options), undefined);
  assert.ok(dropError([...paths, '/tmp/folder.pdf/no-extension'], ['file', 'file', 'file'], options));
  assert.ok(dropError(paths, ['file', 'directory'], options));
  assert.ok(dropError(paths, ['file', null], options));
  assert.equal(dropError(['/tmp/no-extension'], ['file'], {
    ...options, filters: [...filters, { name: 'All', extensions: ['*'] }],
  }), undefined);
});

test('single pickers check the number of dropped items and their filesystem kind', () => {
  for (const kind of ['file', 'directory']) {
    assert.equal(dropError(['/tmp/report.pdf'], [kind], { kind }), undefined);
    assert.ok(dropError(['/tmp/report.pdf'], [kind === 'file' ? 'directory' : 'file'], { kind }));
    assert.ok(dropError(['/tmp/report.pdf'], [null], { kind }));
    assert.ok(dropError(['/tmp/a', '/tmp/b'], [kind, kind], { kind }));
  }
});

test('invalid drops report an error and slow drops respect picker clicks and unmounts', async () => {
  const effects = [], errors = [], changes = [];
  let finishInspection;
  const { PathDropZone } = loadComponent('src/PathDropZone.tsx', {
    react: { useRef: current => ({ current }), useLayoutEffect: effect => effects.push(effect) },
    './i18n': { useTranslator: () => key => key },
    '@tauri-apps/api/core': { invoke: (command, { paths }) => {
      assert.equal(command, 'dropped_path_kinds');
      if (paths[0] === '/slow.pdf') return new Promise(resolve => { finishInspection = resolve; });
      return Promise.resolve([paths[0] === '/folder.pdf' ? 'directory' : 'file']);
    } },
  });
  const view = PathDropZone({ kind: 'file', onPaths: paths => changes.push(paths), onError: e => errors.push(e) });
  const target = Object.assign(new EventTarget(), { removeAttribute() {} });
  view.props.ref.current = target;
  const cleanups = effects.map(effect => effect());
  const drop = paths => target.dispatchEvent(new CustomEvent(pathDropEvent, { detail: paths }));
  drop(['/folder.pdf']);
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(errors.length, 1);
  assert.deepEqual(changes, []);
  drop(['/slow.pdf']);
  await new Promise(resolve => setImmediate(resolve));
  const click = new Event('click');
  Object.defineProperty(click, 'target', {value: {closest: selector => selector === 'button' ? {} : null}});
  target.dispatchEvent(click);
  drop(['/new.pdf']);
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(changes, [['/new.pdf']]);
  finishInspection(['file']);
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(changes, [['/new.pdf']]);
  drop(['/slow.pdf']);
  await new Promise(resolve => setImmediate(resolve));
  for (const cleanup of cleanups) cleanup?.();
  finishInspection(['file']);
  await new Promise(resolve => setImmediate(resolve));
  assert.deepEqual(changes, [['/new.pdf']]);
});

function renderPicker(field, value, dialog = {}) {
  let picker, browse;
  const changes = [], commits = [];
  const { FieldForm } = loadComponent('src/FieldForm.tsx', {
    './PathDropZone': { PathDropZone: props => { picker = props; return null; } },
    './components/ui/tooltip': ({ children }) => children,
    './components/controls': {
      Input: props => React.createElement('input', props),
      Button: props => {
        if (props['aria-label'] === 'Choose path') browse = props.onClick;
        return null;
      },
    },
    '@phosphor-icons/react': {},
    '@tauri-apps/plugin-dialog': dialog,
  });
  const html = renderToStaticMarkup(React.createElement(FieldForm, {
    fields: { path: field }, values: { path: value, other: 'keep' },
    onChange: values => changes.push(values),
    onCommit: (key, values) => commits.push({ key, values }),
  }));
  return { picker, browse, html, changes, commits };
}

test('consecutive drops append just the new paths and commit once per drop before rerender', async () => {
  const { picker, changes, commits } = renderPicker({
    schema: { type: 'array', items: { type: 'string' } }, ui: { component: 'file', multiple: true, filters },
  }, ['/a']);
  await picker.onPaths(['/b', '/a', '/c', '/b']);
  await picker.onPaths(['/b', '/d']);
  const first = { other: 'keep', path: ['/a', '/b', '/c'] };
  const second = { other: 'keep', path: ['/a', '/b', '/c', '/d'] };
  assert.deepEqual(changes, [first, second]);
  assert.deepEqual(commits, [{ key: 'path', values: first }, { key: 'path', values: second }]);
});

for (const component of ['file', 'directory']) {
  for (const mode of [undefined, 'open']) {
    test(`a ${component} picker accepts a drop with ${mode ? 'explicit open mode and mustExist false' : 'default open mode'}`, async () => {
      const { picker, changes, commits } = renderPicker({
        schema: { type: 'string' }, ui: mode ? { component, mode } : { component },
        path: mode ? { kind: component, mustExist: false } : undefined,
      }, '/old');
      assert.equal(picker.kind, component);
      const path = component === 'file' ? '/input.pdf' : '/input';
      await picker.onPaths([path]);
      const expected = { other: 'keep', path };
      assert.deepEqual(changes, [expected]);
      assert.deepEqual(commits, [{ key: 'path', values: expected }]);
    });
  }

  test(`a legacy ${component} output with mustExist false omits the drop target and hint`, () => {
    const { picker, html } = renderPicker({
      schema: { type: 'string' }, ui: { component }, path: { kind: component, mustExist: false },
    }, undefined);
    assert.ok(!picker, 'Legacy output paths must not register a drop target');
    assert.doesNotMatch(html, /<input\b[^>]*\splaceholder=/);
  });
}

test('an output directory uses the system folder picker without a drop target or default hint', async () => {
  let options;
  const { picker, browse, html, changes, commits } = renderPicker({
    schema: { type: 'string' }, ui: { component: 'directory', mode: 'save' },
    path: { kind: 'directory', mustExist: false },
  }, undefined, { open: async args => { options = args; return '/output'; } });
  assert.ok(!picker, 'Output directories must not register a drop target');
  assert.doesNotMatch(html, /<input\b[^>]*\splaceholder=/);
  await browse();
  assert.equal(options.directory, true);
  assert.equal(options.multiple, false);
  const expected = { other: 'keep', path: '/output' };
  assert.deepEqual(changes, [expected]);
  assert.deepEqual(commits, [{ key: 'path', values: expected }]);
});

test('a save field offers only the native save dialog and honours cancellation', async () => {
  let options, result = null;
  const { picker, browse, html, changes, commits } = renderPicker({
    schema: { type: 'string' }, ui: { component: 'file', mode: 'save', filters },
  }, '/old.pdf', { save: async args => { options = args; return result; } });
  assert.ok(!picker, 'Save controls must not register a drop target');
  assert.doesNotMatch(html, /placeholder="Drop/);
  await browse();
  assert.equal(options.defaultPath, '/old.pdf');
  assert.deepEqual(options.filters, filters);
  assert.deepEqual(changes, []);
  assert.deepEqual(commits, []);
  result = '/chosen.pdf';
  await browse();
  const expected = { other: 'keep', path: result };
  assert.deepEqual(changes, [expected]);
  assert.deepEqual(commits, [{ key: 'path', values: expected }]);
});
