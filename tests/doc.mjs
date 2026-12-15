// `lucidc doc` (v0.21, step 21b): the reference of the contracts of a project, in Markdown and as
// JSON. On the manifest of the repository and on the Esbee project: every public and read-only
// function of the published Clarity is in the reference, and every error constant in the
// catalogue with its value; the Markdown has a heading per function and a row per error of the
// JSON; nothing is written on the error output. `-o`, `--contract`, a contract compiled alone with
// its `--dep`, the error codes of a converted contract, a project that does not compile, and a
// module of functions (v0.23, step 23i), its functions not in the reference of its importers.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {readFileSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {temporaryFolder} from './temporary.mjs';
import {output, outputs} from './jsonschema.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const temporary = temporaryFolder('lucid-doc-');
const run = (args, cwd = root) => spawnSync(compiler, ['doc', ...args], {cwd, encoding: 'utf8'});
const reference = (args, cwd) => {
  const done = run([...args, '--message-format', 'json'], cwd);
  assert.equal(done.status, 0, done.stderr);
  assert.equal(done.stderr, '');
  const json = output(JSON.parse(done.stdout), args.join(' ') || 'doc');
  assert.deepEqual([json.schema, json.type], [1, 'doc']);
  return json.contracts;
};

// The top-level forms of a Clarity text, as written.
function forms(text) {
  const out = [];
  let depth = 0, start = -1, string = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (string) { if (c === '\\') i++; else if (c === '"') string = false; continue; }
    if (c === '"') string = true;
    else if (c === ';' && text[i + 1] === ';') { while (i < text.length && text[i] !== '\n') i++; }
    else if (c === '(') { if (depth++ === 0) start = i; }
    else if (c === ')' && --depth === 0) out.push(text.slice(start, i + 1));
  }
  return out;
}
// The published functions of a Clarity text, and its error constants with their values: a
// constant whose value is `(err …)`, or that names one.
function published(text) {
  const functions = [];
  const constants = new Map();
  for (const form of forms(text).map(f => f.replace(/\s+/g, ' '))) {
    const fn = form.match(/^\(define-(public|read-only) \(([^\s()]+)/);
    if (fn) functions.push(fn[2]);
    const constant = form.match(/^\(define-constant (\S+) (.*)\)$/);
    if (constant) constants.set(constant[1], constant[2]);
  }
  const value = v => (constants.has(v) ? value(constants.get(v)) : v);
  const errors = new Map([...constants.keys()].map(n => [n, value(n)]).filter(([, v]) => v.startsWith('(err ')));
  return {functions, errors};
}

const counts = {contracts: 0, functions: 0, errors: 0};
for (const [manifest, folder] of [['lucid.json', 'examples/clarity'], ['corpus/esbee-bond-staker/lucid.json', 'corpus/esbee-bond-staker']]) {
  const listed = JSON.parse(readFileSync(join(root, manifest), 'utf8')).contracts.map(c => c.name);
  const contracts = reference(['--manifest', manifest]);
  assert.deepEqual(contracts.map(c => c.name), listed);
  const markdown = run(['--manifest', manifest]);
  assert.equal(markdown.status, 0, markdown.stderr);
  assert.equal(markdown.stderr, '');
  const sections = markdown.stdout.split(/^(?=# )/m);
  assert.equal(sections.length, contracts.length, manifest);
  for (const [i, c] of contracts.entries()) {
    const where = `${manifest} · ${c.name}`;
    const clarity = published(readFileSync(join(root, folder, c.name + '.clar'), 'utf8'));
    assert.deepEqual(c.functions.map(f => f.clarity).sort(), clarity.functions.sort(), where);
    assert.deepEqual(new Map(c.errors.filter(e => !e.code).map(e => [e.clarity, e.value.clarity])), clarity.errors, where);
    const section = sections[i];
    assert.ok(section.startsWith(`# ${c.name}\n`), where);
    for (const f of c.functions) assert.ok(section.includes(`\n### \`${f.name}\`\n`), `${where} · ${f.name}`);
    for (const e of c.errors) assert.ok(section.includes(`\n| \`${e.name}\` | \`${e.value.clarity}\``), `${where} · ${e.name}`);
    counts.contracts++;
    counts.functions += c.functions.length;
    counts.errors += c.errors.length;
  }
  // `-o`: the same Markdown, in the file.
  const file = join(temporary, 'reference.md');
  const written = run(['--manifest', manifest, '-o', file]);
  assert.equal(written.status, 0, written.stderr);
  assert.equal(written.stdout, '');
  assert.equal(readFileSync(file, 'utf8'), markdown.stdout);
}

// `--contract`: one contract of the project; an unknown one is refused.
assert.deepEqual(reference(['--contract', 'token']).map(c => c.name), ['token']);
const unknown = run(['--contract', 'tokens']);
assert.equal(unknown.status, 1);
assert.match(unknown.stderr, /^lucidc: error: lucid\.json has no contract named `tokens`: its contracts are `marketplace`, /);
assert.equal(unknown.stdout, '');

// A contract compiled alone, with the contracts it calls: its reference only.
const alone = reference(['examples/Marketplace.luc', '--dep', 'clarity-coin=examples/ClarityCoin.luc', '--dep', 'collectible=examples/Collectible.luc']);
assert.deepEqual(alone.map(c => [c.name, c.file]), [['marketplace', 'examples/Marketplace.luc']]);
assert.deepEqual(alone[0].functions.map(f => f.signature), ['public fn buy(id: uint, quote: Quote): Result<bool, uint>']);
assert.deepEqual(alone[0].types.map(t => [t.name, t.from]), [['Quote', './types/Sale.luc']]);

// A contract converted from Clarity, its errors written `err(C)`: error codes, catalogued with
// their values, and the set of each function complete.
writeFileSync(join(temporary, 'Bare.luc'), `// Imported from SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.bare.

contract Bare {
  const ERR_NOT_OWNER = 100;
  const ERR_ZERO = 101;
  const OWNER = tx.sender;
  state total: uint = 0;

  public fn add(n: uint): Result<bool, uint> {
      require(tx.sender == OWNER, err(ERR_NOT_OWNER));
      require(n > 0, err(ERR_ZERO));
      total += n;
      return ok(true);
  }
}
`);
const [bare] = reference(['Bare.luc'], temporary);
assert.equal(bare.converted_from, 'SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.bare');
assert.deepEqual(bare.functions[0].errors, {constants: ['ERR_NOT_OWNER', 'ERR_ZERO'], complete: true});
assert.deepEqual(bare.errors.map(e => [e.name, e.value.clarity, e.code, e.returned_by]),
  [['ERR_NOT_OWNER', '(err u100)', true, ['add']], ['ERR_ZERO', '(err u101)', true, ['add']]]);
assert.deepEqual(bare.constants.map(c => c.name), ['OWNER']);

// A project that does not compile: its errors, as `lucidc check` reports them, and no reference.
writeFileSync(join(temporary, 'lucid.json'), JSON.stringify({contracts: [{name: 'broken', source: 'Broken.luc'}]}));
writeFileSync(join(temporary, 'Broken.luc'), 'contract Broken {\n    readonly fn f(): uint {\n        return true;\n    }\n}\n');
const broken = run(['--message-format', 'json'], temporary);
assert.equal(broken.status, 1);
assert.equal(broken.stdout, '');
const found = outputs(broken.stderr, 'broken');
assert.deepEqual(found.map(d => [d.severity, d.file, d.range.start.line]), [['error', 'Broken.luc', 3]]);
// `--manifest` with a contract given is refused.
assert.equal(run(['Bare.luc', '--manifest', 'lucid.json'], temporary).status, 1);

// A module of functions (v0.23, step 23i): each function with its signature as declared and its
// doc comment, its constants; in the reference of a contract that imports some, none of the
// private copies.
const functions = join(root, 'tests/modules/functions');
const library = (() => {
  const done = run(['lib/Math.luc', '--message-format', 'json'], functions);
  assert.equal(done.status, 0, done.stderr);
  assert.equal(done.stderr, '');
  const json = output(JSON.parse(done.stdout), 'doc lib/Math.luc');
  assert.deepEqual(json.contracts, []);
  return json.modules;
})();
assert.deepEqual(library.map(m => m.file), ['lib/Math.luc']);
assert.deepEqual(library[0].functions.map(f => f.signature), [
  'fn mul_div_down(a: uint, b: uint, c: uint): uint', 'fn mul_div_up(a: uint, b: uint, c: uint): uint',
  'fn div_up(a: uint, b: uint): uint', 'fn min(a: uint, b: uint): uint', 'fn max(a: uint, b: uint): uint',
  'fn fee(amount: uint, bps: uint): uint']);
assert.equal(library[0].functions[1].doc.summary, '`a * b / c`, rounded up.');
assert.equal(library[0].functions[3].doc, null);
assert.deepEqual(library[0].constants.map(c => [c.name, c.type, c.value]), [['BPS', 'uint', '10_000u']]);
const page = run(['lib/Math.luc'], functions);
assert.equal(page.status, 0, page.stderr);
assert.ok(page.stdout.startsWith('# Math.luc\n\n'), page.stdout);
for (const f of library[0].functions) assert.ok(page.stdout.includes(`\n### \`${f.name}\`\n\n\`${f.signature}\`\n`), f.name);
const pool = reference(['--contract', 'pool'], functions);
assert.deepEqual(pool[0].functions.map(f => f.name), ['deposit', 'shares', 'shares_up', 'charged', 'scale']);
assert.deepEqual(reference([], functions).map(c => c.name), ['pool', 'router']);


console.log(`doc: ${counts.contracts} contracts of 2 projects, ${counts.functions} functions and ${counts.errors} errors ` +
  'against their published Clarity; -o, --contract, a contract alone, error codes, a project refused, a module of functions');
