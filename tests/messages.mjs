// Diagnostics as JSON (step 13b): `--message-format json` writes each diagnostic as one JSON
// object per line on the error output, with its range; the human format is unchanged.
//
//   1. Every refused program of tests/*/invalid (no Clarinet: they are refused before it) is
//      compiled in both formats: the same exit status and standard output; each JSON line
//      parses, has the fields of schema 1, is valid against schemas/output.schema.json (v0.23,
//      step 23f), and its `rendered` texts, one after the other, are
//      the human output; the first line of each is rebuilt from `file`, `range.start`,
//      `severity`, `name` and `message`; each range lies in its file, its lines and columns agree
//      with its byte offsets, it is empty only at the end of the file and never starts with a
//      space, and the excerpt under the first line shows the line of its start with the range
//      underlined up to the end of that line; the error of `// expected LINE:COLUMN` starts
//      there. Each diagnostic has an `origin`, one of the stages of `lucidc`: the errors of
//      tests/typing/invalid come from the type checker, the others from the syntax, the
//      imports or the lowering; their warnings, computed whatever the errors since v0.14, come
//      after the errors. Each diagnostic has a `code` (v0.20): the name of a warning, one of the
//      codes of the errors or none for an error; and a `url` (v0.22, step 22g), the section of
//      the site that describes that code, none without a code.
//   2. The warning files (tests/warnings), with Clarinet: the same; a warning comes from `lint`,
//      or from `clarinet` for a relayed lint.
//   3. Errors without a position (`file` and `range` null), the refusal of --deny-warnings after
//      the warnings, an error in a Clarity dependency at Clarinet's range, an error of the
//      generated contract at its Lucid range (the source map), the errors of a manifest at their
//      place in it (v0.16), a project built with `lucidc build`, an unknown format, and the
//      Clarity on the standard output, identical in both formats; the origin of one diagnostic of
//      each stage (but `format`, a fault of the formatter).
//   4. The problem matcher of the continuous integration (.github/lucidc-problem-matcher.json)
//      reads every human diagnostic of the suite as its JSON says.
import assert from 'node:assert/strict';
import {execFile, spawnSync} from 'node:child_process';
import {existsSync, readdirSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {availableParallelism} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {output} from './jsonschema.mjs';
import {temporaryFolder} from './temporary.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-messages-');
const absent = join(temporary, 'clarinet-absent');
const run = (args, options = {}) => new Promise(done => {
  execFile(compiler, args, {encoding: 'utf8', ...options}, (error, stdout, stderr) => {
    done({status: error ? error.code ?? 1 : 0, stdout, stderr});
  });
});
async function pool(items, worker) {
  const queue = [...items];
  const lanes = Array.from({length: Math.min(8, availableParallelism())}, async () => {
    for (let next = queue.shift(); next; next = queue.shift()) await worker(next);
  });
  await Promise.all(lanes);
}
const dependencies = file => readFileSync(file, 'utf8').split('\n').filter(l => l.startsWith('// --dep '))
  .flatMap(l => { const [name, path] = l.slice(9).trim().split('='); return ['--dep', name + '=' + join(dirname(file), path)]; });

