// The JSON Schemas of schemas/ (v0.23, step 23f), which the site publishes at their `$id`: the
// manifest, `lucid.json`; the JSON that lucidc writes; the `.json` beside a Clarity dependency.
// Each compiles in Ajv's strict mode (jsonschema.mjs). Valid against them:
//   1. every lucid.json and every `.json` beside a dependency of the repository, and the
//      manifests, the entries and the parts of a manifest, and the JSON output, that the
//      documentation shows in a ```json block;
//   2. what no other suite captures: what `lucidc check --fix` wrote, the table of contents of
//      `lucidc docs read` and that of a search that finds nothing; and refused, what lucidc does
//      not write: a field more, another type, an error named as a warning, against the schema
//      closed as the suites read it (jsonschema.mjs), a field more taken by the schema as
//      published, which is open. The other suites
//      check what they capture: the diagnostics (messages.mjs, project.mjs, properties.mjs,
//      format.mjs, deps.mjs, doc.mjs), `lucidc doc` (doc.mjs), `lucidc import` and `lucidc own`,
//      their manifests and the interfaces beside the dependencies (import.mjs), `lucidc verify`
//      (verify.mjs), `lucidc abi diff` (abidiff.mjs), `lucidc docs` (docsearch.mjs), the
//      manifests of `lucidc new` (new.mjs);
//   3. the schema of the manifest takes what lucidc takes, and refuses what it refuses: a
//      project, Clarinet apart, its manifest one of 31 cases, accepted by both or refused by both
//      (a manifest accepted is refused by Clarinet only, which is absent; one refused by the
//      origin `project`). What a schema cannot tell is left out: a source missing, a name given
//      twice, a pin of another version.
import assert from 'node:assert/strict';
import {execFileSync, spawnSync} from 'node:child_process';
import {readFileSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {temporaryFolder} from './temporary.mjs';
import {ajv, dependency, FILES, manifest, output, outputs, published, root, schemas} from './jsonschema.mjs';

const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const temporary = temporaryFolder('lucid-schemas-');
const run = (args, cwd = temporary) => spawnSync(compiler, args, {cwd, encoding: 'utf8', maxBuffer: 1 << 26});
const version = run(['--version']).stdout.trim().split(' ').pop();
const counts = {manifests: 0, dependencies: 0, blocks: 0, outputs: 0, cases: 0};

// The schemas: draft 2020-12, each at its address on the site.
for (const file of FILES) {
  assert.equal(schemas[file].$schema, 'https://json-schema.org/draft/2020-12/schema', file);
  assert.equal(schemas[file].$id, `https://bertho-zero.github.io/lucid/schemas/${file}`, file);
}

// 1. The files of the repository.
const tracked = execFileSync('git', ['ls-files', '-z'], {cwd: root, encoding: 'utf8'}).split('\0').filter(Boolean);
const read = path => JSON.parse(readFileSync(join(root, path), 'utf8'));
for (const path of tracked.filter(p => /(^|\/)lucid\.json$/.test(p))) {
  manifest(read(path), path);
  counts.manifests++;
}
for (const path of tracked.filter(p => /(^|\/)deps\/.*\.json$/.test(p))) {
  dependency(read(path), path);
  counts.dependencies++;
}
assert.ok(counts.manifests >= 10 && counts.dependencies >= 5, JSON.stringify(counts));

// The ```json blocks of the documentation: a manifest, an entry of `contracts` or of
// `dependencies`, keys of a manifest shown alone (`"allow": […]`), or an output of lucidc.
const part = pointer => ajv.getSchema(`${schemas['lucid.schema.json'].$id}#${pointer}`);
const valid = (validate, value, label) => assert.ok(validate?.(value), `${label}: ${validate ? JSON.stringify(validate.errors) : 'no key of the manifest'}`);
const pages = ['README.md', ...tracked.filter(p => /^docs\/.*\.md$/.test(p))];
for (const page of pages) {
  const text = readFileSync(join(root, page), 'utf8');
  for (const block of text.matchAll(/^```json\n([\s\S]*?)^```$/gm)) {
    const label = `${page}:${text.slice(0, block.index).split('\n').length}`;
    // An id that the page shortens, `SP….vault`, read with an address whole.
    const json = block[1].replaceAll('SP…', 'SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR');
    let value;
    try { value = JSON.parse(json); } catch { value = JSON.parse(`{${json}}`); }
    if ('schema' in value) output(value, label);
    else if ('contracts' in value) manifest(value, label);
    else if ('deployed' in value || 'publish_height' in value) valid(part('/$defs/dependency'), value, label);
    else if ('tests' in value) valid(part('/$defs/contract'), value, label);
    else for (const [key, v] of Object.entries(value)) valid(part(`/properties/${key}`), v, `${label}: ${key}`);
    counts.blocks++;
  }
}
assert.ok(counts.blocks >= 8, `${counts.blocks} blocks of JSON in the documentation`);

// 2. What lucidc writes that no other suite reads as JSON.
const contract = 'contract C {\n    @name("total")\n    state amount: uint = 0;\n\n    public fn add(n: uint): Result<bool, uint> {\n        amount = total + n;\n        return ok(true);\n    }\n}\n';
writeFileSync(join(temporary, 'C.luc'), contract);
const written = [];
for (const fixes of [1, 0]) {
  const fixed = run(['check', 'C.luc', '--fix', '--clarinet', '/nonexistent/clarinet', '--message-format', 'json']);
  const report = output(JSON.parse(fixed.stdout), '--fix');
  assert.equal(report.files.reduce((n, f) => n + f.fixes, 0), fixes, fixed.stdout);
  written.push(report, ...outputs(fixed.stderr, '--fix'));
  counts.outputs++;
}
// What lucidc does not write is refused: a field more, another type, an error named as a
// warning, a warning without its name.
const report = written.find(x => x.type === 'fix');
const diagnostic = written.find(x => x.type === 'diagnostic' && x.severity === 'error');
const isOutput = ajv.getSchema(schemas['output.schema.json'].$id);
for (const wrong of [{...report, more: 1}, {...report, type: 'fixes'}, {...report, schema: 2},
  {...diagnostic, more: 1}, {...diagnostic, name: 'unused-binding'}, {...diagnostic, severity: 'warning'}]) {
  assert.equal(isOutput(wrong), false, JSON.stringify(wrong));
}
// The schema published is open: a field that a later lucidc adds, which a reader ignores.
const isPublished = published.getSchema(schemas['output.schema.json'].$id);
for (const more of [{...report, more: 1}, {...report, files: [{file: 'C.luc', fixes: 1, kinds: {'lucid-name': 1, other: 2}}]}, {...diagnostic, more: 1}]) {
  assert.equal(isPublished(more), true, JSON.stringify(more));
  assert.equal(isOutput(more), false, JSON.stringify(more));
}
for (const args of [['docs', 'read'], ['docs', 'search', 'zzqqxxjj'], ['docs', 'search', 'unwrap!']]) {
  const json = output(JSON.parse(run([...args, '--message-format', 'json']).stdout), args.join(' '));
  assert.equal(json.type, args[1] === 'read' ? 'docs-contents' : 'docs-search', args.join(' '));
  counts.outputs++;
}

// 3. The manifest: the schema and lucidc, the same verdict. The project holds A.luc, its test
// file, and a Clarity dependency.
const project = temporaryFolder('lucid-schemas-project-');
writeFileSync(join(project, 'A.luc'), 'contract A {\n    readonly fn f(): uint {\n        return 1;\n    }\n}\n');
writeFileSync(join(project, 'A.test.luc'), 'test A {\n    property one() {\n        assert(f() == 1);\n    }\n}\n');
writeFileSync(join(project, 'd.clar'), '(define-read-only (g) u1)\n');
const a = {name: 'a', source: 'A.luc'};
const d = {name: 'd', source: 'd.clar'};
const pool = {name: 'SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR.pool', deployed: false};
const cases = [
  [true, {contracts: [a]}],
  [true, {$schema: schemas['lucid.schema.json'].$id, contracts: [a]}],
  [true, {$schema: null, out_dir: null, lucidc: null, doc_comments: null, contracts: [a]}],
  [true, {lucidc: version, epoch: '4.1', out_dir: 'contracts', deny_warnings: false, allow: ['unused-binding', 'clarinet:noop'],
    doc_comments: 'summary', contracts: [{...a, tests: ['A.test.luc']}], dependencies: [{...d, publish_height: 5}]}],
  [true, {contracts: [a], dependencies: [d, pool, {...pool, deployed: null, source: 'd.clar', name: 'e'}]}],
  [true, {contracts: [{...a, name: 'SP2C2YFP12AJZB4MABJBAJ55XECVS7E4PMMZ89YZR.vault'}]}],
  [false, {contracts: [a], colour: 1}],
  [false, {contracts: [a], denyWarnings: true}],
  [false, {contracts: []}],
  [false, {}],
  [false, []],
  [false, {contracts: [a], epoch: '4.0'}],
  [false, {contracts: [a], epoch: '3.0'}],
  [false, {contracts: [a], epoch: null}],
  [false, {contracts: [a], doc_comments: 'some'}],
  [false, {contracts: [a], allow: ['nope']}],
  [false, {contracts: [a], allow: ['clarinet:panic']}],
  [false, {contracts: [a], allow: null}],
  [false, {contracts: [a], lucidc: 'latest'}],
  [false, {contracts: [a], lucidc: '0.23'}],
  [false, {contracts: [a], deny_warnings: 'yes'}],
  [false, {contracts: [{name: 'a'}]}],
  [false, {contracts: [{...a, path: 'A.luc'}]}],
  [false, {contracts: [{...a, name: '1a'}]}],
  [false, {contracts: [{...a, tests: 'A.test.luc'}]}],
  [false, {contracts: [a], dependencies: [{name: 'd'}]}],
  [false, {contracts: [a], dependencies: [{name: 'd', source: 'D.luc'}]}],
  [false, {contracts: [a], dependencies: [{...pool, deployed: true}]}],
  [false, {contracts: [a], dependencies: [{...pool, source: 'd.clar'}]}],
  [false, {contracts: [a], dependencies: [{...pool, publish_height: 3}]}],
  [false, {contracts: [a], dependencies: [{name: 'pool', deployed: false}]}],
];
const validate = ajv.getSchema(schemas['lucid.schema.json'].$id);
for (const [accepted, value] of cases) {
  const text = JSON.stringify(value);
  writeFileSync(join(project, 'lucid.json'), text);
  const checked = run(['check', '--clarinet', '/nonexistent/clarinet', '--message-format', 'json'], project);
  const refusals = outputs(checked.stderr, text).filter(x => x.origin === 'project');
  assert.equal(refusals.length === 0, accepted, `lucidc: ${text}\n${checked.stderr}`);
  assert.equal(validate(value), accepted, `the schema: ${text}\n${JSON.stringify(validate.errors)}`);
  counts.cases++;
}
assert.equal(counts.cases, 31);

console.log(`schemas: ${FILES.length} schemas; valid: ${counts.manifests} manifests and ${counts.dependencies} interfaces of dependencies of the repository, ${counts.blocks} blocks of the documentation, ${counts.outputs} outputs; ${counts.cases} manifests, the same verdict as lucidc`);
