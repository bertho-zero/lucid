// Warnings suite.
//
// warnings/*.luc: one warning per file, positive and negative cases. The lines
// `// warning LINE:COLUMN [name] message` give the required warnings, and only them: any other
// warning is a failure (negative cases). `// --dep NAME=file.clar` declares a dependency,
// relative to the warnings/ folder; the files the cases import are in warnings/shared. For
// each file:
//   1. the compilation succeeds, writes the contract, and gives on the error output exactly
//      these warnings: name, start of the message, position, source line and underline;
//   2. --deny-warnings makes them blocking: failure, nothing is written;
//   3. `@allow(…)` before `contract` silences them, and the Clarity produced is the same:
//      a warning never changes the program.
// Then: the `deny_warnings` and `allow` fields of the manifest, the errors of `@allow`, the
// absence of warnings when the type checker refuses the program, and the examples of the
// repository, which produce none.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {cpSync, existsSync, readdirSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {temporaryFolder} from './temporary.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-warnings-');
const run = (args, cwd) => spawnSync(compiler, [...args, '--clarinet', clarinet], {encoding: 'utf8', cwd});
const NAMES = ['unwrap-panic', 'sender-in-as-contract', 'all-assets-unsafe', 'unused-binding', 'unused-private',
  'allocation-id-type', 'unchecked-responses', 'unchecked-insert', 'fold-order', 'unreadable-height', 'height-domain',
  'deep-nesting', 'unused-import', 'unchecked-sender', 'unused-doc', 'doc-tag', 'doc-reference', 'doc-errors', 'xor-power', 'unused-allow'];
const dependencies = source => source.split('\n').filter(l => l.startsWith('// --dep ')).flatMap(l => {
  const [name, path] = l.slice(9).trim().split('=');
  return ['--dep', name + '=' + join(here, 'warnings', path)];
});
// The warnings of an error output: position, name, message, excerpt and underline.
function warnings(stderr, file) {
  const lines = stderr.split('\n');
  const found = [];
  lines.forEach((line, i) => {
    const m = line.startsWith(file + ':') && line.slice(file.length + 1).match(/^(\d+):(\d+): warning\[([a-z-]+)\]: (.*)$/);
    if (m) found.push({line: +m[1], column: +m[2], name: m[3], message: m[4], shown: lines[i + 1], underline: lines[i + 2]});
  });
  return found;
}

