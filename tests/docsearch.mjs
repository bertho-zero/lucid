// `lucidc docs` (v0.22, step 22g): the documentation that the compiler holds, searched and read.
// The evaluation of the search (docsearch/eval.mjs): every primitive of Clarity by its name,
// every warning, every option of the command line that a page names, and the queries written in
// an agent's words of docsearch/queries.json, each with the sections that answer it. Recall at
// 1, 3 and 5 and the mean reciprocal rank are printed, by kind; the search must give an answer
// among its first five for every generated query and for 90 % of the written ones. Each expected section
// exists; a search writes at most about 6,000 tokens. Then `read` and the command line: the
// table of contents, a page read in parts that make it whole, an unknown id refused, the options
// of another command refused, an option as a query after `--`. Each JSON that lucidc writes here
// is valid against schemas/output.schema.json.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {compiler, evaluation, exported, measure, nativeSearch, root} from './docsearch/eval.mjs';
import {output} from './jsonschema.mjs';

const docs = output(exported(), 'lucidc docs export');
const ids = new Set(docs.sections.map(s => s.id));
const {queries, undocumented} = evaluation(docs);
for (const q of queries) {
  assert.ok(q.expect.length, `"${q.query}": no section expected`);
  for (const id of q.expect) assert.ok(ids.has(id), `"${q.query}": ${id} is no section of lucidc docs export`);
}

const started = performance.now();
const ranked = queries.map(q => nativeSearch(q.query));
const elapsed = performance.now() - started;
const metrics = measure(queries, ranked);
const pct = x => `${(100 * x).toFixed(1)} %`;
for (const kind of ['primitive', 'warning', 'option', 'generated', 'written', 'all']) {
  const m = metrics.get(kind);
  console.log(`docsearch: ${kind.padEnd(9)} ${String(m.n).padStart(3)} queries · recall@1 ${pct(m.r1)}, @3 ${pct(m.r3)}, @5 ${pct(m.r5)} · MRR ${m.mrr.toFixed(3)}`);
}
for (const m of metrics.get('written').missed) console.log(`docsearch: not in the first five: ${m}`);
assert.equal(metrics.get('generated').r5, 1, `a generated query has no answer among the first five:\n${metrics.get('generated').missed.join('\n')}`);
assert.ok(metrics.get('written').r5 >= 0.9, `recall@5 of the written queries ${pct(metrics.get('written').r5)}, under 90 %`);

// The size of what a search writes, in the human format, in tokens of 4 bytes.
const run = args => spawnSync(compiler, args, {cwd: root, encoding: 'utf8', maxBuffer: 1 << 26});
const sizes = queries.filter(q => q.kind === 'written').map(q => run(['docs', 'search', '--', q.query]).stdout.length / 4);
const mean = sizes.reduce((a, b) => a + b, 0) / sizes.length;
assert.ok(Math.max(...sizes) <= 6500, `a search writes ${Math.max(...sizes)} tokens`);

// `read`: the table of contents; a page in parts, each under the limit, the last without an offset.
const contents = run(['docs', 'read']);
assert.equal(contents.status, 0, contents.stderr);
for (const group of docs.groups) assert.ok(contents.stdout.includes(`## ${group.title}`), group.title);
let offset = 0, parts = 0;
for (;;) {
  const part = output(JSON.parse(run(['docs', 'read', 'testing', '--offset', String(offset), '--message-format', 'json']).stdout), `testing at ${offset}`);
  assert.equal(part.type, 'docs-read');
  assert.ok(part.markdown.length <= 24_200, `a part of ${part.markdown.length} bytes`);
  parts++;
  if (part.next_offset === null) break;
  assert.ok(part.next_offset > offset);
  offset = part.next_offset;
}
assert.ok(parts > 1, 'docs/testing.md is read in one part');
const unknown = run(['docs', 'read', 'storage#nothing']);
assert.equal(unknown.status, 1);
assert.match(unknown.stderr, /lucidc: error: the page `storage` has no section `#nothing`; its sections: #state-variables/);
const wrong = run(['docs', 'read', 'storage', '--limit', '3', '--message-format', 'json']);
assert.equal(wrong.status, 1);
assert.equal(output(JSON.parse(wrong.stderr), 'wrong').message, '--limit is an option of another command than `lucidc docs read`');
const flag = output(JSON.parse(run(['docs', 'search', '--message-format', 'json', '--', '--help']).stdout), '--help');
assert.equal(flag.query, '--help');
assert.ok(flag.results.length);
const help = run(['docs', '--help']).stdout;
assert.match(help, /`lucidc doc` writes the reference of your own contracts instead/);

console.log(`docsearch: ${queries.length} queries in ${(elapsed / 1000).toFixed(1)} s, a process each (${(elapsed / queries.length).toFixed(1)} ms); ` +
  `a search writes ${Math.round(mean)} tokens on average, ${Math.round(Math.max(...sizes))} at most; ${parts} parts for docs/testing.md; ` +
  `options that no page names: ${undocumented.join(', ') || 'none'}`);
