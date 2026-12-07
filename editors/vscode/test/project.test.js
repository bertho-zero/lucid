// What lucidc checks when a source is saved (src/project.js).
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const {mkdirSync, mkdtempSync, rmSync, writeFileSync} = require('node:fs');
const {tmpdir} = require('node:os');
const {join} = require('node:path');
const {commandFor, isModule, manifestOf} = require('../src/project.js');

test('a module is a file without `contract`', () => {
  assert.equal(isModule('struct Quote { price: uint }\nconst X = 1;\n'), true);
  assert.equal(isModule('contract Vault {\n}\n'), false);
  assert.equal(isModule('/// Doc.\n@allow(unwrap-panic)\ncontract Vault implements Sip010, .traits::reader {}'), false);
  // Not a declaration: a root, an asset block, a comment, a string.
  assert.equal(isModule('const X = contract.caller;\n'), true);
  assert.equal(isModule('const X = as contract { true };\n'), true);
  assert.equal(isModule('// contract Vault {\n/* contract A { /* nested */ contract B { */\nconst S = "contract C {";\n'), true);
});

test('the manifest, the file alone, or the syntax', t => {
  const root = mkdtempSync(join(tmpdir(), 'lucid-vscode-'));
  t.after(() => rmSync(root, {recursive: true, force: true}));
  const app = join(root, 'app');
  mkdirSync(join(app, 'contracts', 'types'), {recursive: true});
  mkdirSync(join(root, 'loose'));
  const manifest = join(app, 'lucid.json');
  writeFileSync(manifest, JSON.stringify({contracts: [{name: 'vault', source: 'contracts/Vault.luc'}]}));
  const vault = join(app, 'contracts', 'Vault.luc');
  const types = join(app, 'contracts', 'types', 'Types.luc');
  const other = join(app, 'contracts', 'Other.luc');
  const loose = join(root, 'loose', 'Loose.luc');
  const json = ['--message-format', 'json'];
  assert.equal(manifestOf(vault), manifest);
  assert.equal(manifestOf(loose), undefined);
  // A contract of the manifest, and a module: the project.
  const project = {kind: 'project', key: manifest, cwd: app, args: ['check', '--manifest', manifest, ...json]};
  assert.deepEqual(commandFor(vault, 'contract Vault {}'), project);
  assert.deepEqual(commandFor(types, 'struct T { a: uint }'), project);
  // A contract that the manifest does not list, and one without a manifest: the file alone.
  assert.deepEqual(commandFor(other, 'contract Other {}'), {kind: 'file', key: other, cwd: join(app, 'contracts'), args: ['check', other, ...json]});
  assert.deepEqual(commandFor(loose, 'contract Loose {}').kind, 'file');
  // A module outside any project: its syntax, through `lucidc fmt -`.
  const text = 'struct T { a: uint }';
  assert.deepEqual(commandFor(loose, text), {kind: 'syntax', key: loose, cwd: join(root, 'loose'), args: ['fmt', '-', ...json], input: text});
  // A manifest that cannot be read: the project, for lucidc to say why.
  writeFileSync(manifest, '{ not json');
  assert.equal(commandFor(other, 'contract Other {}').kind, 'project');
});
