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

test('checkbox titles name the box in either language without making the text toggle it', () => {
  for (const [locale, enabled] of [['en', 'Enabled'], ['zh-CN', uiChinese.Enabled]]) {
    const html = renderToStaticMarkup(React.createElement(i18n.LocaleContext.Provider, { value: locale },
      React.createElement(FieldForm, { fields: { flag: { schema: {type:'boolean'}, ui: {label:'Custom field'} } },
        values: {flag:true}, onChange() {} })));
    assert.ok(!html.includes(enabled));
    assert.equal(html.match(/Custom field/g)?.length, 1);
    assert.match(html, /<input[^>]*type="checkbox"[^>]*aria-labelledby="title-field-flag"/);
    assert.match(html, /<\/label><span id="title-field-flag"[^>]*>Custom field<\/span>/);
  }
});

test('field titles are non-interactive and preserve names and descriptions for all inputs', () => {
  for (const component of ['text', 'number', 'textarea', 'select', 'multiple']) {
    const field = {
      schema: {type: 'string', enum: ['one']},
      ui: {label: 'Choose', description: 'Help', component: component === 'multiple' ? 'select' : component, multiple: component === 'multiple'},
    };
    const html = renderToStaticMarkup(React.createElement(FieldForm, {
      fields:{choice:field}, values:{}, onChange() {},
    }));
    assert.match(html, /<span id="title-field-choice"[^>]*>Choose<\/span>/);
    assert.doesNotMatch(html, /<label[^>]*for="field-choice"/);
    assert.match(html, /aria-labelledby="title-field-choice"/);
    assert.match(html, /aria-describedby="description-field-choice"/);
  }
});

test('availableWhen visibility agrees with host validation for typed JSON values', () => {
  const cases = JSON.parse(fs.readFileSync('tests/fixtures/available-when.json', 'utf8'));
  for (const {condition, show, hide} of cases) {
    const fields = {
      input: {schema:{}, ui:{component:'json'}},
      note: {required:true, schema:{type:'string'}, availableWhen:condition}
    };
    for (const [expected, inputs] of [[true, show], [false, hide]]) {
      for (const values of inputs) {
        const html = renderToStaticMarkup(React.createElement(FieldForm, {fields, values, onChange() {}}));
        assert.equal(html.includes('id="field-note"'), expected, JSON.stringify({condition, values}));
      }
    }
  }
});

test('multi-select conditions use defaults, cleared selections and any selection order', () => {
  const fields = {
    outputFormat: {schema:{type:'array', items:{enum:['srt','ass','vtt']}, default:[]}, ui:{component:'select', multiple:true}},
    keepPosition: {schema:{type:'boolean'}, availableWhen:{op:'or', cond:[
      {op:'empty', key:'outputFormat'}, {op:'includes', key:'outputFormat', value:'ass'}
    ]}}
  };
  const visible = values => renderToStaticMarkup(React.createElement(FieldForm, {fields, values, onChange() {}})).includes('id="field-keepPosition"');
  assert.equal(visible({}), true);
  for (const outputFormat of [[], ['ass'], ['srt','ass'], ['ass','srt'], ['vtt','ass']]) {
    assert.equal(visible({outputFormat}), true);
  }
  for (const outputFormat of [['srt'], ['vtt'], ['srt','vtt']]) assert.equal(visible({outputFormat}), false);
  fields.outputFormat.schema.default = ['srt'];
  assert.equal(visible({}), false);
  assert.equal(visible({outputFormat:[]}), true);
  fields.keepPosition.availableWhen = {op:'not', cond:fields.keepPosition.availableWhen};
  assert.equal(visible({}), true);
  assert.equal(visible({outputFormat:[]}), false);
  assert.equal(visible({outputFormat:['ass','srt']}), false);
  assert.equal(visible({outputFormat:['vtt','srt']}), true);
});

