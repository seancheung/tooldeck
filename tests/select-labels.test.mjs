import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { loadComponent } from './load-component.mjs';

const uiChinese = JSON.parse(fs.readFileSync('src/locales/ui.zh-CN.json', 'utf8'));
const i18n = loadComponent('src/i18n.ts', { './locales/ui.zh-CN.json': uiChinese });
const { FieldForm } = loadComponent('src/FieldForm.tsx', {
  './paramForm': loadComponent('src/paramForm.ts'), './i18n': i18n, '@tauri-apps/plugin-dialog': {}, '@phosphor-icons/react': {}
});

test('checkboxes use the manifest field name as their only label in either language', () => {
  for (const [locale, enabled] of [['en', 'Enabled'], ['zh-CN', uiChinese.Enabled]]) {
    const html = renderToStaticMarkup(React.createElement(i18n.LocaleContext.Provider, { value: locale },
      React.createElement(FieldForm, { fields: { flag: { schema: {type:'boolean'}, ui: {label:'Custom field'} } },
        values: {flag:true}, onChange() {} })));
    assert.ok(!html.includes(enabled));
    assert.equal(html.match(/<label\b/g)?.length, 1);
    assert.match(html, /<input[^>]*type="checkbox"[^>]*>[\s\S]*Custom field[\s\S]*<\/label>/);
  }
});

test('empty matches missing, null and empty strings after resolving defaults', () => {
  const fields = {
    name: { schema: { type: 'string' } },
    note: { schema: { type: 'string' }, availableWhen: { op: 'empty', key: 'name' } }
  };
  const visible = values => renderToStaticMarkup(React.createElement(FieldForm, { fields, values, onChange() {} })).includes('id="field-note"');
  assert.equal(visible({}), true);
  for (const name of [null, '']) assert.equal(visible({ name }), true);
  for (const name of [' ', 'text', 0, false]) assert.equal(visible({ name }), false);
  fields.name.schema.default = 'default';
  assert.equal(visible({}), false);
});

test('a hook patch changes values, choices and visibility together without mutating the previous form', () => {
  const {newForm, applyPatch, formFields} = loadComponent('src/paramForm.ts');
  const fields = {
    mode: {schema:{type:'boolean'}},
    file: {schema:{type:'string'}, ui:{component:'select'}, availableWhen:{op:'eq', key:'mode', value:true}},
  };
  const initial = newForm({mode:true, file:'a'});
  const choices = [{value:'b',label:'Second'}];
  assert.throws(() => applyPatch(initial, {mode:{value:false},file:{options:choices}}));
  assert.deepEqual(initial.values, {mode:true,file:'a'});
  let form = applyPatch(initial, {file:{options:choices,value:'b',visible:true}});
  const markup = () => renderToStaticMarkup(React.createElement(FieldForm, {
    fields:formFields(fields,form), values:form.values, onChange() {}
  }));
  assert.match(markup(), /selected="">Second/);
  form = applyPatch(form, {mode:{value:false}});
  assert.ok(!markup().includes('field-file'));
  form = applyPatch(form, {mode:{value:true},file:{options:[],visible:false,unset:true}});
  assert.ok(!Object.hasOwn(form.values,'file') && !markup().includes('field-file'));
});

test('select displays labels, preserves enum indices and typed selection, and falls back to values', () => {
  const html = renderToStaticMarkup(React.createElement(FieldForm, {
    fields: { mode: { schema: { enum: ['render', 'extract', 1, '1'] }, ui: {
      options: [{ value: 'render', label: 'Render page' }, { value: 1, label: 'Number one' }]
    } } }, values: { mode: 1 }, onChange() {}
  }));
  assert.match(html, /value="0">Render page<\/option>/);
  assert.match(html, /value="1">extract<\/option>/);
  assert.match(html, /value="2" selected="">Number one<\/option>/);
  assert.match(html, /value="3">1<\/option>/);
});

test('nested conditions show required fields using current values and defaults', () => {
  const fields = {
    note: { required: true, schema: { type: 'string' }, availableWhen: { op: 'and', cond: [
      { op: 'eq', key: 'mode', value: 'advanced' },
      { op: 'or', cond: [{ op: 'gte', key: 'count', value: 2 }, { op: 'null', key: 'count' }] }
    ] } },
    mode: { schema: { type: 'string', default: 'advanced' } },
    count: { schema: { type: 'integer', default: 1 } }
  };
  const visible = values => renderToStaticMarkup(React.createElement(FieldForm, { fields, values, onChange() {} })).includes('id="field-note"');
  assert.equal(visible({}), false);
  assert.equal(visible({ count: 2 }), true);
  assert.equal(visible({ count: null }), true);
  assert.equal(visible({ count: '2' }), false);
  assert.equal(visible({ mode: 'basic', count: 2 }), false);
});

test('import confirmation names the version change and shows the installed and incoming versions', () => {
  const { ImportDialog } = loadComponent('src/ImportDialog.tsx', {
    './i18n': i18n,
    './components/ui/dialog': ({ title, children, footer }) => React.createElement('div', null, title, children, footer),
  });
  const manifest = { id: 'test.tool', name: 'Example', version: '2.0.0', runtime: { kind: 'nodejs' }, actions: {} };
  for (const [previousVersion, versionChange, en, zh] of [
    [null, null, 'Import', '确认导入'],
    ['1.0.0', 'upgrade', 'Upgrade', '确认升级'],
    ['2.0.0', 'reinstall', 'Reinstall', '确认重新安装'],
    ['3.0.0', 'downgrade', 'Downgrade', '确认降级'],
  ]) {
    const details = { manifest, previousVersion, versionChange };
    for (const [locale, label] of [['en', en], ['zh-CN', zh]]) {
      const html = renderToStaticMarkup(React.createElement(i18n.LocaleContext.Provider, { value: locale },
        React.createElement(ImportDialog, { details, busy: false })));
      assert.ok(html.includes('>' + label + '</button>'));
      assert.ok(html.includes(previousVersion ? 'v' + previousVersion + ' → v2.0.0' : '<dd>v2.0.0</dd>'));
    }
  }
});

test('native diagnostics preserve argument order and literal argument text', () => {
  const catalog = JSON.parse(fs.readFileSync('src/locales/native.zh-CN.json', 'utf8'));
  const { nativeMessage } = loadComponent('src/nativeMessages.ts', { './locales/native.zh-CN.json': catalog });
  const english = 'Cannot import v1.0 over v2.0. Choose a higher version or enable “Allow reinstalls and downgrades” in App settings.';
  assert.equal(nativeMessage('en', english), english);
  assert.equal(nativeMessage('zh-CN', english), '当前版本为 v2.0，无法导入 v1.0。请选择更高版本，或在应用设置中开启“允许覆盖安装”。');
  assert.equal(nativeMessage('zh-CN', 'Entry Cancelled: details'),
    catalog['Entry {0}: {1}'].replace('{0}', 'Cancelled').replace('{1}', 'details'));
});

test('collapsible sections preserve whitespace across interleaved output and isolate runs', () => {
  const {appendOutputEvent} = loadComponent('src/outputEvents.ts');
  const part = (runId,id,text) => ({runId,type:'details',payload:{id,title:id,text}});
  const events = [part('1','a','One'), part('1','b','Other'), part('2','a','New run'), part('1','a',' '), part('1','a','two\n')].reduce(appendOutputEvent,[]);
  assert.deepEqual(events.map(e => e.payload.text), ['One two\n','Other','New run']);
});
