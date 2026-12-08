// The reference, generated from the compiler at each build, so that it cannot drift from it:
// the standard library (src/primitives.json), the warnings (src/lint.rs), the command line
// (lucidc --help) and the known contracts (src/contracts.json). Each is a Markdown page.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { github, relativeUrl } from './curation.mjs';
import { primitives, siteFigures, warnings } from './figures.mjs';
import { LUCIDC, REPO } from './paths.mjs';

const cell = s => (s ?? '').replace(/\|/g, '\\|');
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
// Inline code as HTML, so that a form holding a backtick (clarity::`+`) is shown as written.
const code = s => (s ? `<code>${esc(s)}</code>` : '');
const generated = what => `<p class="lx-generated">Generated at build time from ${what}. Do not edit it here.</p>`;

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

export function stdlib(route) {
  const all = primitives();
  const out = [
    `Every primitive of Clarity 7 and its form in Lucid: ${all.length} entries, from [src/primitives.json](${github('src/primitives.json')}). [Standard library](${relativeUrl(route, '/docs/stdlib/')}) in the guide explains each family, with examples.`,
    '', generated('the registry of the compiler, src/primitives.json'), '',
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
  return { title: 'Standard library index', description: 'Every primitive of Clarity 7 and its Lucid form, generated from the compiler.', body: out.join('\n') };
}

export function warningsIndex(route) {
  const list = warnings();
  return {
    title: 'Warnings index',
    description: `The ${list.length} warnings of lucidc, generated from the compiler.`,
    body: [
      `The ${list.length} warnings of \`lucidc\`, from the table \`WARNINGS\` of [src/lint.rs](${github('src/lint.rs')}). \`@allow(name)\` silences one, \`--deny-warnings\` makes them errors. [Warnings](${relativeUrl(route, '/docs/warnings/')}) in the guide shows each one with an example, and what it does not flag.`,
      '', generated('the compiler, src/lint.rs'), '',
      '| Name | What it reports |', '|---|---|',
      ...list.map(w => `| [\`${w.name}\`](${relativeUrl(route, '/docs/warnings/')}#${w.name}) | ${cell(w.summary)} |`),
      '',
      '## Lints of Clarinet',
      '',
      `The lints that Clarinet reports on the produced Clarity are relayed as \`clarinet:<lint>\`, at the position of the Lucid source: see [Lints of Clarinet](${relativeUrl(route, '/docs/warnings/')}#lints-of-clarinet).`,
    ].join('\n'),
  };
}

export function commandLine() {
  if (!existsSync(LUCIDC)) throw new Error(`site: ${LUCIDC} not found: build the compiler first (cargo build --release --locked), or set LUCIDC`);
  const run = args => execFileSync(LUCIDC, args, { encoding: 'utf8' }).trimEnd();
  const main = run(['--help']);
  // The commands, as the usage of lucidc --help lists them: `lucidc NAME …`.
  const commands = [...new Set([...main.matchAll(/^\s*(?:Usage:)?\s*lucidc ([a-z]+)\b/gm)].map(m => m[1]))];
  return {
    title: 'Command line',
    description: 'lucidc --help and the help of each command, captured from the compiler at build time.',
    body: [
      `The help of \`${run(['--version'])}\`, captured when the site was built.`, '',
      generated('the compiler, by running it'), '',
      '## `lucidc`', '', '```text', main, '```', '',
      ...commands.flatMap(c => [`## \`lucidc ${c}\``, '', '```text', run([c, '--help']), '```', '']),
    ].join('\n'),
  };
}

// Clarinet's interface types, in Lucid spelling.
const snake = s => s.replace(/-/g, '_').replace(/[?!]$/, '');
function lucidType(t) {
  if (typeof t === 'string') return { uint128: 'uint', int128: 'int', bool: 'bool', principal: 'principal', none: '_', trait_reference: 'principal' }[t] ?? t;
  if (t.buffer) return `Buff<${t.buffer.length}>`;
  if (t['string-ascii']) return `Ascii<${t['string-ascii'].length}>`;
  if (t['string-utf8']) return `Utf8<${t['string-utf8'].length}>`;
  if (t.optional) return `${lucidType(t.optional)}?`;
  if (t.response) return `Result<${lucidType(t.response.ok)}, ${lucidType(t.response.error)}>`;
  if (t.list) return `List<${lucidType(t.list.type)}, ${t.list.length}>`;
  if (t.tuple) return `{ ${t.tuple.map(f => `${snake(f.name)}: ${lucidType(f.type)}`).join(', ')} }`;
  throw new Error(`site: unknown interface type ${JSON.stringify(t)} in src/contracts.json`);
}
export function knownContracts() {
  const d = JSON.parse(readFileSync(join(REPO, 'src/contracts.json'), 'utf8'));
  const [mainnet] = d.boot;
  const n = Object.keys(d.contracts).length;
  if (n !== siteFigures().knownContracts) throw new Error('site: src/contracts.json changed during the build');
  const out = [
    `The ${n} contracts that Lucid knows without their source: the boot contracts and the sBTC contracts. A project calls them with no dependency to declare, and the editor completes their functions. From [src/contracts.json](${github('src/contracts.json')}), which the compiler embeds: names and types only.`,
    '', generated('the table of the compiler, src/contracts.json'), '',
  ];
  for (const [id, c] of Object.entries(d.contracts)) {
    const full = id.includes('.') ? id : `${mainnet}.${id}`;
    const pub = c.functions.filter(f => f.access === 'public');
    const ro = c.functions.filter(f => f.access === 'read_only');
    const sig = f => `${snake(f.name)}(${f.args.map(a => `${snake(a.name)}: ${lucidType(a.type)}`).join(', ')}): ${lucidType(f.outputs.type)}`;
    const list = fs => `<ul class="lx-sigs">${fs.map(f => `<li><code>${esc(sig(f))}</code></li>`).join('')}</ul>`;
    const tokens = c.fungible_tokens.length ? `, tokens ${c.fungible_tokens.map(t => '`' + snake(t.name) + '`').join(', ')}` : '';
    out.push(`## \`${snake(id.split('.').pop())}\``, '', `\`${full}\`: ${pub.length} public and ${ro.length} read-only functions${tokens}.`, '',
      `<details><summary>Public functions (${pub.length})</summary>${list(pub)}</details>`, '',
      `<details><summary>Read-only functions (${ro.length})</summary>${list(ro)}</details>`, '');
  }
  return { title: 'Known contracts', description: 'The boot and sBTC contracts that Lucid knows by their interface, generated from the compiler.', body: out.join('\n') };
}
