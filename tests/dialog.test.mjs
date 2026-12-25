import test from 'node:test';
import assert from 'node:assert/strict';
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { loadComponent } from './load-component.mjs';

test('decision dialogs ignore backdrop presses while informational dialogs can opt in', () => {
  let dismissal, changeOpen;
  let popupOpen = false;
  const { default: Dialog } = loadComponent('src/components/ui/dialog.tsx', {
    '@floating-ui/react': {
      useFloating: ({onOpenChange}) => {
        changeOpen = onOpenChange;
        return {refs:{floating:{current:{querySelector: () => popupOpen}}}};
      },
      useInteractions: () => ({}),
      useRole() {},
      useDismiss: (_, options) => { dismissal = options; },
      useTransitionStyles: () => ({isMounted:false}),
    },
  });
  const check = (Component, props, outsidePress, escapeKey) => {
    dismissal = undefined;
    renderToStaticMarkup(React.createElement(Component, props));
    assert.deepEqual(dismissal, {outsidePress, escapeKey});
  };
  check(Dialog, {open:true}, false, true);
  check(Dialog, {open:true, closeOnOutsidePress:true}, true, true);
  check(Dialog, {open:true, closeOnOutsidePress:true, closable:false}, false, false);

  const changes = [];
  check(Dialog, {open:true, onOpenChange: value => changes.push(value)}, false, true);
  popupOpen = true;
  changeOpen(false, undefined, 'escape-key');
  assert.deepEqual(changes, []);
  popupOpen = false;
  changeOpen(false, undefined, 'escape-key');
  assert.deepEqual(changes, [false]);

  const mocks = {
    './components/ui/dialog': Dialog,
    '@phosphor-icons/react': {WarningCircleIcon: () => null, CircleNotchIcon: () => null, CheckCircleIcon: () => null},
  };
  const {ImportDialog} = loadComponent('src/ImportDialog.tsx', mocks);
  const manifest = {name:'Example', runtime:{kind:'nodejs'}, actions:{}};
  for (const versionChange of [null, 'upgrade', 'reinstall', 'downgrade']) {
    const details = {manifest, versionChange};
    check(ImportDialog, {details, busy:false}, false, true);
    check(ImportDialog, {details, busy:true}, false, false);
  }
  const {DeleteToolDialog} = loadComponent('src/DeleteToolDialog.tsx', mocks);
  check(DeleteToolDialog, {tool:{manifest}, busy:false}, false, true);
  const {ClearToolDataDialog} = loadComponent('src/ClearToolDataDialog.tsx', mocks);
  check(ClearToolDataDialog, {target:manifest, clearing:false}, false, true);
  const {IntegrityDialog} = loadComponent('src/IntegrityDialog.tsx', mocks);
  check(IntegrityDialog, {check:{name:'Example'}}, false, false);
  check(IntegrityDialog, {check:{name:'Example', error:'Example'}}, true, true);
});
