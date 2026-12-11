// The reference, generated from the compiler at each build, so that it cannot drift from it:
// the primitives of Clarity (src/primitives.json), the command line (lucidc --help) and the known
// contracts (src/contracts.json), each a Markdown page; and the table of the warnings
// (src/lint.rs), which lib/sync.mjs inserts into the page Warnings.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { github, relativeUrl } from './curation.mjs';
import { primitives, siteFigures, warnings } from './figures.mjs';
import { tokens } from './highlight.mjs';
import { concepts, oklchToHex } from './palette.mjs';
import { LUCIDC, REPO } from './paths.mjs';

const cell = s => (s ?? '').replace(/\|/g, '\\|');
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
// Inline code as HTML, so that a form holding a backtick (clarity::`+`) is shown as written.
const code = s => (s ? `<code>${esc(s)}</code>` : '');
// A generated page sits in one block, which the stylesheet's rules for its tables name.
export const REF_OPEN = '<div class="lx-ref">', REF_CLOSE = '</div>';

// The families of the standard library, by the effect of each primitive.
export const FAMILIES = [
  ['Values and operators', ['value']],
  ['Storage', ['state-read', 'state-write']],
  ['Assets', ['asset-write', 'allowance']],
  ['Context and chain', ['context', 'context-read', 'chain-read']],
  ['Control flow and errors', ['control', 'early-exit', 'abort-on-empty']],
  ['Lists and callbacks', ['callback']],
  ['Calls and events', ['call', 'event']],
  ['Declarations', ['declaration']],
];

// The primitives of Clarity 7 and their Lucid forms, by family: where a Clarity name is looked up.
export function clarityPrimitives(route) {
  const all = primitives();
  const out = [
    `The ${all.length} primitives of Clarity 7, by family, each with its form in Lucid: look up a Clarity name here to find how Lucid writes it. From [src/primitives.json](${github('src/primitives.json')}), the registry of the compiler; [Standard library](${relativeUrl(route, '/docs/stdlib/')}) explains each family, with examples.`,
    '',
  ];
  let listed = 0;
  for (const [title, effects] of FAMILIES) {
    const entries = all.filter(e => effects.includes(e.effects)).sort((a, b) => a.clarity_name.localeCompare(b.clarity_name));
    if (!entries.length) continue;
    listed += entries.length;
    out.push(`## ${title}`, '', `${entries.length} entries.`, '', '| Lucid, and its type when fixed | Clarity |', '|---|---|');
    for (const e of entries) {
      const forms = (e.lucid_name ?? '').split(', ').map(code).join('<br>');
      const type = e.typing ? `<br><small>${cell(code(e.typing))}</small>` : '';
      const alias = e.alias_of ? `<br><small>alias of ${code(e.alias_of)}</small>` : '';
      out.push(`| ${cell(forms)}${type} | ${cell(code(e.clarity_name))}${alias} |`);
    }
    out.push('');
  }
  if (listed !== all.length) throw new Error(`site: ${all.length - listed} primitives fall in no family: update FAMILIES in site/lib/reference.mjs`);
  return { title: 'Clarity primitives', description: 'Each primitive of Clarity 7 and its Lucid form.', body: out.join('\n') };
}

// The warnings of lucidc as a table, from src/lint.rs, each name linking to its section of
// docs/warnings.md: lib/sync.mjs inserts it at the head of that page on the site, where it cannot
// drift from the compiler. On GitHub the page keeps its own text. Markdown lines, in a <div> that
// starts and ends its own HTML block.
export function warningsTable() {
  return [
    '<div class="lx-warnings">', '',
    '| Warning | What it reports |', '|---|---|',
    ...warnings().map(w => `| [\`${w.name}\`](#${w.name}) | ${cell(w.summary)} |`),
    '', '</div>',
  ];
}

export function commandLine() {
  if (!existsSync(LUCIDC)) throw new Error(`site: ${LUCIDC} not found: build the compiler first (cargo build --release --locked), or set LUCIDC`);
  const run = args => execFileSync(LUCIDC, args, { encoding: 'utf8' }).trimEnd();
  const main = run(['--help']);
  // The commands, as the usage of lucidc --help lists them: `lucidc NAME …`.
  const commands = [...new Set([...main.matchAll(/^\s*(?:Usage:)?\s*lucidc ([a-z]+)\b/gm)].map(m => m[1]))];
  return {
    title: 'Command line',
    description: 'lucidc --help and the help of each command.',
    body: [
      `The help of \`${run(['--version'])}\` and of each of its commands.`, '',
      '## `lucidc`', '', '```text', main, '```', '',
      ...commands.flatMap(c => [`## \`lucidc ${c}\``, '', '```text', run([c, '--help']), '```', '']),
    ].join('\n'),
  };
}

