// The evaluation of `lucidc docs search`: the queries, each with the sections that answer it,
// and the measures of a ranking. The queries are generated, every name of the compiler that an
// agent may look up, and written by hand, in an agent's words (queries.json):
//
// - each primitive of Clarity 7 by its Clarity name (src/primitives.json): the sections that
//   write that name as code, the table of the Clarity primitives among them;
// - each warning by its name (src/lint.rs): its section of Warnings, the relayed lints of
//   Clarinet that of the lints of Clarinet;
// - each option of `lucidc --help` and of the help of each command: the sections that name it.
//
// The sections are those of `lucidc docs export`, in the default scope.
import {spawnSync} from 'node:child_process';
import {readdirSync, readFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {output} from '../jsonschema.mjs';

export const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const bin = v => (v.includes('/') ? resolve(v) : v);
export const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const run = args => {
  const done = spawnSync(compiler, args, {cwd: root, encoding: 'utf8', maxBuffer: 1 << 26});
  if (done.status !== 0) throw new Error(`lucidc ${args.join(' ')}: ${done.stderr}`);
  return done.stdout;
};

export function exported() {
  return JSON.parse(run(['docs', 'export']));
}

// The code of a section of Markdown: its spans, and the lines of its fences with their language.
function code(markdown) {
  const spans = new Set(), fences = [];
  let fence = null;
  for (const line of markdown.split('\n')) {
    const marker = line.trim().match(/^(`{3,}|~{3,})(.*)$/);
    if (marker) {
      if (!fence) fence = {marker: marker[1], lang: marker[2].trim().split(/\s/)[0]};
      else if (marker[1].startsWith(fence.marker) && !marker[2].trim()) fence = null;
      continue;
    }
    if (fence) { fences.push({lang: fence.lang, line}); continue; }
    for (const m of line.matchAll(/(`+)(.+?)\1/g)) spans.add(m[2].trim());
  }
  return {spans, fences};
}

const escape = s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

// The warnings of the compiler and the lints of Clarinet that it relays, from src/lint.rs.
function warnings() {
  const names = {};
  const lint = readFileSync(join(root, 'src/lint.rs'), 'utf8');
  for (const f of readdirSync(join(root, 'src'), {recursive: true}).filter(f => f.endsWith('.rs')))
    for (const m of readFileSync(join(root, 'src', f), 'utf8').matchAll(/const ([A-Z_]+): &str = "([a-z-]+)";/g)) names[m[1]] = m[2];
  const table = lint.slice(lint.indexOf('pub const WARNINGS'), lint.indexOf('];', lint.indexOf('pub const WARNINGS')));
  const own = [...table.matchAll(/\(\s*([A-Z_]+),/g)].map(m => {
    if (!names[m[1]]) throw new Error(`the name of the warning ${m[1]} not found`);
    return names[m[1]];
  });
  const relayed = lint.slice(lint.indexOf('pub const RELAYED'), lint.indexOf('];', lint.indexOf('pub const RELAYED')));
  return {own, relayed: [...relayed.matchAll(/"(clarinet:[a-z_]+)"/g)].map(m => m[1])};
}

// The options of every command, from their help.
function options() {
  const main = run(['--help']);
  const commands = [...new Set([...main.matchAll(/^\s*(?:Usage:)?\s*lucidc ([a-z]+)\b/gm)].map(m => m[1]))];
  const helps = [main, ...commands.map(c => run([c, '--help']))];
  return [...new Set(helps.flatMap(h => [...h.matchAll(/(?<![\w-])--[a-z][a-z-]*/g)].map(m => m[0])))].sort();
}

// Every query, each with its kind and the ids that answer it.
export function evaluation(exportedDocs = exported()) {
  const sections = exportedDocs.sections.filter(s => exportedDocs.pages.find(p => p.id === s.page).scope === 'user');
  const coded = sections.map(s => ({id: s.id, ...code(s.markdown), markdown: s.markdown}));
  const queries = [];
  const primitives = JSON.parse(readFileSync(join(root, 'src/primitives.json'), 'utf8')).entries.filter(e => e.removed_in === null);
  for (const e of primitives) {
    const name = e.clarity_name;
    const call = new RegExp(`\\(${escape(name)}[\\s)]`);
    const expect = coded.filter(s => s.spans.has(name) || s.fences.some(f => f.lang === 'clarity' && call.test(f.line))).map(s => s.id);
    queries.push({kind: 'primitive', query: name, expect});
  }
  const {own, relayed} = warnings();
  for (const w of own) queries.push({kind: 'warning', query: w, expect: [`warnings#${w}`]});
  for (const w of relayed) queries.push({kind: 'warning', query: w, expect: ['warnings#lints-of-clarinet']});
  const undocumented = [];
  for (const flag of options()) {
    const named = new RegExp(`(?<![\\w-])${escape(flag)}(?![\\w-])`);
    const expect = sections.filter(s => named.test(s.markdown)).map(s => s.id);
    if (expect.length) queries.push({kind: 'option', query: flag, expect});
    else undocumented.push(flag);
  }
  for (const q of JSON.parse(readFileSync(join(root, 'tests/docsearch/queries.json'), 'utf8')))
    queries.push({kind: 'written', query: q.query, expect: q.expect});
  return {queries, undocumented};
}

// The ids that `lucidc docs search` gives a query, the first 15; its JSON valid against
// schemas/output.schema.json.
export function nativeSearch(query) {
  const out = output(JSON.parse(run(['docs', 'search', '--limit', '15', '--message-format', 'json', '--', query])), query);
  return out.results.map(r => r.id);
}

// Recall at 1, 3 and 5 and the mean reciprocal rank, by kind and overall.
export function measure(queries, ranked) {
  const by = new Map();
  for (const [i, q] of queries.entries()) {
    const ids = ranked[i];
    const rank = ids.findIndex(id => q.expect.includes(id)) + 1;
    for (const kind of new Set([q.kind, q.kind === 'written' ? 'written' : 'generated', 'all'])) {
      if (!by.has(kind)) by.set(kind, {n: 0, r1: 0, r3: 0, r5: 0, mrr: 0, missed: []});
      const m = by.get(kind);
      m.n++;
      if (rank === 1) m.r1++;
      if (rank && rank <= 3) m.r3++;
      if (rank && rank <= 5) m.r5++;
      if (rank) m.mrr += 1 / rank;
      if (!rank || rank > 5) m.missed.push(`${q.query} → ${ids.slice(0, 5).join(', ') || 'nothing'} (expected ${q.expect.slice(0, 4).join(', ')}${q.expect.length > 4 ? ', …' : ''})`);
    }
  }
  for (const m of by.values()) for (const k of ['r1', 'r3', 'r5', 'mrr']) m[k] /= m.n;
  return by;
}
