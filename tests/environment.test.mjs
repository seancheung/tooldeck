import test from 'node:test';
import assert from 'node:assert/strict';
import { loadComponent } from './load-component.mjs';

const { parseEnvironment, formatEnvironment } = loadComponent('src/environment.ts');

test('settings preserve literal environment values including equals, spaces, Unicode and empty values', () => {
  const text = 'UV_CONCURRENT_DOWNLOADS=2\r\n\r\nMY_PATH=D:\\软件 目录\r\nURL=https://a.test/?k=1&v=2\r\nLITERAL= $HOME \r\nEMPTY=';
  const expected = {UV_CONCURRENT_DOWNLOADS:'2', MY_PATH:'D:\\软件 目录', URL:'https://a.test/?k=1&v=2', LITERAL:' $HOME ', EMPTY:''};
  assert.deepEqual(parseEnvironment(text, true), {variables:expected});
  assert.deepEqual(parseEnvironment(formatEnvironment(expected), false), {variables:expected});
  assert.deepEqual(parseEnvironment('  \n\n', true), {variables:{}});
  assert.deepEqual(Object.keys(parseEnvironment('__proto__=a', false).variables), ['__proto__']);
});

test('settings identify malformed, reserved and duplicate names without exposing values in diagnostics', () => {
  for (const name of ['NO_EQUALS','1BAD=', 'A B=', '=','TOOLDECK_PARAM_ID=', 'tooldeck_setup=', 'VALID=\0', 'A=']) {
    const {error} = parseEnvironment('A=1\n\n' + name + 'secret', false);
    assert.equal(error.line, 3);
    assert.ok(!error.message.includes('secret'));
  }
  assert.equal(parseEnvironment('Path=a\nPATH=b', true).error.line, 2);
  assert.deepEqual(parseEnvironment('Path=a\nPATH=b', false).variables, {Path:'a', PATH:'b'});
});
