// Build-time highlighting for the free pages, with the grammars and themes of the documentation's
// code blocks (lib/palette.mjs). Each block carries both themes as CSS variables.
import { createHighlighter } from 'shiki';
import { clarityGrammar, lucidDark, lucidGrammar, lucidLight } from './palette.mjs';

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
