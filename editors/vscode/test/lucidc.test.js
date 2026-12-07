// Running lucidc (src/lucidc.js), and the diagnostics of the real lucidc read as the extension
// reads them: the contract between the compiler and the extension. Needs target/release/lucidc
// (or LUCIDC=path) and Clarinet, as the suites of tests/ do.
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const {existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} = require('node:fs');
const {tmpdir} = require('node:os');
const {join, resolve} = require('node:path');
const {parse} = require('../src/diagnostics.js');
const {commandFor} = require('../src/project.js');
const {program, run, version} = require('../src/lucidc.js');

const root = resolve(__dirname, '../../..');
const compiler = resolve(root, process.env.LUCIDC ?? 'target/release/lucidc');

test('the program that lucid.path names', () => {
  assert.equal(program('lucidc', '/work'), 'lucidc');
  assert.equal(program('', undefined), 'lucidc');
  assert.equal(program('/opt/lucid/bin/lucidc', '/work'), '/opt/lucid/bin/lucidc');
  assert.equal(program('target/release/lucidc', '/work'), '/work/target/release/lucidc');
  assert.equal(program('${workspaceFolder}/target/release/lucidc', '/work'), '/work/target/release/lucidc');
});

test('the version of lucidc, and whether it has `lucidc check`', () => {
  assert.deepEqual(version('lucidc 0.14.0-dev\n'), {text: '0.14.0-dev', supported: true});
  assert.deepEqual(version('lucidc 0.14.0'), {text: '0.14.0', supported: true});
  assert.deepEqual(version('lucidc 1.0.0'), {text: '1.0.0', supported: true});
  assert.deepEqual(version('lucidc 0.13.0'), {text: '0.13.0', supported: false});
  assert.equal(version('something else 1.0.0'), undefined);
});

test('a program that cannot be started, and a run cancelled', async () => {
  const absent = await run(join(tmpdir(), 'no-such-lucidc'), ['--version'], {cwd: tmpdir()}).done;
  assert.equal(absent.missing, true);
  const slow = run('sleep', ['5'], {cwd: tmpdir()});
  slow.cancel();
  const stopped = await slow.done;
  assert.deepEqual([stopped.cancelled, stopped.missing], [true, false]);
});

test('the real lucidc: a project, a contract alone, a module alone, the formatter', async t => {
  assert.ok(existsSync(compiler), `${compiler}: build lucidc first (cargo build --release --locked), or give LUCIDC`);
  assert.equal(version((await run(compiler, ['--version'], {cwd: root}).done).stdout)?.supported, true);
  const scratch = mkdtempSync(join(tmpdir(), 'lucid-vscode-'));
  t.after(() => rmSync(scratch, {recursive: true, force: true}));
  // What the extension does on save: the command, lucidc, the diagnostics on the lines of their
  // files.
  const check = async (file, text) => {
    const command = commandFor(file, text);
    const outcome = await run(compiler, command.args, {cwd: command.cwd, input: command.input}).done;
    const lines = f => (f === '<stdin>' ? text.split('\n') : readFileSync(resolve(command.cwd, f), 'utf8').split('\n'));
    return {command, outcome, ...parse(outcome.stderr, lines)};
  };

  // A project: an error in the module that a contract imports, found by saving the module.
  const app = join(scratch, 'app');
  mkdirSync(join(app, 'types'), {recursive: true});
  writeFileSync(join(app, 'lucid.json'), JSON.stringify({contracts: [{name: 'vault', source: 'Vault.luc'}]}));
  const vault = 'import { Limit } from "./types/Shared.luc";\ncontract Vault {\n    readonly fn limit(): uint {\n        return Limit;\n    }\n}\n';
  writeFileSync(join(app, 'Vault.luc'), vault);
  const module = 'const Limit = 10u;\n';
  writeFileSync(join(app, 'types', 'Shared.luc'), module);
  let result = await check(join(app, 'types', 'Shared.luc'), module);
  assert.equal(result.command.kind, 'project');
  assert.equal(result.outcome.status, 1);
  assert.deepEqual(result.other, []);
  const [named] = result.problems;
  assert.equal(resolve(app, named.file ?? ''), join(app, 'types', 'Shared.luc'));
  assert.deepEqual([named.severity, named.code, named.range?.start], ['error', 'syntax', {line: 0, character: 6}]);
  // Fixed: no diagnostic, nothing written next to the project.
  writeFileSync(join(app, 'types', 'Shared.luc'), 'const LIMIT = 10u;\n');
  writeFileSync(join(app, 'Vault.luc'), vault.replaceAll('Limit', 'LIMIT'));
  result = await check(join(app, 'Vault.luc'), readFileSync(join(app, 'Vault.luc'), 'utf8'));
  assert.deepEqual([result.outcome.status, result.problems, result.outcome.stdout], [0, [], '']);
  assert.equal(existsSync(join(app, 'build')), false);

  // A contract alone: a warning, with its name, faded, on a line after characters outside the BMP.
  const alone = join(scratch, 'Alone.luc');
  const text = 'contract Alone {\n    readonly fn f(): uint {\n        /* 😀 */ let unused = 1u;\n        2u\n    }\n}\n';
  writeFileSync(alone, text);
  result = await check(alone, text);
  assert.equal(result.command.kind, 'file');
  assert.equal(result.outcome.status, 0);
  const [warning] = result.problems;
  assert.deepEqual([warning.severity, warning.code, warning.unnecessary], ['warning', 'unused-binding', true]);
  assert.equal(text.split('\n')[2].slice(warning.range?.start.character, warning.range?.end.character), 'unused');

  // A name that names nothing (v0.14): of the stage `names`, with the declaration close to it as
  // a related place, on its line.
  const typo = join(scratch, 'Typo.luc');
  const typed = 'contract Typo {\n    state total: uint = 0;\n    readonly fn f(): uint {\n        return totl;\n    }\n}\n';
  writeFileSync(typo, typed);
  result = await check(typo, typed);
  const [unknown] = result.problems;
  assert.deepEqual([unknown.code, unknown.message], ['names', 'unknown value `totl`; close name: state variable `total` (line 2)']);
  assert.deepEqual(unknown.related.map(r => [r.message, r.range.start]), [['the state variable `total` is declared here', {line: 1, character: 10}]]);

  // A module outside any project: its syntax only, the file being standard input.
  const loose = join(scratch, 'Loose.luc');
  const broken = 'struct Point { x: uint,, }\n';
  result = await check(loose, broken);
  assert.equal(result.command.kind, 'syntax');
  assert.deepEqual([result.problems.length, result.problems[0].file, result.problems[0].code], [1, '<stdin>', 'syntax']);

  // The formatter: a source formatted on standard output; a source that does not parse, its error.
  const formatted = await run(compiler, ['fmt', '-', '--message-format', 'json'], {cwd: scratch, input: 'contract A{const X=1;}\n'}).done;
  assert.deepEqual([formatted.status, formatted.stdout], [0, 'contract A {\n    const X = 1;\n}\n']);
  const refused = await run(compiler, ['fmt', '-', '--message-format', 'json'], {cwd: scratch, input: 'contract A{const X=;}\n'}).done;
  assert.equal(refused.status, 1);
  assert.equal(refused.stdout, '');
  assert.equal(parse(refused.stderr, () => ['contract A{const X=;}']).problems[0].origin, 'syntax');
});
