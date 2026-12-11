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
  const [costScenarios] = find(verification,
    /Padded with a comment to the same size, the Lucid output costs exactly what the original does, in each of the ([\d,]+) scenarios and each dimension measured/,
    'the cost of the Clarity Coin transfer in docs/verification.md');
  cache = {
    version: read('Cargo.toml').match(/^version = "([^"]+)"/m)[1],
    warnings: warnings().length,
    primitives: all.length, primitiveForms: all.length - aliases.length, primitiveAliases: aliases.length,
    aliases: aliases.map(e => e.clarity_name),
    corpus,
    knownContracts: Object.keys(JSON.parse(read('src/contracts.json')).contracts).length,
    oracle: { contracts, functions, types, identical, leftToClarinet: left, mismatches: 0 },
    mutations: { trials, mutated, refusedByBoth, clarinetOnly, stayedValid, shape, falsePositives: 0 },
    cost: { scenarios: costScenarios },
    mainnet: mainnet(),
  };
  return cache;
}

// What `lucidc import` gives on the contracts of mainnet: docs/mainnet.md, a measurement made once
// with its method, not a suite. Its shares are estimates kept as the page writes them (`4.0`, not
// `4`), each with its 95 % interval; its counts are numbers.
function mainnet() {
  const text = read('docs/mainnet.md');
  const what = sentence => `${sentence} of docs/mainnet.md`;
  const [sample] = find(text, /on a sample of ([\d,]+) families of contracts\./, what('the sample'));
  const [deployments, families] = find(text, /Mainnet holds ([\d,]+) successful deployments in ([\d,]+) families/, what('the size of mainnet'));
  // A row of the table « In short »: the families (estimate, interval), the deployments, the families measured.
  const share = (label, key) => {
    const m = text.match(new RegExp(`^\\| ${label.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')} \\| (?:\\*\\*)?(\\d+\\.\\d) %(?:\\*\\*)? \\((\\d+\\.\\d)–(\\d+\\.\\d)\\) \\| (\\d+\\.\\d) % \\| ([\\d,]+) \\|$`, 'm'));
    if (!m) throw new Error(`site: the row « ${label} » of docs/mainnet.md not found, its table changed: update site/lib/figures.mjs (${key})`);
    return { families: m[1], low: m[2], high: m[3], deployments: m[4], measured: num(m[5]) };
  };
  const whole = share('Imported, no `clarity` block', 'whole');
  const blocks = share('Imported, some definitions in `clarity` blocks', 'blocks');
  const refused = share('Refused: no exact form in Clarity 7', 'refused');
  const faults = share('Not imported: a fault of `lucidc import`', 'faults');
  const [measured, imported] = find(text, /Of ([\d,]+) families measured, ([\d,]+) import, with the interface of their original/, what('the families measured'));
  if (whole.measured + blocks.measured + refused.measured + faults.measured !== measured) throw new Error('site: the rows of « In short » of docs/mainnet.md do not add up to the families measured: update site/lib/figures.mjs');
  if (whole.measured + blocks.measured !== imported) throw new Error('site: the families imported of docs/mainnet.md are not those of « In short »: update site/lib/figures.mjs');
  const [same, deployed] = find(text, /^\| Contracts the same on every call and every STX balance \| ([\d,]+) of ([\d,]+) \|$/m, what('the contracts the same on every call'));
  const [callsSame, calls] = find(text, /^\| Calls: results and events \| ([\d,]+) of ([\d,]+) the same/m, what('the calls'));
  // The site says that every call that differs reads the contract's own code hash or a height, which
  // no second deployment shares, and that the balances are the same, without its counts: the sentence
  // of docs/mainnet.md that says so must still be there, and add up.
  const [callsDiffer, contractsDiffer, codeHash, height] = find(text,
    /\*\*The ([\d,]+) calls that differ\*\* are in ([\d,]+) contracts: ([\d,]+) read their own code hash, which differs with the code; ([\d,]+) read the height of their deployment or of a block, which the two simnets do not share\. Their STX balances are the same\./,
    what('the calls that differ'));
  if (calls - callsSame !== callsDiffer || deployed - same !== contractsDiffer || codeHash + height !== contractsDiffer)
    throw new Error('site: the calls that differ in docs/mainnet.md do not add up: update site/lib/figures.mjs and the copy that explains them');
  // The site names what the refused contracts use: the reasons of « What is refused », in order.
  const refusedSection = text.split('\n## What is refused\n')[1]?.split('\n## ')[0] ?? '';
  const reasons = [...refusedSection.matchAll(/^\| (?!Reason |---)(.+?) \| [\d.]+ % \(/gm)].map(m => m[1]);
  const expected = [/^`get-block-info\?` in Clarity 1 or 2: its height is a tenure height since epoch 3\.0$/, /^`at-block`: no Clarity since version 5 reads the past$/, /^A name that Clarity refuses: /, /^What Clarity 7 refuses and the original's version admitted: /];
  if (reasons.length !== expected.length || !expected.every((re, i) => re.test(reasons[i])))
    throw new Error(`site: the reasons of « What is refused » of docs/mainnet.md changed (${reasons.length} rows): update site/lib/figures.mjs and the copy of the refused contracts`);
  return { sample, deployments, families, whole, blocks, refused, faults, measured, imported, same, deployed, callsSame, calls, callsDiffer, contractsDiffer, codeHash, height };
}

// The copy of the free pages names its figures by token: `{warnings}` writes the number in words,
// `{Warnings}` capitalised, `{#oracle.types}` in figures; a text figure (`{aliasNames}`) as it is.
// A token that names no figure fails the build.
const WORDS = 'zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen'.split(' ');
const TENS = 'twenty thirty forty fifty sixty seventy eighty ninety'.split(' ');
const words = n => n < 20 ? WORDS[n] : n < 100 ? TENS[Math.floor(n / 10) - 2] + (n % 10 ? '-' + WORDS[n % 10] : '') : n.toLocaleString('en');
export function fill(text) {
  const f = { ...siteFigures(), aliasNames: siteFigures().aliases.map(a => '`' + a + '`').join(' and ') };
  return text.replace(/\{(#?)([A-Za-z][\w.]*)\}/g, (m, digits, key) => {
    const path = (key[0].toLowerCase() + key.slice(1)).split('.');
    const v = path.reduce((o, k) => (o == null ? undefined : o[k]), f);
    if (v === undefined || typeof v === 'object') throw new Error(`site: the copy names a figure that does not exist: ${m}`);
    if (typeof v === 'string') return v;
    if (digits) return v.toLocaleString('en');
    const w = words(v);
    return key[0] === key[0].toUpperCase() ? w[0].toUpperCase() + w.slice(1) : w;
  });
}
export const fillDeep = o => typeof o === 'string' ? fill(o) : Array.isArray(o) ? o.map(fillDeep)
  : o && typeof o === 'object' ? Object.fromEntries(Object.entries(o).map(([k, v]) => [k, fillDeep(v)])) : o;
