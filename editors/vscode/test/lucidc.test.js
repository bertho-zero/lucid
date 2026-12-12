// Finding lucidc (src/lucidc.js), and the real `lucidc lsp` spoken to as the client of the
// extension speaks to it (vscode-jsonrpc, which vscode-languageclient uses): the contract between
// the compiler and the extension. Needs target/release/lucidc (or LUCIDC=path).
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const {spawn} = require('node:child_process');
const {chmodSync, copyFileSync, existsSync, mkdtempSync, realpathSync, rmSync, writeFileSync} = require('node:fs');
const {tmpdir} = require('node:os');
const {join, resolve} = require('node:path');
const {pathToFileURL} = require('node:url');
const rpc = require('vscode-jsonrpc/node');
const {ask, choose, program, version} = require('../src/lucidc.js');

const root = resolve(__dirname, '../../..');
const compiler = resolve(root, process.env.LUCIDC ?? 'target/release/lucidc');

test('the program that lucid.path names', () => {
  assert.equal(program('lucidc', '/work'), 'lucidc');
  assert.equal(program('', undefined), 'lucidc');
  assert.equal(program('/opt/lucid/bin/lucidc', '/work'), '/opt/lucid/bin/lucidc');
  assert.equal(program('target/release/lucidc', '/work'), '/work/target/release/lucidc');
  assert.equal(program('${workspaceFolder}/target/release/lucidc', '/work'), '/work/target/release/lucidc');
});

test('the version of lucidc, and whether it has `lucidc lsp`', () => {
  assert.deepEqual(version('lucidc 0.14.0-dev\n'), {text: '0.14.0-dev', supported: true});
  assert.deepEqual(version('lucidc 0.14.0'), {text: '0.14.0', supported: true});
  assert.deepEqual(version('lucidc 1.0.0'), {text: '1.0.0', supported: true});
  assert.deepEqual(version('lucidc 0.13.0'), {text: '0.13.0', supported: false});
  assert.equal(version('something else 1.0.0'), undefined);
});

test('a program that cannot be started, and one that can', async () => {
  assert.equal((await ask(join(tmpdir(), 'no-such-lucidc'), tmpdir())).missing, true);
  assert.ok(existsSync(compiler), `${compiler}: build lucidc first (cargo build --release --locked), or give LUCIDC`);
  const found = await ask(compiler, tmpdir());
  assert.equal(found.missing, false);
  assert.equal(version(found.stdout)?.supported, true);
});

// Which lucidc runs: `lucid.path` when it is set, else the one that the extension holds when it
// answers, else that of the PATH. `lucidc` of the PATH is not run: it answers as a stub.
test('which lucidc runs: the setting, the one held by the extension, the PATH', async t => {
  assert.ok(existsSync(compiler), `${compiler}: build lucidc first (cargo build --release --locked), or give LUCIDC`);
  const scratch = realpathSync(mkdtempSync(join(tmpdir(), 'lucid-choose-')));
  t.after(() => rmSync(scratch, {recursive: true, force: true}));
  const file = (/** @type {string} */ name, /** @type {string} */ text, /** @type {number} */ mode) => {
    const path = join(scratch, name);
    writeFileSync(path, text);
    chmodSync(path, mode);
    return path;
  };
  const held = join(scratch, 'held');
  copyFileSync(compiler, held);
  chmodSync(held, 0o755);
  /** @type {string[]} */
  let asked = [];
  /** @param {string} name @param {string} cwd */
  const asker = (name, cwd) => {
    asked.push(name);
    return name === 'lucidc' ? Promise.resolve({stdout: 'lucidc 0.14.0\n', missing: false, reason: ''}) : ask(name, cwd);
  };
  const run = async (/** @type {string} */ setting, /** @type {string | undefined} */ bundled) => {
    asked = [];
    const choice = await choose({setting, folder: scratch, bundled, cwd: scratch}, asker);
    return {origin: choice.origin, program: choice.program, asked, skipped: choice.skipped?.reason};
  };

  // The setting, when set, whatever the extension holds; it alone is asked, found or not.
  assert.deepEqual(await run('/opt/lucid/lucidc', held), {origin: 'setting', program: '/opt/lucid/lucidc', asked: ['/opt/lucid/lucidc'], skipped: undefined});
  assert.deepEqual(await run('lucidc', held), {origin: 'setting', program: 'lucidc', asked: ['lucidc'], skipped: undefined});
  assert.deepEqual(await run('./held', undefined), {origin: 'setting', program: held, asked: [held], skipped: undefined});
  // Unset, or blank: the one held, when it answers its version.
  assert.deepEqual(await run('', held), {origin: 'bundled', program: held, asked: [held], skipped: undefined});
  assert.deepEqual(await run('  ', held), {origin: 'bundled', program: held, asked: [held], skipped: undefined});
  // The universal package holds none: the PATH, nothing said.
  assert.deepEqual(await run('', join(scratch, 'bin', 'lucidc')), {origin: 'path', program: 'lucidc', asked: ['lucidc'], skipped: undefined});
  assert.deepEqual(await run('', undefined), {origin: 'path', program: 'lucidc', asked: ['lucidc'], skipped: undefined});
  // Held but not executable, failing, or not lucidc: the PATH, and why.
  const unexecutable = file('unexecutable', '#!/bin/sh\necho lucidc 0.22.0\n', 0o644);
  assert.deepEqual(await run('', unexecutable), {origin: 'path', program: 'lucidc', asked: [unexecutable, 'lucidc'], skipped: 'EACCES'});
  const failing = file('failing', '#!/bin/sh\nexit 1\n', 0o755);
  assert.deepEqual((await run('', failing)).skipped, 'exit status 1');
  const other = file('other', '#!/bin/sh\necho something else\n', 0o755);
  assert.deepEqual((await run('', other)).skipped, 'no version printed');
  const foreign = file('foreign', '\x7fELF\x02\x01\x01', 0o755);
  assert.deepEqual((await run('', foreign)).origin, 'path');
  // A program that cannot be spawned at all makes execFile throw, as macOS does for a binary of
  // another format (ENOEXEC): an answer still, not an exception.
  assert.deepEqual(await ask('not\0a program', scratch), {stdout: '', missing: false, reason: 'ERR_INVALID_ARG_VALUE'});
});

