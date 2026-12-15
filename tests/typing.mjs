// Diagnostics suite of the type checker.
//
// typing/invalid/*.luc: one invalid program per file, one type error each. The line
// `// expected LINE:COLUMN: error: message` gives the required diagnostic, `// expected
// FILE:LINE:COLUMN: error: message` one in FILE, relative to the folder, a module whose function
// the program copies; a line `// --dep NAME=file.clar` a dependency, relative to the folder. For
// each file:
//   1. the type checker answers before Clarinet (the given Clarinet binary does not exist: if it
//      were called, the error would say that Clarinet is required) with this message, at this
//      position, and nothing else;
//   2. with the type checker silent (LUCID_TYPER=off), Clarinet refuses the program too: the
//      type checker did not invent the error.
// typing/valid/*.luc: valid programs with delicate types (undetermined, lengths, traits).
// They compile; with LUCID_ORACLE, the concordance oracle (oracle.mjs) then compares the
// inferred types with the interface given by Clarinet.
import assert from 'node:assert/strict';
import {execFile} from 'node:child_process';
import {readdirSync, readFileSync, rmSync} from 'node:fs';
import {availableParallelism} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {temporaryFolder} from './temporary.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-typing-');
const run = (args, env = {}) => new Promise(done => {
  execFile(compiler, args, {encoding: 'utf8', env: {...process.env, ...env}}, (error, stdout, stderr) => {
    done({status: error ? error.code ?? 1 : 0, stdout, stderr});
  });
});
async function pool(items, worker) {
  const queue = [...items.entries()];
  const lanes = Array.from({length: Math.min(8, availableParallelism())}, async () => {
    for (let next = queue.shift(); next; next = queue.shift()) await worker(next[1], next[0]);
  });
  await Promise.all(lanes);
}
const files = dir => readdirSync(join(here, 'typing', dir)).filter(n => n.endsWith('.luc')).sort()
  .map(n => join(here, 'typing', dir, n));
// `// --dep NAME=file.clar` at the top of a file: a dependency, relative to its folder.
const dependencies = file => readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// --dep '))
  .flatMap(l => { const [name, path] = l.slice(9).trim().split('='); return ['--dep', name + '=' + join(dirname(file), path)]; });

try {
  const invalid = files('invalid');
  assert.ok(invalid.length >= 90, 'invalid programs expected in typing/invalid');
  await pool(invalid, async file => {
    const name = file.slice(file.lastIndexOf('/') + 1);
    const expected = readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// expected '))
      .map(l => l.slice('// expected '.length));
    assert.equal(expected.length, 1, name + ': one line `// expected LINE:COLUMN: error: message`');
    // 1. The type checker, without Clarinet.
    const deps = dependencies(file);
    const typed = await run([file, '--clarinet', join(temporary, 'clarinet-absent'), ...deps]);
    assert.equal(typed.status, 1, name + ': ' + typed.stderr);
    assert.equal(typed.stdout, '', name);
    // Its error, in the file or in a module; the warnings, computed whatever the errors since
    // v0.14, follow it.
    const [, other, wanted] = expected[0].match(/^(?:([^\d][^:]*):)?(.*)$/);
    const where = other ? dirname(file) + '/' + other : file;
    const diagnostics = typed.stderr.split('\n').filter(l => / error: /.test(l) && /^\S+:\d+:\d+: error: /.test(l));
    assert.equal(diagnostics.length, 1, name + ': exactly one error expected\n' + typed.stderr);
    assert.ok(diagnostics[0].startsWith(where + ':' + wanted), `${name}\n  expected: ${where}:${wanted}\n  found:    ${diagnostics[0]}`);
    assert.doesNotMatch(typed.stderr, /Clarinet|generated contract|Lucid annotation/, name);
    // The diagnostic shows the faulty line and underlines the expression.
    const [line, column] = wanted.split(':').map(Number);
    const shown = typed.stderr.split('\n');
    assert.equal(shown[1], ` ${line} | ` + readFileSync(where, 'utf8').split('\n')[line - 1], name);
    assert.match(shown[2], new RegExp(`^ {${String(line).length + 1}} \\| {${column}}\\^+$`), name + '\n' + typed.stderr);
    // 2. Clarinet alone refuses too.
    const oracle = await run([file, '--clarinet', clarinet, ...deps], {LUCID_TYPER: 'off'});
    assert.equal(oracle.status, 1, name + ': Clarinet accepts what the type checker refuses');
    assert.match(oracle.stderr, /generated contract: |Lucid annotation: /, name + ': ' + oracle.stderr);
  });
  const valid = files('valid');
  assert.ok(valid.length >= 5, 'valid programs expected in typing/valid');
  await pool(valid, async file => {
    const built = await run([file, '--clarinet', clarinet, ...dependencies(file), '-o', join(temporary, 'valid.clar' + Math.random())]);
    assert.equal(built.status, 0, file + ': ' + built.stderr);
  });
  console.log(`typing: ${invalid.length} type checker diagnostics given before Clarinet and confirmed by Clarinet, ` +
    `${valid.length} valid programs accepted`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