// Every human diagnostic of the suite, with its JSON, for the problem matcher.
const seen = [];
const counts = {diagnostics: 0, located: 0, wide: 0, suggested: 0, related: 0, coded: 0};
// The codes of the errors that have one (src/diagnostics.rs).
const codes = ['arity', 'default-fields', 'tuple-fields', 'fold-initial', 'empty-element', 'propagation-always-ok'];
// The stages of `lucidc` that a diagnostic comes from (`origin`), and how many of each the suite
// sees: `format`, a fault of the formatter, is never expected.
const stages = ['cli', 'project', 'syntax', 'imports', 'names', 'lowering', 'types', 'lint', 'clarinet', 'check', 'format'];
const origins = Object.fromEntries(stages.map(s => [s, 0]));
// The line and the column (characters) of a byte offset, as the compiler counts them.
function position(bytes, offset) {
  const before = bytes.subarray(0, offset);
  const line = before.filter(b => b === 10).length + 1;
  const start = before.lastIndexOf(10) + 1;
  return {line, column: Array.from(before.subarray(start).toString('utf8')).length + 1, offset};
}
const severity = d => d.severity === 'error' ? 'error' : `warning[${d.name}]`;
// Checks the JSON output of a run against its human output; gives the diagnostics. `base`: the
// folder of the run, for the files it names; a build prints the path of a new generation.
function compare(label, human, json, base = here) {
  assert.equal(json.status, human.status, label + ': exit status');
  const generation = out => out.replace(/\/gen-\w+\/Clarinet\.toml\n$/, '/gen-…/Clarinet.toml\n');
  assert.equal(generation(json.stdout), generation(human.stdout), label + ': standard output');
  const lines = json.stderr.split('\n').filter(l => l !== '');
  const all = lines.map(l => { try { return JSON.parse(l); } catch { assert.fail(`${label}: not JSON: ${l}`); } });
  all.forEach(d => output(d, label));
  assert.equal(all.map(d => d.rendered).join('\n') + (all.length ? '\n' : ''), human.stderr, label + ': rendered texts');
  for (const d of all) {
    counts.diagnostics++;
    assert.deepEqual(Object.keys(d), ['schema', 'type', 'severity', 'name', 'code', 'url', 'origin', 'message', 'file', 'range', 'suggestions', 'related', 'rendered'], label);
    // The section of a warning or a code, on the site: every one has its own.
    const section = d.code === null ? null : d.code.startsWith('clarinet:') ? 'warnings/#lints-of-clarinet' : d.severity === 'warning' ? `warnings/#${d.code}` : 'project/#diagnostics-as-json';
    assert.equal(d.url, section && `https://bertho-zero.github.io/lucid/docs/${section}`, `${label}: url`);
    assert.equal(d.schema, 1, label);
    assert.equal(d.type, 'diagnostic', label);
    assert.ok(d.severity === 'error' ? d.name === null : d.severity === 'warning' && typeof d.name === 'string', label);
    assert.ok(d.severity === 'warning' ? d.code === d.name : d.code === null || codes.includes(d.code), `${label}: code ${d.code}`);
    if (d.severity === 'error' && d.code !== null) counts.coded++;
    // A warning is Lucid's, or a lint of Clarinet; an error of `lint` is the refusal of
    // --deny-warnings.
    assert.ok(stages.includes(d.origin), `${label}: origin ${d.origin}`);
    if (d.severity === 'warning') assert.equal(d.origin, d.name.startsWith('clarinet:') ? 'clarinet' : 'lint', label);
    else assert.ok(d.origin !== 'lint' || d.message.startsWith('compilation refused: '), `${label}: origin of ${d.message}`);
    origins[d.origin]++;
    // A suggestion (v0.14, an error of names): the name to write in place of the range of the
    // diagnostic; a related place: a range of a file, with what is there.
    for (const s of d.suggestions) {
      assert.deepEqual(Object.keys(s), ['message', 'range', 'replacement', 'exact'], label);
      assert.deepEqual(s.range, d.range, label);
      assert.equal(s.message, `write \`${s.replacement}\``, label);
      assert.match(d.message, new RegExp(`\`${s.replacement}\``), label);
      counts.suggested++;
    }
    for (const r of d.related) {
      assert.deepEqual(Object.keys(r), ['message', 'file', 'range'], label);
      const bytes = readFileSync(resolve(base, r.file));
      assert.deepEqual(position(bytes, r.range.start.offset), r.range.start, label + ': related start');
      assert.deepEqual(position(bytes, r.range.end.offset), r.range.end, label + ': related end');
      const named = bytes.subarray(r.range.start.offset, r.range.end.offset).toString('utf8');
      assert.ok(r.message.includes(`\`${named}\``), `${label}: related ${r.message} at ${named}`);
      counts.related++;
    }
    if (d.suggestions.length || d.related.length) assert.equal(d.origin, 'names', label);
    const first = d.rendered.split('\n')[0];
    seen.push({first, d});
    if (d.file === null) {
      assert.equal(d.range, null, label);
      assert.equal(first, `lucidc: ${severity(d)}: ${d.message}`, label);
      continue;
    }
    counts.located++;
    const {start, end} = d.range;
    assert.equal(first, `${d.file}:${start.line}:${start.column}: ${severity(d)}: ${d.message}`, label);
    const bytes = readFileSync(resolve(base, d.file));
    assert.ok(start.offset <= end.offset && end.offset <= bytes.length, `${label}: range ${JSON.stringify(d.range)}`);
    assert.deepEqual(position(bytes, start.offset), start, label + ': start');
    assert.deepEqual(position(bytes, end.offset), end, label + ': end');
    const text = bytes.subarray(start.offset, end.offset).toString('utf8');
    assert.ok(text !== '' || start.offset === bytes.length, `${label}: empty range at ${first}`);
    assert.doesNotMatch(text, /^\s/, `${label}: range starting with a space at ${first}`);
    if (/\s/.test(text.trim())) counts.wide++;
    // The excerpt: the line of the start, and the range underlined up to the end of that line.
    const excerpt = d.rendered.split('\n');
    assert.equal(excerpt.length, 3, `${label}: excerpt of ${first}`);
    const source = bytes.toString('utf8').split('\n')[start.line - 1];
    assert.equal(excerpt[1], ` ${start.line} | ${source.replaceAll('\t', ' ')}`, `${label}: line of ${first}`);
    const carets = excerpt[2].match(/^ +\| ( *)(\^+)$/);
    assert.ok(carets, `${label}: carets of ${first}`);
    assert.equal(carets[1].length, start.column - 1, `${label}: carets of ${first}`);
    assert.equal(carets[2].length, Math.max(1, Array.from(text.split('\n')[0]).length), `${label}: carets of ${first}`);
  }
  return all;
}