test('the real lucidc lsp: a diagnostic while typing, formatting, and the end of the server', async t => {
  assert.ok(existsSync(compiler), `${compiler}: build lucidc first (cargo build --release --locked), or give LUCIDC`);
  const scratch = realpathSync(mkdtempSync(join(tmpdir(), 'lucid-vscode-')));
  t.after(() => rmSync(scratch, {recursive: true, force: true}));
  const server = spawn(compiler, ['lsp'], {cwd: scratch, stdio: ['pipe', 'pipe', 'inherit']});
  const exited = new Promise(done => server.on('exit', code => done(code)));
  t.after(() => server.kill());
  const connection = rpc.createMessageConnection(new rpc.StreamMessageReader(server.stdout), new rpc.StreamMessageWriter(server.stdin));
  /** @type {Map<string, any[]>} */
  const published = new Map();
  /** @type {(() => void)[]} */
  const waiting = [];
  connection.onNotification('textDocument/publishDiagnostics', params => {
    published.set(params.uri, params.diagnostics);
    waiting.splice(0).forEach(wake => wake());
  });
  connection.listen();
  const until = async (/** @type {() => boolean} */ ready) => {
    while (!ready()) await new Promise(wake => waiting.push(wake));
  };
  const init = await connection.sendRequest('initialize', {processId: null, rootUri: pathToFileURL(scratch).href, capabilities: {}, initializationOptions: {clarinetOnSave: false}});
  assert.equal(init.serverInfo.name, 'lucidc');
  assert.equal(init.capabilities.documentFormattingProvider, true);
  assert.deepEqual([init.capabilities.hoverProvider, init.capabilities.definitionProvider, init.capabilities.documentSymbolProvider], [true, true, true]);
  assert.deepEqual(init.capabilities.completionProvider, {triggerCharacters: ['.']});
  assert.equal(init.capabilities.semanticTokensProvider.full, true);
  assert.equal(init.capabilities.inlayHintProvider, true);
  connection.sendNotification('initialized', {});

  // A contract alone, not saved: an unknown name, of the stage `names`, with the declaration
  // close to it; a warning with its name, its link and faded.
  const file = join(scratch, 'Typo.luc');
  const uri = pathToFileURL(file).href;
  const text = 'contract Typo {\n    state total: uint = 0;\n    readonly fn f(): uint {\n        let unused = 1;\n        return totl;\n    }\n}\n';
  connection.sendNotification('textDocument/didOpen', {textDocument: {uri, languageId: 'lucid', version: 1, text}});
  await until(() => (published.get(uri) ?? []).length > 0);
  const [error] = published.get(uri) ?? [];
  assert.deepEqual([error.code, error.source, error.message], ['names', 'lucidc', 'unknown value `totl`; close name: state variable `total` (line 2)']);
  assert.deepEqual(error.range, {start: {line: 4, character: 15}, end: {line: 4, character: 19}});
  assert.deepEqual(error.relatedInformation.map((/** @type {any} */ r) => [r.message, r.location.range.start]), [['the state variable `total` is declared here', {line: 1, character: 10}]]);
  // Fixed: the warning only.
  const fixed = text.replace('totl', 'total');
  connection.sendNotification('textDocument/didChange', {textDocument: {uri, version: 2}, contentChanges: [{text: fixed}]});
  await until(() => (published.get(uri) ?? []).every(d => d.severity === 2) && (published.get(uri) ?? []).length === 1);
  const [warning] = published.get(uri) ?? [];
  assert.deepEqual([warning.code, warning.tags], ['unused-binding', [1]]);
  assert.match(warning.codeDescription.href, /docs\/warnings\.md#unused-binding$/);

  // Formatting, in the server.
  const loose = 'contract Typo{const X=1;}\n';
  connection.sendNotification('textDocument/didChange', {textDocument: {uri, version: 3}, contentChanges: [{text: loose}]});
  const edits = await connection.sendRequest('textDocument/formatting', {textDocument: {uri}, options: {tabSize: 4, insertSpaces: true}});
  assert.deepEqual(edits, [{range: {start: {line: 0, character: 0}, end: {line: 1, character: 0}}, newText: 'contract Typo {\n    const X = 1;\n}\n'}]);

  // The end: the server exits by itself.
  await connection.sendRequest('shutdown');
  connection.sendNotification('exit');
  assert.equal(await exited, 0);
  connection.dispose();
});