// The names of another contract as the compiler writes them (src/names.rs): a Clarity name's Lucid
// spelling, or the name between backticks when no spelling gives it (`cost_add`, `slice?`, a word
// of the language). The words that are never a name are read from the compiler.
function namer() {
  const list = (file, name) => {
    const m = readFileSync(join(REPO, file), 'utf8').match(new RegExp(`pub const ${name}: [^=]+= &\\[([\\s\\S]*?)\\n\\];`));
    if (!m) throw new Error(`site: ${name} not found in ${file}: update site/lib/reference.mjs`);
    return [...m[1].matchAll(/^\s*\(?"([^"]+)",/gm)].map(w => w[1]);
  };
  const never = new Set([...list('src/names.rs', 'RESERVED'), ...list('src/ast.rs', 'ROOTS'), ...list('src/ast.rs', 'FUNCTIONS')]);
  const constant = s => /^[A-Z][A-Z0-9_]*$/.test(s) && !s.endsWith('_') && !s.includes('__');
  // `lucid` and `spelled`: the inverse of what a Lucid name publishes, if it is a name.
  const spelled = s => {
    if (constant(s)) return s;
    const ignored = s.endsWith('_'), body = ignored ? s.slice(0, -1) : s;
    if (!/^[a-z]/.test(body) || !body.split('-').every(p => /^[a-z0-9]+$/.test(p))) return null;
    const l = (ignored ? '_' : '') + body.replace(/-/g, '_');
    return never.has(l) ? null : l;
  };
  const quoted = s => `\`${s}\``;
  // `designated`: a function of another contract also keeps its capitals (`getRawValue`).
  const designated = s => {
    const l = s.replace(/-/g, '_');
    const plain = /^[A-Za-z]/.test(s) && s.split('-').every(p => /^[A-Za-z0-9]+$/.test(p));
    return plain && (!constant(l) || l === s) && !never.has(l) ? l : null;
  };
  return { writing: s => spelled(s) ?? quoted(s), designatedWriting: s => spelled(s) ?? designated(s) ?? quoted(s) };
}

// Clarinet's interface types, as the compiler shows them (src/types.rs): `_` for the side that
// Clarity leaves undetermined, `Trait<_>` for a trait reference.
function lucidType(t, writing) {
  const type = u => lucidType(u, writing);
  if (typeof t === 'string') {
    const atom = { uint128: 'uint', int128: 'int', bool: 'bool', principal: 'principal', none: '_', trait_reference: 'Trait<_>' }[t];
    if (atom) return atom;
  } else if (t.buffer) return `Buff<${t.buffer.length}>`;
  else if (t['string-ascii']) return `Ascii<${t['string-ascii'].length}>`;
  else if (t['string-utf8']) return `Utf8<${t['string-utf8'].length}>`;
  else if (t.optional) return `${type(t.optional)}?`;
  else if (t.response) return `Result<${type(t.response.ok)}, ${type(t.response.error)}>`;
  else if (t.list) return `List<${type(t.list.type)}, ${t.list.length}>`;
  else if (t.tuple) return `{ ${t.tuple.map(f => `${writing(f.name)}: ${type(f.type)}`).join(', ')} }`;
  throw new Error(`site: unknown interface type ${JSON.stringify(t)} in src/contracts.json`);
}

// Declarations laid out by `lucidc fmt`, as in a contract: each is given a body, which is dropped
// after. A name between backticks, which a declaration cannot hold, is formatted as a placeholder
// of its length, a name that the text does not use, then put back. One array of lines each.
function formatted(decls) {
  const words = new Set(decls.join('\n').match(/\b[a-z]+\b/g) ?? []);
  const back = new Map(), used = new Map();
  const hold = q => {
    let n = used.get(q.length) ?? 0, w = '';
    used.set(q.length, n + 1);
    for (let i = 1; i < q.length; i++, n = Math.floor(n / 26)) w = String.fromCharCode(97 + (n % 26)) + w;
    w = 'q' + w;
    if (n || words.has(w)) throw new Error(`site: no placeholder for ${q}: update site/lib/reference.mjs`);
    back.set(w, q);
    return w;
  };
  const source = `contract Known {\n${decls.map(d => `    ${d.replace(/`[^`]+`/g, hold)} {\n        0\n    }\n`).join('')}}\n`;
  const out = execFileSync(LUCIDC, ['fmt', '-'], { input: source, encoding: 'utf8' }).replace(/\b[a-z]+\b/g, w => back.get(w) ?? w).split('\n');
  const sigs = [];
  for (let i = 1; i < out.length && out[i] !== '}'; i += 2) {
    const sig = [];
    while (i < out.length && out[i] !== '        0') sig.push(out[i++].slice(4));
    sig[sig.length - 1] = sig.at(-1).replace(/ \{$/, '');
    sigs.push(sig);
  }
  if (sigs.length !== decls.length || sigs.some((s, i) => s.join('').replace(/[\s,]/g, '') !== decls[i].replace(/[\s,]/g, '')))
    throw new Error('site: `lucidc fmt` did not give back the declarations of a known contract: update site/lib/reference.mjs');
  return sigs;
}

// The functions of a known contract, one item each, highlighted with the code colours of the site.
// Hundreds of functions stay light: each token is a class named after its concept, the list gives
// each concept its colours in both themes, and the most frequent concept is left bare. The name of
// each function takes the class `name`. These are the classes that .lx-sigs styles in starlight.css:
// a signature holds no expression, so no exit, and the build fails on a concept they do not style.
const STYLED = new Set(['fg', 'keyword', 'type', 'literal', 'constant', 'punct', 'paren']);
async function signatures(fs, kind, names) {
  const name = f => names.designatedWriting(f.name);
  const decls = fs.map(f => `${kind} ${name(f)}(${f.args.map(a => `${names.writing(a.name)}: ${lucidType(a.type, names.writing)}`).join(', ')}): ${lucidType(f.outputs.type, names.writing)}`);
  const sigs = formatted(decls);
  const all = await tokens(sigs.map(s => s.join('\n')).join('\n'), 'lucid');
  // Each line as runs of one concept, its spaces joined to the run before them.
  const runs = (toks, from, to) => {
    const out = [];
    let at = 0;
    for (const t of toks) {
      for (const ch of t.text) {
        const k = at >= from && at < to ? 'name' : t.concept;
        if (k !== 'name' && /\S/.test(ch) && !STYLED.has(k)) throw new Error(`site: a signature of a known contract holds a token of the concept ${k}, which .lx-sigs does not style: update site/lib/reference.mjs and starlight.css`);
        if (!out.length || (k !== out.at(-1).k && /\S/.test(ch))) out.push({ k, text: '' });
        out.at(-1).text += ch;
        at++;
      }
    }
    return out;
  };
  let at = 0;
  const from = kind.length + 1;
  const items = fs.map((f, i) => all.slice(at, at += sigs[i].length).map((toks, j) => runs(toks, j ? -1 : from, j ? -1 : from + name(f).length)));
  const count = new Map();
  for (const r of items.flat(2)) if (r.k !== 'name' && /\S/.test(r.text)) count.set(r.k, (count.get(r.k) ?? 0) + 1);
  const bare = [...count].sort((a, b) => b[1] - a[1])[0][0];
  const html = rs => rs.map(r => r.k === bare || !/\S/.test(r.text) ? esc(r.text) : `<span class="${r.k}">${esc(r.text)}</span>`).join('');
  const colour = c => `--${c}:light-dark(${oklchToHex(...concepts.light[c])},${oklchToHex(...concepts.dark[c])})`;
  const style = [...[...count.keys(), 'fn'].sort().map(colour), `--bare:var(--${bare})`].join(';');
  return `<ul class="lx-sigs" style="${style}">${items.map(lines => `<li><code>${lines.map(html).join('\n')}</code></li>`).join('')}</ul>`;
}

export async function knownContracts(route) {
  const d = JSON.parse(readFileSync(join(REPO, 'src/contracts.json'), 'utf8'));
  const [mainnet] = d.boot;
  const n = Object.keys(d.contracts).length;
  if (n !== siteFigures().knownContracts) throw new Error('site: src/contracts.json changed during the build');
  if (!existsSync(LUCIDC)) throw new Error(`site: ${LUCIDC} not found: build the compiler first (cargo build --release --locked), or set LUCIDC`);
  const names = namer();
  const snake = s => s.replace(/-/g, '_').replace(/[?!]$/, '');
  const out = [
    `The ${n} contracts that Lucid knows without their source: the boot contracts and the sBTC contracts. A project calls them with no dependency to declare, and the editor completes their functions. From [src/contracts.json](${github('src/contracts.json')}), which the compiler embeds: names and types only.`,
    '',
    `Each function is written as the editor shows it on hover, in the layout of \`lucidc fmt\`. A name between backticks is one that [no Lucid spelling gives](${relativeUrl(route, '/docs/naming/')}#names-of-other-contracts), and \`_\` is a type that Clarity cannot determine.`,
    '',
  ];
  // A group with no function is left out: the line above the groups says so.
  const group = async (title, fs, kind) => fs.length ? [`<details><summary>${title} (${fs.length})</summary>${await signatures(fs, kind, names)}</details>`, ''] : [];
  for (const [id, c] of Object.entries(d.contracts)) {
    const full = id.includes('.') ? id : `${mainnet}.${id}`;
    const pub = c.functions.filter(f => f.access === 'public');
    const ro = c.functions.filter(f => f.access === 'read_only');
    const ft = c.fungible_tokens.length ? `, tokens ${c.fungible_tokens.map(t => '`' + snake(t.name) + '`').join(', ')}` : '';
    out.push(`## \`${snake(id.split('.').pop())}\``, '', `\`${full}\`: ${pub.length} public and ${ro.length} read-only functions${ft}.`, '',
      ...await group('Public functions', pub, 'public fn'), ...await group('Read-only functions', ro, 'readonly fn'));
  }
  return { title: 'Known contracts', description: 'The boot and sBTC contracts that Lucid knows by their interface.', body: out.join('\n') };
}
