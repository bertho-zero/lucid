// Type aliases (v0.12, step 12e): `type Memo = Buff<34>?;` names a type, which each use expands.
//   aliases/valid/Aliases.luc uses aliases everywhere a type stands (parameters, results,
//     constants, state, maps, tokens, interfaces, `let`, decoding, `clarity<T>`, a trait
//     reference), declared in the contract and imported from a file; aliases/valid/Expanded.luc
//     is the same contract written without them. Both compile with --deny-warnings, Clarinet
//     validates them, and their Clarity is the same, byte for byte: an alias emits nothing.
//   aliases/invalid/*.luc: one refused program per file. The line `// expected LINE:COLUMN:
//     error: message` gives the diagnostic: the compiler answers before Clarinet (the given
//     binary does not exist), with this diagnostic only, at this position.
// `// --dep NAME=file.clar` at the top of a file: a dependency, relative to its folder.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync, readdirSync, readFileSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = mkdtempSync(join(tmpdir(), 'lucid-aliases-'));
const dependencies = file => readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// --dep '))
  .flatMap(l => { const [name, path] = l.slice(9).trim().split('='); return ['--dep', name + '=' + join(dirname(file), path)]; });
const files = dir => readdirSync(join(here, 'aliases', dir)).filter(n => n.endsWith('.luc')).sort()
  .map(n => join(here, 'aliases', dir, n));

try {
  // 1. With and without aliases: the same Clarity.
  const compile = name => {
    const file = join(here, 'aliases', 'valid', name);
    const result = spawnSync(compiler, [file, '--clarinet', clarinet, '--deny-warnings', ...dependencies(file)], {encoding: 'utf8'});
    assert.equal(result.status, 0, name + ': ' + result.stderr);
    assert.equal(result.stderr, '', name);
    return result.stdout;
  };
  const aliased = compile('Aliases.luc');
  const expanded = compile('Expanded.luc');
  assert.equal(aliased, expanded, 'an alias changes the Clarity produced');
  for (const alias of ['Memo', 'Units', 'Amount', 'Uri', 'Owner', 'Entry', 'Entries', 'Feed', 'Ledger', 'Payments', 'Payment', 'Receipt']) {
    assert.doesNotMatch(aliased, new RegExp(`\\b${alias}\\b`), `${alias}: a type name is never emitted`);
  }
  assert.match(aliased, /\(define-public \(read \(feed <Reader>\) \(id uint\)\)/);
  assert.ok(aliased.includes('(define-non-fungible-token badge { owner: principal, memo: (optional (buff 34)) })'));

  // 2. Refusals, before Clarinet.
  const invalid = files('invalid');
  assert.ok(invalid.length >= 15, 'refusals expected in aliases/invalid');
  for (const file of invalid) {
    const name = file.slice(file.lastIndexOf('/') + 1);
    const expected = readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// expected ')).map(l => l.slice('// expected '.length));
    assert.equal(expected.length, 1, name + ': one line `// expected LINE:COLUMN: error: message`');
    const result = spawnSync(compiler, [file, '--clarinet', join(temporary, 'clarinet-absent'), ...dependencies(file)], {encoding: 'utf8'});
    assert.equal(result.status, 1, name + ': ' + result.stderr);
    assert.equal(result.stdout, '', name);
    // Its error; the warnings, computed whatever the errors since v0.14, follow it.
    const diagnostics = result.stderr.split('\n').filter(l => l.startsWith(file + ':')).map(l => l.slice(file.length + 1)).filter(l => /^\d+:\d+: error: /.test(l));
    assert.equal(diagnostics.length, 1, name + ': exactly one error expected\n' + result.stderr);
    assert.ok(diagnostics[0].startsWith(expected[0]), `${name}\n  expected: ${expected[0]}\n  found:    ${diagnostics[0]}`);
    assert.doesNotMatch(result.stderr, /clarinet-absent|generated contract|Lucid annotation/, name);
  }
  console.log(`aliases: a contract with type aliases and the same contract without them give the same Clarity, ` +
    `validated by Clarinet · ${invalid.length} refusals at the exact position (aliases/invalid)`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