try {
  // The files the cases import, beside the copies of step 3.
  cpSync(join(here, 'warnings', 'shared'), join(temporary, 'shared'), {recursive: true});
  const files = readdirSync(join(here, 'warnings')).filter(n => n.endsWith('.luc')).sort();
  assert.deepEqual(files.map(f => f.replace(/([a-z])([A-Z])/g, '$1-$2').toLowerCase().replace('.luc', '')).sort(), [...NAMES].sort(),
    'one file per warning in warnings/');
  let total = 0;
  for (const name of files) {
    const file = join(here, 'warnings', name);
    const source = readFileSync(file, 'utf8');
    const expected = source.split('\n').filter(l => l.startsWith('// warning ')).map(l => {
      const m = l.match(/^\/\/ warning (\d+):(\d+) \[([a-z-]+)\] (.+)$/);
      assert.ok(m, name + ': invalid `// warning LINE:COLUMN [name] message` line: ' + l);
      return {line: +m[1], column: +m[2], name: m[3], message: m[4]};
    });
    assert.ok(expected.length >= 2, name + ': at least two positive cases');
    assert.match(source, /@allow\(/, name + ': one local suppression case');
    // 1. Exact warnings, successful compilation.
    const out = join(temporary, name + '.clar');
    const deps = dependencies(source);
    const built = run([file, '-o', out, ...deps]);
    assert.equal(built.status, 0, name + ': ' + built.stderr);
    const found = warnings(built.stderr, file);
    assert.deepEqual(found.map(w => `${w.line}:${w.column} [${w.name}]`), expected.map(w => `${w.line}:${w.column} [${w.name}]`), name + '\n' + built.stderr);
    found.forEach((w, i) => {
      assert.ok(w.message.startsWith(expected[i].message), `${name}\n  expected: ${expected[i].message}\n  found:    ${w.message}`);
      assert.ok(NAMES.includes(w.name), name + ': unknown name ' + w.name);
      assert.equal(w.shown, ` ${w.line} | ` + source.split('\n')[w.line - 1], name);
      assert.match(w.underline, new RegExp(`^ {${String(w.line).length + 1}} \\| {${w.column}}\\^+$`), name + '\n' + built.stderr);
    });
    // Nothing else on the error output: three lines per warning.
    assert.equal(built.stderr.trimEnd().split('\n').length, 3 * expected.length, name + '\n' + built.stderr);
    const clarity = readFileSync(out, 'utf8');
    assert.ok(clarity.length > 0, name);
    total += expected.length;
    // 2. --deny-warnings: same warnings, failure, no file written.
    const denied = join(temporary, name + '.denied.clar');
    const refused = run([file, '-o', denied, '--deny-warnings', ...deps]);
    assert.equal(refused.status, 1, name + ': --deny-warnings must fail');
    assert.equal(refused.stdout, '', name);
    assert.ok(!existsSync(denied), name + ': nothing is written when a warning is blocking');
    assert.equal(warnings(refused.stderr, file).length, expected.length, name);
    assert.match(refused.stderr, new RegExp(`\nlucidc: error: compilation refused: ${expected.length} warnings? with --deny-warnings`), name);
    // 3. @allow before `contract`: silence, even under --deny-warnings, and the same Clarity.
    const allowed = join(temporary, name);
    const silenced = [...new Set(expected.map(w => w.name))];
    assert.deepEqual(silenced, [name.replace(/([a-z])([A-Z])/g, '$1-$2').toLowerCase().replace('.luc', '')], name + ': a single warning per file');
    writeFileSync(allowed, source.replace(/^contract /m, `@allow(${silenced.join(', ')})\ncontract `));
    const quiet = run([allowed, '-o', out + '.allowed', '--deny-warnings', ...deps]);
    assert.equal(quiet.status, 0, name + ': ' + quiet.stderr);
    assert.equal(quiet.stderr, '', name);
    assert.equal(readFileSync(out + '.allowed', 'utf8'), clarity, name + ': @allow changes the Clarity produced');
  }

  // On the standard output, the contract stays alone: warnings go to the error output.
  const piped = run([join(here, 'warnings', 'UnwrapPanic.luc')]);
  assert.equal(piped.status, 0, piped.stderr);
  assert.match(piped.stdout, /^\(define-map balances/);
  assert.doesNotMatch(piped.stdout, /warning/);
  assert.match(piped.stderr, /warning\[unwrap-panic\]/);

  // Manifest: `deny_warnings` is equivalent to --deny-warnings.
  const project = join(temporary, 'project');
  const manifest = (extra, source = 'contract Vault {\n    readonly fn f(o: uint?): uint { return o!; }\n}\n') => {
    rmSync(project, {recursive: true, force: true});
    spawnSync('mkdir', ['-p', project]);
    writeFileSync(join(project, 'Vault.luc'), source);
    writeFileSync(join(project, 'lucid.json'), JSON.stringify({contracts: [{name: 'vault', source: 'Vault.luc'}], ...extra}));
    return run(['build', '--manifest', join(project, 'lucid.json')]);
  };
  const tolerant = manifest({});
  assert.equal(tolerant.status, 0, tolerant.stderr);
  assert.match(tolerant.stderr, /Vault\.luc:2:44: warning\[unwrap-panic\]/);
  assert.ok(existsSync(join(project, 'build/4.1/CURRENT')));
  const strict = manifest({deny_warnings: true});
  assert.equal(strict.status, 1, 'deny_warnings must make the build fail');
  assert.match(strict.stderr, /warning\[unwrap-panic\][^]*\nlucidc: error: compilation refused: 1 warning with --deny-warnings/);
  assert.ok(!existsSync(join(project, 'build/4.1/CURRENT')), 'no active generation after a refusal');
  const flagged = spawnSync(compiler, ['build', '--manifest', join(project, 'lucid.json'), '--deny-warnings', '--clarinet', clarinet], {encoding: 'utf8'});
  assert.equal(flagged.status, 1);
  assert.equal(manifest({deny_warnings: false}).status, 0);
  // The key is written in snake_case since 0.11: the camelCase spelling of v0.10 is refused
  // with the new one, whatever its value, at the key (v0.16), and nothing is built.
  for (const value of [true, false]) {
    const legacy = manifest({denyWarnings: value});
    assert.equal(legacy.status, 1, `denyWarnings: ${value} must be refused`);
    const key = readFileSync(join(project, 'lucid.json'), 'utf8').indexOf('"denyWarnings"');
    assert.match(legacy.stderr, new RegExp(`^\\S*lucid\\.json:1:${key + 1}: error: \`denyWarnings\` is written \`deny_warnings\` since 0\\.11\n 1 \\| .*\n   \\| {${key + 1}}\\^{14}$`, 'm'));
    assert.doesNotMatch(legacy.stderr, /unknown field|warning\[/);
    assert.ok(!existsSync(join(project, 'build')), 'nothing is built after denyWarnings is refused');
  }
  // Manifest: `allow` silences warnings in every contract, like `@allow` before each
  // `contract`; deny_warnings no longer blocks on them, and on them only.
  const spare = 'contract Vault {\n    readonly fn f(o: uint?): uint { let spare = 1; return o!; }\n}\n';
  const both = manifest({deny_warnings: true}, spare);
  assert.equal(both.status, 1);
  assert.match(both.stderr, /Vault\.luc:2:41: warning\[unused-binding\]: `spare` is never read/);
  assert.match(both.stderr, /\nlucidc: error: compilation refused: 2 warnings with --deny-warnings/);
  const spareAllowed = manifest({deny_warnings: true, allow: ['unused-binding']}, spare);
  assert.equal(spareAllowed.status, 1);
  assert.doesNotMatch(spareAllowed.stderr, /unused-binding/);
  assert.match(spareAllowed.stderr, /warning\[unwrap-panic\][^]*\nlucidc: error: compilation refused: 1 warning with --deny-warnings/);
  const quietProject = manifest({deny_warnings: true, allow: ['unused-binding', 'unwrap-panic']}, spare);
  assert.equal(quietProject.status, 0, quietProject.stderr);
  assert.equal(quietProject.stderr, '');
  assert.ok(existsSync(join(project, 'build/4.1/CURRENT')));
  // A name of the manifest that silences nothing is not reported: it is a project setting,
  // valid for contracts that do not all need it (unused-allow only applies to @allow).
  const idle = manifest({deny_warnings: true, allow: ['unused-binding', 'unwrap-panic', 'fold-order']}, spare);
  assert.equal(idle.status, 0, idle.stderr);
  assert.equal(idle.stderr, '');
  // An unknown name is an error of the manifest, at its place in it (v0.16), with the close name
  // and the list; a removed warning says why.
  for (const [wrong, close] of [['unused_binding', /; close name: unused-binding;/], ['all', /`allow`; warnings/],
    ['non-camel-case', /`allow` \(removed in 0\.11: names are written in snake_case\); warnings/]]) {
    const refused = manifest({allow: [wrong]}, spare);
    assert.equal(refused.status, 1, wrong);
    const at = readFileSync(join(project, 'lucid.json'), 'utf8').indexOf(`"${wrong}"`);
    assert.match(refused.stderr, new RegExp(`^\\S*lucid\\.json:1:${at + 1}: error: unknown warning \`${wrong}\` in \`allow\``), wrong);
    assert.match(refused.stderr, close, wrong);
    assert.match(refused.stderr, /; warnings: unwrap-panic, .*, unchecked-responses, unchecked-insert, fold-order, unreadable-height, height-domain, deep-nesting, unused-import, unchecked-sender, unused-doc, doc-tag, doc-reference, doc-errors, xor-power, unused-allow$/m, wrong);
    assert.ok(!existsSync(join(project, 'build/4.1/CURRENT')), wrong);
  }

  // Errors of @allow, and silence when the parser refuses the program.
  const cases = [
    ['@allow(unwrap_panic)\ncontract Sample { readonly fn f(): uint { return 1; } }',
      /:1:8: error: unknown warning `unwrap_panic` in `@allow\(…\)`; warnings: unwrap-panic, sender-in-as-contract, all-assets-unsafe, unused-binding, unused-private, allocation-id-type, unchecked-responses, unchecked-insert, fold-order, unreadable-height, height-domain, deep-nesting, unused-import, unchecked-sender, unused-doc, doc-tag, doc-reference, doc-errors, xor-power, unused-allow/],
    // non-camel-case no longer exists since v0.11: a name is written in snake_case, a capital is an error.
    ['@allow(non-camel-case)\ncontract Sample { readonly fn f(): uint { return 1; } }',
      /:1:8: error: unknown warning `non-camel-case` in `@allow\(…\)` \(removed in 0\.11: names are written in snake_case\); warnings: unwrap-panic, /],
    // inexact-reference is no longer a warning: a reference repeats the declared spelling.
    ['@allow(inexact-reference)\ncontract Sample { readonly fn f(): uint { return 1; } }', /unknown warning `inexact-reference`/],
    ['contract Sample { @allow(all) readonly fn f(): uint { return 1; } }', /unknown warning `all`/],
    ['contract Sample { @allow(unwrap-panic) struct Pair { a: uint, b: uint } }', /:1:19: error: `@allow\(…\)` is written before a function, a constant, a state variable, a map or a token, before a statement, before an import, or before `contract` for the whole contract/],
    ['contract Sample { readonly fn f(): uint { @allow(unwrap-panic) } }', /:1:64: error: expected a statement after `@allow\(…\)`/],
    ['contract Sample { readonly fn f(): uint { @name("x") let y = 1; return y; } }', /`@name\("…"\)` is written before a published declaration .* not before a statement/],
    ['contract Sample { @deny(unwrap-panic) readonly fn f(): uint { return 1; } }', /unknown attribute `@deny`: only `@allow\(…\)` and `@name\("…"\)` exist/],
    ['contract Sample { @allow() readonly fn f(): uint { return 1; } }', /expected a warning name/],
    // A name error of the parser: the diagnostic alone, without warning.
    ['contract Sample { readonly fn f(o: uint?, last_id: uint): uint { let unused = o!; return lastId; } }', /`lastId`: capital letter in a name/],
  ];
  cases.forEach(([text, diagnostic], i) => {
    const file = join(temporary, `case${i}.luc`);
    writeFileSync(file, text);
    const attempt = run([file]);
    assert.equal(attempt.status, 1, text);
    assert.match(attempt.stderr, diagnostic, text);
    assert.doesNotMatch(attempt.stderr, /warning\[/, text);
  });
  // A type error: the diagnostic of the type checker, then the warnings, computed whatever the
  // errors since v0.14 (step 14b-2), without the refusal of --deny-warnings.
  const typed = join(temporary, 'typed.luc');
  writeFileSync(typed, 'contract Sample { readonly fn f(o: uint?): bool { let unused = o!; return o; } }');
  for (const deny of [[], ['--deny-warnings']]) {
    const attempt = run([typed, ...deny]);
    assert.equal(attempt.status, 1, attempt.stderr);
    const firsts = attempt.stderr.split('\n').filter(l => l.startsWith(typed + ':')).map(l => l.slice(typed.length + 1));
    assert.match(firsts[0], /^1:75: error: return type: `f` is declared to return bool/, attempt.stderr);
    assert.deepEqual(firsts.slice(1).map(l => l.match(/^(\d+:\d+): warning\[([\w-]+)\]/)?.slice(1)), [['1:55', 'unused-binding'], ['1:64', 'unwrap-panic']], attempt.stderr);
    assert.doesNotMatch(attempt.stderr, /compilation refused/, attempt.stderr);
  }
  // Several names, several attributes, on the contract, on a function and on a statement;
  // a name that silences nothing is reported by unused-allow.
  const several = join(temporary, 'several.luc');
  writeFileSync(several, '@allow(unused-private)\ncontract Sample {\n    private fn idle(): uint { return 1; }\n' +
    '    @allow(unwrap-panic)\n    @allow(unused-binding, allocation-id-type)\n    readonly fn f(o: uint?, last_id: uint): uint { let x = o!; return last_id; }\n' +
    '    readonly fn g(o: uint?): uint { return o!; }\n' +
    '    readonly fn h(o: uint?): uint {\n        @allow(unwrap-panic) let y = o!;\n        return y;\n    }\n}\n');
  const mixed = run([several]);
  assert.equal(mixed.status, 0, mixed.stderr);
  assert.deepEqual(warnings(mixed.stderr, several).map(w => `${w.line}:${w.column} [${w.name}]`), ['5:28 [unused-allow]', '7:44 [unwrap-panic]']);
  // Before a constant, a state variable, a map or a token, `@allow` covers that declaration, its
  // value included, and a lint of Clarinet on it; one that silences nothing is reported.
  const declarations = join(temporary, 'declarations.luc');
  writeFileSync(declarations, 'contract Sample {\n    const SOME: uint? = some(1);\n    @allow(unwrap-panic)\n    const X = SOME!;\n    const Y = SOME!;\n' +
    '    @allow(unwrap-panic, clarinet:unused_data_var)\n    state s: uint = SOME!;\n    @allow(clarinet:unused_const)\n    const UNUSED = 1;\n' +
    '    @allow(unwrap-panic)\n    map m: Map<uint, uint>;\n    readonly fn f(): uint { return X + Y + s + (m[1] ?? 0); }\n}\n');
  const declared = run([declarations]);
  assert.equal(declared.status, 0, declared.stderr);
  assert.deepEqual(warnings(declared.stderr, declarations).map(w => `${w.line}:${w.column} [${w.name}]`), ['5:15 [unwrap-panic]', '10:12 [unused-allow]']);
  assert.deepEqual([...declared.stderr.matchAll(/^\S+:(\d+:\d+): warning\[(clarinet:\w+)\]/gm)].map(m => `${m[1]} [${m[2]}]`), ['11:9 [clarinet:unused_map]']);

  // Lints of Clarinet relayed (step 12e): warnings/clarinet/Relayed.luc gives each relayed lint
  // that Clarity 7 can trigger, at its line, and each warning once.
  const relayedFile = join(here, 'warnings', 'clarinet', 'Relayed.luc');
  const relayedSource = readFileSync(relayedFile, 'utf8');
  const relayedDeps = ['--dep', 'traits=' + join(here, 'warnings', 'clarinet', 'traits.clar')];
  const allWarnings = (stderr, file) => [...stderr.matchAll(new RegExp(`^${file.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}:(\\d+):(\\d+): warning\\[([a-z:_-]+)\\]: (.*)$`, 'gm'))]
    .map(m => `${m[1]}:${m[2]} [${m[3]}] ${m[4]}`);
  const kept = join(temporary, 'kept');
  const relayed = spawnSync(compiler, [relayedFile, ...relayedDeps, '--clarinet', clarinet, '-o', join(temporary, 'relayed.clar')],
    {encoding: 'utf8', env: {...process.env, LUCID_ORACLE: kept}});
  assert.equal(relayed.status, 0, relayed.stderr);
  const expectedRelayed = relayedSource.split('\n').filter(l => l.startsWith('// warning ')).map(l => l.slice('// warning '.length));
  assert.deepEqual(allWarnings(relayed.stderr, relayedFile), expectedRelayed, relayed.stderr);
  const relayedNames = new Set(expectedRelayed.map(w => w.match(/\[([a-z:_-]+)\]/)[1]).filter(n => n.startsWith('clarinet:')));
  assert.deepEqual([...relayedNames].sort(), ['clarinet:error_const', 'clarinet:noop', 'clarinet:unnecessary_as_max_len', 'clarinet:unnecessary_tuple',
    'clarinet:unused_const', 'clarinet:unused_data_var', 'clarinet:unused_map', 'clarinet:unused_token', 'clarinet:unused_trait']);
  assert.equal(relayed.stderr.trimEnd().split('\n').length, 3 * expectedRelayed.length, relayed.stderr);
  // Without the [linter] section of the build, Clarinet reports what Lucid reports itself or
  // what flags its own Clarity: each is configured off, not hidden by Lucid.
  const [workspace] = readdirSync(kept).filter(n => n.startsWith('run-')).map(n => join(kept, n));
  const toml = readFileSync(join(workspace, 'Clarinet.toml'), 'utf8');
  assert.match(toml, /\n\[linter\]\ninclude = \["contracts\/relayed\.clar"\]\n\n\[linter\.lints\]\npanic = false\nunused_binding = false\nunused_private_fn = false\nflatten_variadic = false\nunnecessary_public = false\ncase_binding = false\n/);
  writeFileSync(join(workspace, 'Clarinet.toml'), toml.slice(0, toml.indexOf('\n[linter]')));
  const raw = JSON.parse(spawnSync(clarinet, ['check', '--output', 'json'], {cwd: workspace, encoding: 'utf8'}).stdout);
  const rawLints = Object.entries(raw.diagnostics).filter(([f]) => f.endsWith('/relayed.clar')).flatMap(([, ds]) => ds.map(d => `${d.lint_name}: ${d.message}`));
  for (const duplicate of ['panic: `unwrap-panic` will abort', 'unused_binding: `let` binding `spare`', 'unused_binding: function parameter `r`', 'unused_private_fn: private function `hidden`',
    'unused_const: constant `SPARE` never used', 'flatten_variadic: nested `+`', 'noop: `-` with fewer than 2 operands', 'unnecessary_public: function `quiet`']) {
    assert.ok(rawLints.some(l => l.startsWith(duplicate)), `Clarinet alone reports ${duplicate}\n${rawLints.join('\n')}`);
  }
  rmSync(kept, {recursive: true, force: true});
  // Once more as usual, for the concordance oracle.
  assert.equal(run([relayedFile, ...relayedDeps, '-o', join(temporary, 'relayed.clar')]).status, 0);
  // --deny-warnings counts them; `@allow(clarinet:…)` before `contract` or a function silences them,
  // and one that silences nothing is reported.
  const relayedDenied = spawnSync(compiler, [relayedFile, ...relayedDeps, '--clarinet', clarinet, '--deny-warnings'], {encoding: 'utf8'});
  assert.equal(relayedDenied.status, 1);
  assert.match(relayedDenied.stderr, new RegExp(`\nlucidc: error: compilation refused: ${expectedRelayed.length} warnings with --deny-warnings`));
  cpSync(join(here, 'warnings', 'clarinet'), join(temporary, 'clarinet'), {recursive: true});
  const relayedAllowed = join(temporary, 'clarinet', 'RelayedAllowed.luc');
  writeFileSync(relayedAllowed, relayedSource.replace(/^contract /m, `@allow(${[...relayedNames].join(', ')})\ncontract `)
    .replace('    readonly fn plus_zero', '    @allow(clarinet:noop, clarinet:unused_map)\n    readonly fn plus_zero'));
  const quietRelayed = spawnSync(compiler, [relayedAllowed, ...relayedDeps, '--clarinet', clarinet], {encoding: 'utf8'});
  assert.equal(quietRelayed.status, 0, quietRelayed.stderr);
  assert.deepEqual(allWarnings(quietRelayed.stderr, relayedAllowed).filter(w => !/\[(unused-import|unused-private|unused-binding|unwrap-panic)\]/.test(w)),
    // The closest `@allow` silences: the one of the function replaces the one of the contract.
    ['26:146 [unused-allow] `@allow(clarinet:noop)` silences no warning where it is written: remove it. An @allow without purpose would later silence, unreviewed, a new warning',
      '40:27 [unused-allow] `@allow(clarinet:unused_map)` silences no warning where it is written: remove it. An @allow without purpose would later silence, unreviewed, a new warning'],
    quietRelayed.stderr);
  // Since 13b, a lint placed at an expression is silenced before its statement too (Placed.luc);
  // a lint on a declaration is not, and none before an import. A lint that Lucid does not relay,
  // or an unknown one, is refused, in `@allow` as in `allow`.
  for (const [text, refusal] of [
    ['contract Sample { readonly fn f(): uint { @allow(clarinet:unused_const) let x = 1; return x; } }',
      /:1:50: error: `@allow\(clarinet:unused_const\)` is written before the declaration that the lint names, or before `contract`, not before a statement: Lucid reports this lint of Clarinet at the declaration it names$/m],
    ['@allow(clarinet:noop) import { LIMIT } from "./Shared.luc";\ncontract Sample { readonly fn f(): uint { return LIMIT; } }',
      /:1:8: error: `@allow\(clarinet:noop\)` is written before a declaration of the contract, a statement or `contract`, not before an import: Lucid reports a lint of Clarinet in the code of the contract$/m],
    ['@allow(clarinet:panic)\ncontract Sample { }', /:1:8: error: the Clarinet lint `panic` in `@allow\(…\)` is not relayed by Lucid: Lucid reports `x!` as `unwrap-panic`$/m],
    ['@allow(clarinet:unused_cons)\ncontract Sample { }', /:1:8: error: unknown Clarinet lint `unused_cons` in `@allow\(…\)`; relayed lints: clarinet:at_block, clarinet:error_const, /m],
  ]) {
    const file = join(temporary, 'clarinet', 'RelayedRefused.luc');
    writeFileSync(file, text);
    const attempt = run([file]);
    assert.equal(attempt.status, 1, text);
    assert.match(attempt.stderr, refusal, text);
  }
  // Placed at the Lucid source (13b): types at their braces, a struct of one field once, a name
  // published with `@name` in Lucid, the text of a `clarity` block, a statement's `@allow`, a lint
  // in an imported constant at its import.
  const placedFile = join(here, 'warnings', 'clarinet', 'Placed.luc');
  const placed = spawnSync(compiler, [placedFile, '--clarinet', clarinet, '-o', join(temporary, 'placed.clar')], {encoding: 'utf8'});
  assert.equal(placed.status, 0, placed.stderr);
  const expectedPlaced = readFileSync(placedFile, 'utf8').split('\n').filter(l => l.startsWith('// warning ')).map(l => l.slice('// warning '.length));
  assert.deepEqual(allWarnings(placed.stderr, placedFile), expectedPlaced, placed.stderr);
  assert.equal(placed.stderr.trimEnd().split('\n').length, 3 * expectedPlaced.length, placed.stderr);
  const relayedProject = manifest({deny_warnings: true, allow: ['clarinet:unused_const']},
    'contract Vault {\n    const UNUSED = 1u;\n    readonly fn f(o: uint?): uint { return o ?? 0; }\n}\n');
  assert.equal(relayedProject.status, 0, relayedProject.stderr);
  assert.equal(relayedProject.stderr, '');
  for (const [name, refusal] of [['clarinet:flatten_variadic', /the Clarinet lint `flatten_variadic` in `allow` is not relayed by Lucid: it flags the Clarity that Lucid writes/],
    ['clarinet:unused_constant', /unknown Clarinet lint `unused_constant` in `allow`; close name: clarinet:unused_const/]]) {
    const refusedProject = manifest({allow: [name]});
    assert.equal(refusedProject.status, 1, name);
    assert.match(refusedProject.stderr, refusal, name);
  }

  // The examples of the repository produce no warning.
  const examples = spawnSync(compiler, ['build', '--manifest', join(root, 'lucid.json'), '--deny-warnings', '--clarinet', clarinet], {encoding: 'utf8'});
  assert.equal(examples.status, 0, examples.stderr);
  assert.equal(examples.stderr, '', 'examples/: no warning expected');

  console.log(`warnings: ${files.length} warnings (${NAMES.join(', ')}) · ${total} positive cases at the exact position, ` +
    `negative cases silent · --deny-warnings and deny_warnings blocking · @allow on the contract, a function, a declaration and a statement · manifest allow · ` +
    `${relayedNames.size} lints of Clarinet relayed, each warning once, ${expectedPlaced.length} placed at the Lucid source · examples without warnings`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