test('empty matches missing, null, empty strings and empty arrays after resolving defaults', () => {
  const fields = {
    name: { schema: { type: 'string' } },
    note: { schema: { type: 'string' }, availableWhen: { op: 'empty', key: 'name' } }
  };
  const visible = values => renderToStaticMarkup(React.createElement(FieldForm, { fields, values, onChange() {} })).includes('id="field-note"');
  assert.equal(visible({}), true);
  for (const name of [null, '', []]) assert.equal(visible({ name }), true);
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

test('select placeholders are never options and only optional selections without defaults can clear', () => {
  function render({required = false, schema = {}, values = {}} = {}) {
    const fields = {mode:{required, schema:{enum:['render','extract',0,false,null,''], ...schema},
      ui:{component:'select', placeholder:'Pick a mode', options:[{value:'render',label:'Render page'}]}}};
    return renderToStaticMarkup(React.createElement(FieldForm, {fields,values,onChange() {}}));
  }
  const empty = render();
  assert.match(empty, /Pick a mode/);
  assert.equal(empty.match(/<option\b/g).length, 6);
  assert.doesNotMatch(empty, /<option[^>]*>Pick a mode|selected=""|aria-label="Clear selection"/);
  for (const [index, item] of ['render','extract',0,false,null,''].entries()) {
    const initial = render({schema:{default:item}});
    assert.match(initial, new RegExp('value="'+index+'" selected=""'));
    assert.doesNotMatch(initial, /aria-label="Clear selection"/);
    assert.match(render({values:{mode:item}}), /aria-label="Clear selection"/);
    assert.doesNotMatch(render({required:true, values:{mode:item}}), /aria-label="Clear selection"/);
  }
  assert.doesNotMatch(render({schema:{default:'render'},values:{mode:'extract'}}), /aria-label="Clear selection"/);
  assert.match(render({required:true}), /<select[^>]*required=""/);
});

test('only an optional multi-select without a default selection can be emptied', () => {
  const render = (initial, required = false) => renderToStaticMarkup(React.createElement(FieldForm, {
    fields:{types:{required,schema:{type:'array',items:{enum:['srt','ass']},default:initial},
      ui:{component:'select',multiple:true}}}, values:{types:['srt']}, onChange() {}
  }));
  assert.match(render([]), /aria-label="Clear selection"/);
  assert.match(render([]), /aria-label="Remove srt"/);
  assert.doesNotMatch(render(['ass']), /aria-label="(Clear selection|Remove srt)"/);
  assert.doesNotMatch(render([], true), /aria-label="(Clear selection|Remove srt)"/);
});

test('editable text, password and multiline controls offer a clear action when populated', () => {
  const fields = {
    title:{required:true,schema:{type:'string'}},
    key:{secret:true,schema:{type:'string'},ui:{component:'password'}},
    notes:{schema:{type:'string'},ui:{component:'textarea'}},
    tags:{schema:{type:'array'},ui:{component:'tags'}},
    config:{schema:{type:'object'}},
  };
  const render = (values, disabled = false) => renderToStaticMarkup(React.createElement(FieldForm, {
    fields, values, disabled, onChange() {}
  }));
  const values = {title:'Hello', key:'sample', notes:'First line', tags:['a'], config:{x:1}};
  assert.equal(render(values).match(/aria-label="Clear text"/g).length, 5);
  assert.match(render(values), /type="password"/);
  assert.doesNotMatch(render(values,true), /aria-label="Clear text"/);
  assert.doesNotMatch(render({}), /aria-label="Clear text"/);
});

test('multi-select renders typed labels, tags and a required multiple control', () => {
  const fields = { formats: { required:true, schema:{type:'array',items:{enum:[1,'1','srt']}},
    ui:{component:'select',multiple:true,placeholder:'All types',description:'Choose formats',
      options:[{value:1,label:'Number one'},{value:'1',label:'String one'}]} } };
  const render = formats => renderToStaticMarkup(React.createElement(FieldForm, {
    fields, values:{formats}, onChange() {}
  }));
  const html = render([1,'srt']);
  assert.match(html, /aria-label="Remove Number one"/);
  assert.match(html, /aria-label="Remove srt"/);
  assert.match(html, /aria-describedby="description-field-formats"/);
  assert.match(html, /<select[^>]*multiple=""[^>]*required=""/);
  assert.match(html, /value="0" selected="">Number one/);
  assert.match(html, /value="1">String one/);
  assert.match(html, /value="2" selected="">srt/);
  assert.match(render([]), /All types/);
  assert.doesNotMatch(render([]), /aria-label="Remove/);
});

test('multi-select patches validate the live array, including clearing the last option', () => {
  const {newForm, applyPatch, formFields} = loadComponent('src/paramForm.ts');
  const fields = { types: {schema:{type:'array',items:{type:'string'}},ui:{component:'select',multiple:true}} };
  const options = [{value:'srt', label:'SRT'},{value:'ass',label:'ASS'}];
  const form = applyPatch(newForm({}, fields), {types:{options, value:['ass','srt']}});
  const effective = formFields(fields,form);
  assert.deepEqual(effective.types.schema.items.enum,['srt','ass']);
  assert.equal(fields.types.schema.items.enum, undefined);
  assert.throws(() => applyPatch(form, {types:{options:options.slice(1)}}));
  assert.throws(() => applyPatch(form, {types:{value:['pgs']}}));
  assert.deepEqual(applyPatch(form,{types:{options:[],value:[]}}).values.types, []);
  const single = newForm({types:['srt']});
  assert.throws(() => applyPatch(single, {types:{options}}));
  assert.doesNotThrow(() => applyPatch(single, {types:{options:[{value:['srt']}]}}));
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

const { ImportDialog, HostApiDialog, isHostApiMismatch } = loadComponent('src/ImportDialog.tsx', {
  './i18n': i18n,
  '@phosphor-icons/react': { WarningCircleIcon: () => null },
  './components/ui/dialog': ({ title, description, children, footer }) =>
    React.createElement('div', null, title, description, children, footer),
});

test('import confirmation names the version change and shows the installed and incoming versions', () => {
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
      assert.ok(!html.includes('type="checkbox"'));
      assert.ok(html.includes(previousVersion ? 'v' + previousVersion + ' → v2.0.0' : '<dd>v2.0.0</dd>'));
    }
  }
});

test('import confirmation identifies each automatic handler by action, event, entry and parameter filter', () => {
  const manifest = { id: 'test.tool', name: 'Example', version: '2.0.0', runtime: { kind: 'nodejs' }, actions: {
    extract: { name: 'Extract', onOpen:[{entry:'shared.mjs'}], onParamsChange:[
      {entry:'shared.mjs',paramKeys:['inputFile','format']}, {entry:'refresh.mjs'},
    ] },
    convert: { name: 'Convert', onReset:[{entry:'shared.mjs'}], onClose:[{entry:'close.mjs'}] },
  }};
  const render = locale => renderToStaticMarkup(React.createElement(i18n.LocaleContext.Provider, { value: locale },
    React.createElement(ImportDialog, { details:{manifest}, busy:false })));
  const html=render('en');
  for (const label of ['Automatic hooks','Extract · onOpen','Extract · onParamsChange (inputFile, format)',
    'Extract · onParamsChange (All parameters)','Convert · onReset','Convert · onClose','refresh.mjs','close.mjs']) {
    assert.ok(html.includes(label),label);
  }
  assert.equal(html.match(/shared\.mjs/g)?.length,3);
  assert.ok(render('zh-CN').includes('Extract · onParamsChange (所有参数)'));
  manifest.actions={convert:{name:'Convert'}};
  assert.ok(!render('en').includes('Automatic hooks'));
});

test('reimport offers to restore saved settings by default and explains discarding them', () => {
  const manifest = { id: 'test.tool', name: 'Example', version: '2.0.0', runtime: { kind: 'nodejs' }, actions: {} };
  const details = { manifest, previousVersion: null, versionChange: null, restoreSettings: true };
  for (const [locale, label, hint] of [['en', 'Restore previous settings', 'after a successful import'], ['zh-CN', '恢复之前的工具设置', '导入成功后删除']]) {
    const html = renderToStaticMarkup(React.createElement(i18n.LocaleContext.Provider, { value: locale },
      React.createElement(ImportDialog, { details, busy: false })));
    assert.match(html, /<input[^>]*type="checkbox"[^>]*aria-checked="true"/);
    assert.ok(html.includes(label) && html.includes(hint));
  }
});

test('an installed tool with a load error shows its ID, both Host API versions and a reimport action', () => {
  const { ToolIssuePanel } = loadComponent('src/ToolIssuePanel.tsx', {
    './i18n': i18n,
    '@phosphor-icons/react': { WarningCircleIcon: () => null, ArrowClockwiseIcon: () => null },
  });
  const issue = 'This tool requires host API >=2.0.0 <3.0.0. Current host API: 1.2.0.';
  for (const [locale, title, button] of [['en','Unable to load this tool','Reimport tool'], ['zh-CN','无法加载此工具','重新导入工具']]) {
    const html = renderToStaticMarkup(React.createElement(i18n.LocaleContext.Provider, {value:locale},
      React.createElement(ToolIssuePanel, {id:'test.tool', issue, busy:false, reimport() {}})));
    assert.ok(html.includes(title) && html.includes(button) && html.includes('test.tool'));
    assert.ok(html.includes('&gt;=2.0.0 &lt;3.0.0') && html.includes('1.2.0'));
    if (locale === 'zh-CN') assert.ok(html.includes('当前 Host API 版本'));
  }
});

test('incompatible imports show both Host API versions without an import action', () => {
  const details = {kind:'incompatibleHostApi', name:'Example',version:'2.3.4',required:'>=1.3.0 <2.0.0',current:'1.2.0'};
  assert.equal(isHostApiMismatch(details), true);
  assert.equal(isHostApiMismatch('Invalid ZIP entry path'), false);
  for (const [locale, title, label] of [['en','Incompatible Host API version','OK'], ['zh-CN','Host API 版本不兼容','知道了']]) {
    const html = renderToStaticMarkup(React.createElement(i18n.LocaleContext.Provider, {value:locale},
      React.createElement(HostApiDialog, {details, close() {}})));
    assert.ok(html.includes(title) && html.includes('Example') && html.includes('v2.3.4'));
    assert.ok(html.includes('&gt;=1.3.0 &lt;2.0.0') && html.includes('1.2.0'));
    assert.equal(html.match(/<button\b/g)?.length,1);
    assert.ok(html.includes('>'+label+'</button>'));
  }
});

test('tools directory shows the default action before Open and disables it when the default is selected', () => {
  const { ToolsDirectorySetting } = loadComponent('src/ToolsDirectorySetting.tsx', {
    './i18n': i18n, '@tauri-apps/api/core': {}, '@tauri-apps/plugin-dialog': {},
    '@phosphor-icons/react': { ArrowClockwiseIcon: () => null, ArrowSquareOutIcon: () => null, FolderIcon: () => null },
  });
  const defaultPath = 'C:\\AppData\\ToolDeck\\tools';
  const render = (value, disabled = false) => renderToStaticMarkup(React.createElement(i18n.LocaleContext.Provider, {value:'zh-CN'},
    React.createElement(ToolsDirectorySetting, { value, defaultPath, disabled, onChange() {}, onError() {} })));
  const buttons = html => html.match(/<button\b[^>]*>[\s\S]*?<\/button>/g);
  const html = render('D:\\MyTools');
  assert.ok(html.includes('工具目录') && html.includes('D:\\MyTools') && html.includes('不会移动已有文件'));
  const actions = buttons(html);
  assert.equal(actions.length, 3);
  assert.match(actions[1], /使用默认位置/);
  assert.match(actions[2], /在(资源管理器|文件管理器)中打开/);
  assert.doesNotMatch(actions[1], /\sdisabled=/);
  for (const path of [defaultPath, 'c:/AppData/ToolDeck/tools/']) {
    const defaults = buttons(render(path));
    assert.match(defaults[1], /\sdisabled=/);
    assert.doesNotMatch(defaults[2], /\sdisabled=/);
  }
  assert.ok(buttons(render('D:\\MyTools', true)).every(button => /\sdisabled=/.test(button)));
});

test('run data cleanup names the selected tool, warns about data loss and prevents repeat confirmation', () => {
  const { ClearToolDataDialog } = loadComponent('src/ClearToolDataDialog.tsx', {
    './i18n': i18n,
    './components/ui/dialog': ({title, description, children, footer, closable}) =>
      React.createElement('div', {'data-closable':closable}, title, description, children, footer),
  });
  const render = (locale, props = {}) => renderToStaticMarkup(React.createElement(i18n.LocaleContext.Provider, {value:locale},
    React.createElement(ClearToolDataDialog, {target:{name:'Demo', id:'org.demo'}, clearing:false, disabled:false, ...props})));
  for (const [locale, labels] of [
    ['zh-CN', ['清理运行数据', '会话、历史记录和缓存', '工具文件、依赖环境、工具设置和运行日志将保留', '无法撤销', '取消', '确认清理']],
    ['en', ['Clear run data', 'sessions, history and caches', 'settings and run logs will be kept', 'cannot be undone', 'Cancel', 'Confirm cleanup']],
  ]) {
    const html = render(locale);
    for (const text of ['Demo', 'org.demo', ...labels]) assert.ok(html.includes(text), text);
    assert.equal(html.match(/<button\b/g)?.length, 2);
    assert.doesNotMatch(html, /<button[^>]*\sdisabled=/);
    assert.equal(render(locale, {disabled:true}).match(/<button[^>]*\sdisabled=/g)?.length, 1);
  }
  const busy = render('zh-CN', {clearing:true});
  assert.ok(busy.includes('清理中…') && busy.includes('data-closable="false"'));
  assert.equal(busy.match(/<button[^>]*\sdisabled=/g)?.length, 2);
});

test('manual integrity results separate added files from failed checks and offer only dismissal', () => {
  const { IntegrityDialog } = loadComponent('src/IntegrityDialog.tsx', {
    './i18n': i18n,
    '@phosphor-icons/react': { CheckCircleIcon: () => null, WarningCircleIcon: () => null, CircleNotchIcon: () => null },
    './components/ui/dialog': ({title, description, children, footer}) =>
      React.createElement('div', null, title, description, children, footer),
  });
  const render = (locale, data) => renderToStaticMarkup(React.createElement(i18n.LocaleContext.Provider, {value:locale},
    React.createElement(IntegrityDialog, {check:{name:'Demo', ...data}, close() {}})));
  const report = {total:5, modified:[], missing:[], unreadable:[], added:['extra.json']};
  assert.match(render('en', {}), /Checking imported files/);
  assert.match(render('en', {error:'No record'}), /No record/);
  const clean = render('en', {report});
  assert.ok(clean.includes('All 5 imported files match.') && clean.includes('extra.json'));
  const html = render('zh-CN', {report:{...report, modified:['src/a.py'], missing:['b.txt'], unreadable:['c.js']}});
  for (const part of ['完整性检查','其中 3 个未通过校验','已修改','缺失','无法读取','新增文件','src/a.py','b.txt','c.js','extra.json']) {
    assert.ok(html.includes(part), part);
  }
  assert.equal(html.match(/<button\b/g)?.length, 1);
  assert.ok(html.includes('知道了'));
});

test('native diagnostics preserve argument order and literal argument text', () => {
  const catalog = JSON.parse(fs.readFileSync('src/locales/native.zh-CN.json', 'utf8'));
  const { nativeMessage } = loadComponent('src/nativeMessages.ts', { './locales/native.zh-CN.json': catalog });
  assert.match(nativeMessage('zh-CN', 'Invalid availableWhen on codec: not requires a single condition object in cond. Use ne for inequality.'),
    /codec.*单个条件对象.*使用 ne/);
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
