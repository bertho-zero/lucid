// What the free pages show, read from the repository and highlighted at build time. Nothing here
// is typed by hand: the code is the examples' and the guide's, the diagnostic is the one that
// docs/warnings.md shows (and tests/docs.mjs checks against the compiler), the table of refusals is
// PLAN.md's, the Lucid of the conversion of Why Lucid lucidc import's (lib/imported.mjs), the
// exchange of the home lucidc mcp's (lib/exchange.mjs). A source that no longer has what is read
// here fails the build.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { examples } from './examples.mjs';
import { primitives } from './figures.mjs';
import { block, lines, wrapColumns } from './highlight.mjs';
import { REPO, SITE } from './paths.mjs';

const read = f => readFileSync(join(REPO, f), 'utf8');
const need = (v, what) => { if (!v) throw new Error(`site: ${what} not found: update site/lib/pagedata.mjs`); return v; };

// A function of a Lucid source, signature to closing brace, with its first line number.
function lucidFunction(source, name, file) {
  const all = source.split('\n');
  const at = need(all.findIndex(l => new RegExp(`^\\s*(?:public|private|readonly)\\s+fn\\s+${name}\\s*\\(`).test(l)) + 1, `fn ${name} in ${file}`) - 1;
  let depth = 0, opened = false, last = at;
  for (; last < all.length; last++) {
    for (const ch of all[last].replace(/"(?:[^"\\]|\\.)*"/g, '""').replace(/\/\/.*$/, '')) { if (ch === '{') { depth++; opened = true; } else if (ch === '}') depth--; }
    if (opened && depth === 0) break;
  }
  return { first: at + 1, text: all.slice(at, last + 1) };
}
// A top-level form of a Clarity file whose line starts with `head` then a space, a `)` or its end,
// to its closing parenthesis.
function clarityForm(source, head, file) {
  const all = source.split('\n');
  const at = need(all.findIndex(l => l.startsWith(head) && /^(?:\s|\)|$)/.test(l.slice(head.length))) + 1, `${head} in ${file}`) - 1;
  let depth = 0, last = at;
  for (; last < all.length; last++) {
    for (const ch of all[last].replace(/"(?:[^"\\]|\\.)*"/g, '""').replace(/;;.*$/, '')) depth += ch === '(' ? 1 : ch === ')' ? -1 : 0;
    if (depth === 0) break;
  }
  return { first: at + 1, text: all.slice(at, last + 1) };
}
const dedent = text => { const n = Math.min(...text.filter(l => l.trim()).map(l => l.match(/^ */)[0].length)); return text.map(l => l.slice(n)); };
const numbered = async (part, lang) => (await lines(dedent(part.text).join('\n'), lang)).map((html, i) => ({ n: part.first + i, html }));
// The first code block of a language after a heading of a Markdown page.
function blockAfter(text, heading, lang, file) {
  const from = need(text.indexOf(`\n${heading}\n`) + 1, `${heading} in ${file}`);
  const m = need(text.slice(from).match(new RegExp('^```' + lang + '\\n([\\s\\S]*?)\\n```', 'm')), `a ${lang} block after ${heading} in ${file}`);
  return m[1];
}

let cache = null;
export function pageData() {
  cache ??= build();
  return cache;
}

