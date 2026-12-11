// Build-time highlighting for the free pages and the known contracts, with the grammars and themes
// of the documentation's code blocks (lib/palette.mjs). Each block carries both themes as CSS
// variables; `tokens` gives the concept of each token instead.
import { createHighlighter } from 'shiki';
import { clarityGrammar, concepts, lucidDark, lucidGrammar, lucidLight, oklchToHex } from './palette.mjs';

let highlighter = null;
const get = () => (highlighter ??= createHighlighter({
  themes: [lucidLight, lucidDark],
  langs: [lucidGrammar(), clarityGrammar(), 'bash', 'toml', 'lua', 'json', 'text'],
}));
const options = lang => ({ lang, themes: { light: 'lucid-light', dark: 'lucid-dark' }, defaultColor: false });

// A whole block: <pre class="shiki lx-code">…</pre>.
export async function block(code, lang) {
  return (await get()).codeToHtml(code.replace(/\n+$/, ''), options(lang)).replace('<pre class="shiki', '<pre class="shiki lx-code');
}

// One HTML string per line, the block tokenised as a whole so that constructs that span lines stay right.
export async function lines(code, lang) {
  const html = await block(code, lang);
  const inner = html.slice(html.indexOf('<code>') + 6, html.lastIndexOf('</code>'));
  return inner.split('\n').map(l => l.replace(/^<span class="line">/, '').replace(/<\/span>$/, ''));
}

// The tokens of each line, each with the concept of the palette that colours it (`keyword`, `type`,
// `fg`…): for a long listing that sets the colours once rather than on every token.
export async function tokens(code, lang) {
  const concept = new Map();
  for (const [name, light] of Object.entries(concepts.light)) {
    const key = `${oklchToHex(...light)}|${oklchToHex(...concepts.dark[name])}`.toUpperCase();
    if (!concept.has(key)) concept.set(key, name);
  }
  const { tokens } = (await get()).codeToTokens(code.replace(/\n+$/, ''), options(lang));
  return tokens.map(line => line.map(t => {
    const name = concept.get(`${t.htmlStyle['--shiki-light']}|${t.htmlStyle['--shiki-dark']}`.toUpperCase());
    if (!name) throw new Error(`site: a colour that lib/palette.mjs does not name: ${JSON.stringify(t.htmlStyle)}`);
    return { text: t.content, concept: name };
  }));
}

// Wraps the characters [from, to) of a highlighted line in a span, across the token spans.
export function wrapColumns(html, from, to, cls) {
  let pos = 0, out = '';
  for (const part of html.split(/(<[^>]+>)/)) {
    if (part.startsWith('<')) { out += part; continue; }
    const chars = [...part.matchAll(/&[a-z#0-9]+;|[\s\S]/g)].map(m => m[0]);
    const a = Math.max(from - pos, 0), b = Math.min(to - pos, chars.length);
    out += a < b ? chars.slice(0, a).join('') + `<span class="${cls}">` + chars.slice(a, b).join('') + '</span>' + chars.slice(b).join('') : part;
    pos += chars.length;
  }
  return out;
}