try {
  // 1. The refused programs, before Clarinet.
  const invalid = readdirSync(here).filter(d => existsSync(join(here, d, 'invalid'))).sort()
    .flatMap(d => readdirSync(join(here, d, 'invalid')).filter(n => n.endsWith('.luc')).sort().map(n => join(here, d, 'invalid', n)));
  assert.ok(invalid.length >= 350, 'refused programs expected in tests/*/invalid');
  await pool(invalid, async file => {
    const args = [file, '--clarinet', absent, ...dependencies(file)];
    const human = await run(args);
    const json = await run([...args, '--message-format', 'json']);
    const label = file.slice(here.length + 1);
    assert.equal(human.status, 1, label);
    const all = compare(label, human, json);
    // At its position in the file, or in a module that it imports (`// expected FILE:L:C: …`).
    const expected = readFileSync(file, 'utf8').match(/^\/\/ expected (?:([^\d][^:]*):)?(\d+):(\d+): /m);
    const where = expected[1] ? resolve(dirname(file), expected[1]) : file;
    const own = all.find(d => resolve(d.file) === where);
    assert.ok(own, `${label}: no diagnostic in the file`);
    assert.deepEqual([own.range.start.line, own.range.start.column], [Number(expected[2]), Number(expected[3])], label);
    // The type errors, which Clarinet confirms, are in tests/typing/invalid; the other folders
    // hold forms that the compiler refuses before its type checker reports.
    const expectedOrigins = label.startsWith('typing/') ? ['types'] : ['syntax', 'imports', 'names', 'lowering'];
    // Their warnings, computed whatever the errors since v0.14, come after the errors.
    const errors = all.filter(d => d.severity === 'error');
    for (const d of errors) assert.ok(expectedOrigins.includes(d.origin), `${label}: origin ${d.origin}`);
    assert.deepEqual(all.slice(0, errors.length), errors, `${label}: the errors first`);
  });

  // 2. The warnings, with Clarinet.
  const warned = [...readdirSync(join(here, 'warnings')).filter(n => n.endsWith('.luc')).map(n => join(here, 'warnings', n)),
    join(here, 'warnings', 'clarinet', 'Relayed.luc'), join(here, 'warnings', 'clarinet', 'Placed.luc')];
  await pool(warned, async file => {
    const args = [file, '--clarinet', clarinet, ...dependencies(file)];
    const human = await run(args);
    const json = await run([...args, '--message-format', 'json']);
    const label = file.slice(here.length + 1);
    assert.equal(human.status, 0, label + human.stderr);
    const all = compare(label, human, json);
    assert.ok(all.length > 0 && all.every(d => d.severity === 'warning'), label);
  });
  const denied = join(here, 'warnings', 'UnwrapPanic.luc');
  const deny = ['--deny-warnings', '--clarinet', clarinet];
  const refusal = compare('--deny-warnings', await run([denied, ...deny, ...dependencies(denied)]), await run([denied, ...deny, ...dependencies(denied), '--message-format', 'json']));
  assert.equal(refusal.at(-1).file, null);
  assert.match(refusal.at(-1).message, /^compilation refused: \d+ warnings? with --deny-warnings/);
  assert.equal(refusal.at(-1).origin, 'lint');
  assert.ok(refusal.slice(0, -1).every(d => d.severity === 'warning'));
  assert.ok(origins.clarinet > 0, 'relayed lints of Clarinet, `origin` clarinet');

  // 3. Errors without a position, Clarinet's errors, a project, the standard output.
  writeFileSync(join(temporary, 'broken.clar'), '(define-read-only (f)\n  (+ u1 1))\n');
  writeFileSync(join(temporary, 'Uses.luc'), 'import broken from .broken;\ncontract Uses {\n  readonly fn g(): uint { return 1u; }\n}\n');
  writeFileSync(join(temporary, 'Block.luc'), '@abi(kebab)\ncontract Repro {\n    readonly fn is_good(a: uint): bool { return a > 0u; }\n' +
    '    readonly fn f(a: List<uint, 4>): List<bool, 4> {\n        return clarity<List<bool, 4>> { (map is_good a) };\n    }\n}\n');
  writeFileSync(join(temporary, 'Warned.luc'), 'contract Warned {\n    readonly fn f(o: uint?): uint { return o!; }\n}\n');
  writeFileSync(join(temporary, 'lucid.json'), '{"contracts": [{"name": "warned", "source": "Warned.luc"}]}');
  const options = {cwd: temporary};
  let others = 0;
  const pair = async (label, args) => {
    others++;
    return compare(label, await run(args, options), await run([...args, '--message-format', 'json'], options), temporary);
  };
  for (const [args, origin] of [[['--bogus'], 'cli'], [['Missing.luc'], 'cli'], [['build', '--manifest', 'absent.json'], 'project'],
    [['build', '--bogus'], 'cli'], [['a.luc', 'b.luc'], 'cli'], [['Block.luc', '--clarinet', absent], 'clarinet']]) {
    const all = await pair(args.join(' '), args);
    assert.equal(all.length, 1, args.join(' '));
    assert.equal(all[0].file, null, args.join(' '));
    assert.equal(all[0].origin, origin, args.join(' '));
  }
  // The errors of a manifest, at their place in it (v0.16): a key, the end of its text, the source
  // of an entry, an entry that lacks a key.
  const manifests = {
    'old.json': ['{"contracts": [], "denyWarnings": true}', '"denyWarnings"'],
    'cut.json': ['{"contracts": [', ''],
    'gone.json': ['{\n  "contracts": [\n    {"name": "gone", "source": "Gone.luc"}\n  ]\n}\n', '"Gone.luc"'],
    'entry.json': ['{"contracts": [{"name": "warned"}]}', '{"name": "warned"}'],
  };
  for (const [file, [text, underlined]] of Object.entries(manifests)) {
    writeFileSync(join(temporary, file), text);
    const all = await pair(`build --manifest ${file}`, ['build', '--manifest', file]);
    assert.deepEqual(all.map(d => [d.origin, d.file]), [['project', join(temporary, file)]], file);
    const at = underlined === '' ? text.length : text.indexOf(underlined);
    assert.deepEqual([all[0].range.start.offset, all[0].range.end.offset], [at, at + underlined.length], file);
  }
  // Read before any other argument: the error of an unknown option comes out in JSON wherever
  // the format is given; a value of --dep is not taken for the option.
  const early = await run(['--message-format', 'json', '--bogus'], options);
  assert.equal(JSON.parse(early.stderr).message, 'unknown option `--bogus`');
  const valued = await run(['Missing.luc', '--dep', '--message-format', '--message-format', 'json'], options);
  assert.equal(JSON.parse(valued.stderr).message, '--dep expects NAME=PATH');
  // An unknown format, or a missing one, is said in the human format.
  for (const [args, message] of [[['x.luc', '--message-format', 'xml'], 'unknown message format `xml`: `human` or `json`'],
    [['x.luc', '--message-format'], 'expected a value for --message-format']]) {
    const result = await run(args, options);
    assert.equal(result.status, 1);
    assert.equal(result.stderr, `lucidc: error: ${message}\n`);
  }
  const [dependency] = await pair('Clarity dependency', ['Uses.luc', '--dep', 'broken=broken.clar', '--clarinet', clarinet]);
  assert.equal(dependency.file, 'broken.clar');
  assert.equal(dependency.origin, 'clarinet');
  assert.equal(readFileSync(join(temporary, 'broken.clar'), 'utf8').slice(dependency.range.start.offset, dependency.range.end.offset), '(+ u1 1)');
  const [generated] = await pair('generated contract', ['Block.luc', '--clarinet', clarinet]);
  assert.match(generated.message, /^generated contract: /);
  assert.equal(generated.origin, 'clarinet');
  assert.deepEqual([generated.range.start.line, generated.range.start.column], [5, 41]);
  // The range of the flagged Clarity, through the source map: here the text of a `clarity` block.
  assert.equal(readFileSync(join(temporary, 'Block.luc'), 'utf8').slice(generated.range.start.offset, generated.range.end.offset), '(map is_good a)');
  const project = await pair('build', ['build', '--clarinet', clarinet]);
  assert.deepEqual(project.map(d => [d.name, d.origin, d.file]), [['unwrap-panic', 'lint', join(temporary, 'Warned.luc')]]);
  // lucidc check (v0.14) gives the diagnostics of the command that would write.
  assert.deepEqual(await pair('check', ['check', '--clarinet', clarinet]), project);
  assert.deepEqual(await pair('check Block.luc', ['check', 'Block.luc', '--clarinet', clarinet]), [generated]);
  // A refusal of each stage that reports before the type checker, the syntax, the imports, the
  // names and the lowering, without Clarinet; then `fmt --check`, whose differences and count come from
  // `check`, as the difference of a published file that `--check` compares.
  writeFileSync(join(temporary, 'Syntax.luc'), 'contract Syntax {\n    readonly fn f(): uint {\n        return 1u +;\n    }\n}\n');
  writeFileSync(join(temporary, 'Imports.luc'), 'import { Missing } from "./Nowhere.luc";\ncontract Imports {\n}\n');
  writeFileSync(join(temporary, 'Names.luc'), 'contract Names {\n    readonly fn f(): uint {\n        return nothing;\n    }\n}\n');
  writeFileSync(join(temporary, 'Lowering.luc'), 'contract Lowering {\n    readonly fn f(): uint {\n        return 1u << 130;\n    }\n}\n');
  writeFileSync(join(temporary, 'Loose.luc'), 'contract Loose{\n    readonly fn f(): uint {\n        return 1u;\n    }\n}\n');
  writeFileSync(join(temporary, 'loose.clar'), ';; another Clarity\n');
  for (const [file, origin, message] of [['Syntax.luc', 'syntax', 'expected an expression, found `;`'],
    ['Imports.luc', 'imports', 'import "./Nowhere.luc": No such file or directory (os error 2)'], ['Names.luc', 'names', 'unknown value `nothing`'],
    ['Lowering.luc', 'lowering', 'shift by 130: Clarity takes the amount modulo 128, so `1u << 130` is `1u << 2`; write an amount below 128']]) {
    const all = await pair(file, [file, '--clarinet', absent]);
    assert.deepEqual(all.map(d => [d.origin, d.message]), [[origin, message]], file);
  }
  const unformatted = await pair('fmt --check', ['fmt', '--check', 'Loose.luc', 'Syntax.luc']);
  assert.deepEqual(unformatted.map(d => [d.origin, d.file]), [['check', 'Loose.luc'], ['syntax', 'Syntax.luc'], ['check', null]]);
  const published = await pair('--check', ['Loose.luc', '-o', 'loose.clar', '--check', '--clarinet', clarinet]);
  assert.deepEqual(published.map(d => [d.origin, d.file, d.message]), [['check', 'loose.clar', 'differs from the Clarity compiled from Loose.luc']]);
  for (const stage of stages.filter(s => s !== 'format')) assert.ok(origins[stage] > 0, `no diagnostic of origin ${stage}`);
  const examples = join(root, 'examples');
  const token = await run(['Token.luc', '--clarinet', clarinet], {cwd: examples});
  const tokenJson = await run(['Token.luc', '--clarinet', clarinet, '--message-format', 'json'], {cwd: examples});
  assert.equal(token.status, 0, token.stderr);
  assert.deepEqual([tokenJson.status, tokenJson.stdout, tokenJson.stderr], [0, token.stdout, ''], 'Token.luc');
  assert.match(token.stdout, /^\(define-/);
  const tokenChecked = await run(['check', 'Token.luc', '--clarinet', clarinet, '--message-format', 'json'], {cwd: examples});
  assert.deepEqual([tokenChecked.status, tokenChecked.stdout, tokenChecked.stderr], [0, '', ''], 'check Token.luc');

  // 4. The problem matcher reads the human first lines as the JSON says.
  const [located, global] = JSON.parse(readFileSync(join(root, '.github', 'lucidc-problem-matcher.json'), 'utf8')).problemMatcher;
  const read = (matcher, line) => {
    const p = matcher.pattern[0];
    const m = line.match(new RegExp(p.regexp));
    return m && Object.fromEntries(['file', 'line', 'column', 'severity', 'code', 'message'].filter(k => p[k]).map(k => [k, m[p[k]] ?? null]));
  };
  for (const {first, d} of seen) {
    if (d.file === null) {
      assert.equal(read(located, first), null, first);
      assert.deepEqual(read(global, first), {severity: 'error', message: d.message}, first);
    } else {
      assert.deepEqual(read(located, first), {file: d.file, line: String(d.range.start.line), column: String(d.range.start.column),
        severity: d.severity, code: d.name, message: d.message}, first);
      assert.equal(read(global, first), null, first);
    }
  }
  console.log(`messages: ${invalid.length} refused programs and ${warned.length} with warnings in both formats, ${others + 2} other runs in both formats and 4 errors of the option · ` +
    `${counts.diagnostics} diagnostics as JSON, ${counts.located} with a range (${counts.wide} over more than one token), ` +
    `${counts.suggested} with a name to write and ${counts.related} with the declaration it names, ${counts.coded} errors with a code, each ` +
    `rendered as the human output · by origin: ${stages.filter(s => origins[s]).map(s => `${s} ${origins[s]}`).join(', ')} · ` +
    `problem matcher: ${seen.length} first lines read as their JSON says`);
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