async function build() {
  // The hero: `mint` of the token example, and the Clarity that the compiler wrote for it.
  const token = read('examples/Token.luc'), tokenClar = read('examples/clarity/token.clar');
  const hero = {
    lucid: await numbered(lucidFunction(token, 'mint', 'examples/Token.luc'), 'lucid'),
    clarity: await numbered(clarityForm(tokenClar, '(define-public (mint', 'examples/clarity/token.clar'), 'clarity'),
  };

  // The editor: the program of docs/warnings.md and its warnings, as the page shows them.
  const warnings = read('docs/warnings.md');
  const program = need(warnings.match(/<!-- lucid program (\w+\.luc)\n([\s\S]*?)\n-->\n```text\n([\s\S]*?)\n```/), 'the first program of docs/warnings.md and its warnings');
  const [, file, source, output] = program;
  const diagnostics = [];
  const out = output.split('\n');
  out.forEach((l, i) => {
    const d = l.match(/^\S+\.luc:(\d+):(\d+): warning\[([^\]]+)\]: (.*)$/);
    if (!d) return;
    const caret = need(out[i + 2]?.match(/\|\s*(\^+)\s*$/), `the underline of the warning ${d[3]} in docs/warnings.md`);
    diagnostics.push({ line: +d[1], column: +d[2], name: d[3], message: d[4], width: caret[1].length });
  });
  const shown = need(diagnostics.find(d => d.name === 'unwrap-panic'), 'the warning unwrap-panic in docs/warnings.md');
  const editorLines = await lines(source, 'lucid');
  for (const d of diagnostics) editorLines[d.line - 1] = wrapColumns(editorLines[d.line - 1], d.column - 1, d.column - 1 + d.width, 'lx-squiggle');
  const editor = { file, lines: editorLines, count: diagnostics.length, shown };

  // The completion: `count` and `balance` of the token example, `token.` being typed, and the
  // methods of a fungible token from the registry of the compiler.
  const span = lucidFunction(token, 'count', 'examples/Token.luc');
  const end = lucidFunction(token, 'balance', 'examples/Token.luc');
  const typed = token.split('\n').slice(span.first - 1, end.first - 1 + end.text.length);
  const row = need(typed.findIndex(l => l.includes('token.balance_of(who);')) + 1, 'token.balance_of in examples/Token.luc') - 1;
  typed[row] = typed[row].replace('token.balance_of(who);', 'token.');
  const assets = primitives().filter(e => /^ft-/.test(e.clarity_name) && /^asset\./.test(e.lucid_name ?? ''));
  const completion = {
    first: span.first, lines: await lines(dedent(typed).join('\n'), 'lucid'), row, column: dedent(typed)[row].indexOf('token.') + 6,
    items: assets.map(e => ({ label: e.lucid_name.replace(/^asset\./, ''), detail: e.clarity_name })).sort((a, b) => a.label.localeCompare(b.label)),
  };

  // The examples, each with its source, its Clarity and the function its card shows.
  const exs = [];
  for (const e of examples()) {
    exs.push({
      ...e, lucidHtml: await block(e.lucid, 'lucid'), clarityHtml: await block(e.clarity, 'clarity'),
      previewHtml: await block(e.preview, 'lucid'), previewLong: e.preview.split('\n').length > 8,
    });
  }

  // The configurations of docs/editors.md.
  const editorsPage = read('docs/editors.md');
  const configs = {
    vscode: await block(blockAfter(editorsPage, '## VS Code', 'bash', 'docs/editors.md'), 'bash'),
    neovim: await block(blockAfter(editorsPage, '## Neovim and Helix', 'lua', 'docs/editors.md'), 'lua'),
    helix: await block(blockAfter(editorsPage, '## Neovim and Helix', 'toml', 'docs/editors.md'), 'toml'),
  };

  // The proposals that Lucid refused, and why: the table of PLAN.md.
  const plan = read('PLAN.md');
  const section = need(plan.split('\n## Rejected after review\n')[1], 'the section "Rejected after review" of PLAN.md').split('\n## ')[0];
  const rejected = [...section.matchAll(/^\| (?!Proposal |---)(.+?) \| (.+?) \|$/gm)].map(m => [m[1], m[2]]);
  need(rejected.length, 'the table of "Rejected after review" in PLAN.md');

  // The conversion of Why Lucid: a function of a contract of the corpus as it was written, and as
  // `lucidc import` wrote it at this build (lib/imported.mjs, run by lib/sync.mjs). The lines of the
  // Lucid that the import added to say what to read against the original are marked.
  const importedFile = join(SITE, 'src', 'generated', 'imported.json');
  const imp = JSON.parse(need(existsSync(importedFile) && readFileSync(importedFile, 'utf8'), `${importedFile}: run node lib/sync.mjs first, which writes it`));
  const importedLucid = lucidFunction(imp.lucid, imp.shown.replace(/-/g, '_'), imp.file);
  const isNote = l => /^\s*\/\/ lucidc import: /.test(l);
  const conversion = {
    ...imp,
    clarity: await numbered(clarityForm(read(imp.original), `(define-public (${imp.shown}`, imp.original), 'clarity'),
    lucid: (await numbered(importedLucid, 'lucid')).map((l, i) => ({ ...l, note: isNote(importedLucid.text[i]) })),
  };

  // The exchange of the home: what `lucidc mcp` answered at this build (lib/exchange.mjs, run by
  // lib/sync.mjs). The contract as the agent wrote it, the warning's range underlined; the lines
  // of the fix, highlighted within the contract fixed.
  const exchangeFile = join(SITE, 'src', 'generated', 'exchange.json');
  const ex = JSON.parse(need(existsSync(exchangeFile) && readFileSync(exchangeFile, 'utf8'), `${exchangeFile}: run node lib/sync.mjs first, which writes it`));
  const writtenLines = await lines(ex.sources.written, 'lucid');
  for (const d of ex.first.diagnostics) {
    const { start, end } = d.range;
    if (start.line === end.line) writtenLines[start.line - 1] = wrapColumns(writtenLines[start.line - 1], start.column - 1, end.column - 1, 'lx-squiggle');
  }
  const fixedLines = await lines(ex.sources.fixed, 'lucid');
  const exchange = {
    ...ex,
    written: writtenLines.slice(0, ex.sources.written.replace(/\n$/, '').split('\n').length).map((html, i) => ({ n: i + 1, html })),
    added: ex.sources.added.map(a => ({ n: a.n, html: fixedLines[a.n - 1] })),
  };

  return {
    hero, editor, completion, examples: exs, configs, rejected, conversion, exchange,
    teaser: { lucid: await block(dedent(lucidFunction(token, 'mint', 'examples/Token.luc').text).join('\n'), 'lucid'), clarity: await block(clarityForm(tokenClar, '(define-public (mint', 'examples/clarity/token.clar').text.join('\n'), 'clarity') },
  };
}
