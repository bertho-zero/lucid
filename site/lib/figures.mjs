// The figures the site quotes, read at build time from the files that produce them: none is typed
// by hand. A figure that its source no longer gives fails the build, so that the site never shows
// a stale one.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { REPO } from './paths.mjs';

const read = f => readFileSync(join(REPO, f), 'utf8');
const num = s => Number(s.replace(/,/g, ''));
const files = dir => readdirSync(dir, { withFileTypes: true })
  .flatMap(e => e.isDirectory() ? files(join(dir, e.name)) : [join(dir, e.name)]);
function find(text, re, what) {
  const m = text.match(re);
  if (!m) throw new Error(`site: ${what} not found, its sentence changed: update site/lib/figures.mjs`);
  return m.slice(1).map(num);
}

// The warnings of lucidc, in order: the table WARNINGS of src/lint.rs, which the Rust test
// every_warning_is_documented_once keeps equal to the sections of docs/warnings.md.
export function warnings() {
  const lint = read('src/lint.rs');
  const start = lint.indexOf('pub const WARNINGS');
  if (start < 0) throw new Error('site: WARNINGS not found in src/lint.rs');
  const table = lint.slice(start, lint.indexOf('];', start));
  // The constants that name them, wherever in src/ they are declared.
  const names = {};
  for (const f of files(join(REPO, 'src')).filter(f => f.endsWith('.rs')))
    for (const m of readFileSync(f, 'utf8').matchAll(/const ([A-Z_]+): &str = "([a-z-]+)";/g)) names[m[1]] = m[2];
  return [...table.matchAll(/\(\s*([A-Z_]+),\s*"((?:[^"\\]|\\.)*)"\s*,?\s*\)/gs)].map(m => {
    if (!names[m[1]]) throw new Error(`site: the name of the warning ${m[1]} not found in src/`);
    return { name: names[m[1]], summary: m[2].replace(/\\\n\s*/g, '').replace(/\\"/g, '"') };
  });
}

// The primitives of Clarity 7 that src/primitives.json lists as active.
export function primitives() {
  return JSON.parse(read('src/primitives.json')).entries.filter(e => e.removed_in === null);
}

let cache = null;
export function siteFigures() {
  if (cache) return cache;
  const all = primitives();
  const aliases = all.filter(e => e.alias_of);
  const examples = [...read('docs/examples.md').matchAll(/^\| \[\w+\.luc\]\(\.\.\/examples\/\w+\.luc\) \|/gm)].length;
  if (!examples) throw new Error('site: the table of docs/examples.md not found');
  const sources = read('corpus/SOURCES.md');
  // The ports of the corpus: a folder each in its first table, a .luc each in the table of Esbee.
  const corpus = [...sources.matchAll(/^\| `[^`]+\/` \|/gm)].length + [...sources.matchAll(/^\| `[^`]+` \| `\w+\.luc` \|/gm)].length;
  if (!corpus) throw new Error('site: the tables of corpus/SOURCES.md not found');
  const verification = read('docs/verification.md');
  const [contracts, functions, types, identical, left] = find(verification,
    /In this edition: ([\d,]+) contracts, ([\d,]+) functions, ([\d,]+) types compared, of which ([\d,]+) are identical and ([\d,]+) are left to Clarinet[^.]*, with no mismatch\./,
    'the concordance oracle of docs/verification.md');
  const [trials, mutated, refusedByBoth, clarinetOnly, stayedValid, shape] = find(verification,
    /Of the ([\d,]+) trials of the suite, ([\d,]+) find a site to mutate: ([\d,]+) are refused by both, ([\d,]+) by Clarinet only \([^)]*\), ([\d,]+) stay valid, ([\d,]+) are refused for their shape, and none is refused by the type checker alone\./,
    'the mutation trials of docs/verification.md');
  cache = {
    version: read('Cargo.toml').match(/^version = "([^"]+)"/m)[1],
    warnings: warnings().length,
    primitives: all.length, primitiveForms: all.length - aliases.length, primitiveAliases: aliases.length,
    aliases: aliases.map(e => e.clarity_name),
    examples, corpus,
    knownContracts: Object.keys(JSON.parse(read('src/contracts.json')).contracts).length,
    oracle: { contracts, functions, types, identical, leftToClarinet: left, mismatches: 0 },
    mutations: { trials, mutated, refusedByBoth, clarinetOnly, stayedValid, shape, falsePositives: 0 },
  };
  return cache;
}
