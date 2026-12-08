// Code as HTML for the playground: Shiki's fine-grained core with the grammars and the two themes
// of the site's code blocks (lib/palette.mjs, carried by the playground's data: Lucid, Clarity,
// and JSON for the manifest) and its JavaScript regular expression engine, so the colours are
// those of the documentation; any other file is plain text (`text`). Each
// token carries its colour in both themes (--l, --d); the ranges of the diagnostics are
// underlined. The page is rendered with it at build time and in the browser.
import { createHighlighterCoreSync } from 'shiki/core';
import { createJavaScriptRegexEngine } from 'shiki/engine/javascript';

const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

export function highlighter(data) {
  const shiki = createHighlighterCoreSync({
    themes: [data.themes.light, data.themes.dark],
    langs: [data.grammars.lucid, data.grammars.clarity, data.grammars.json],
    engine: createJavaScriptRegexEngine(),
  });
  const themes = { light: data.themes.light.name, dark: data.themes.dark.name };
  const attrs = style => {
    const cls = [style['--shiki-light-font-weight'] === 'bold' && 'b', style['--shiki-light-font-style'] === 'italic' && 'i'].filter(Boolean).join(' ');
    return ` style="--l:${style['--shiki-light']};--d:${style['--shiki-dark']}"${cls ? ` class="${cls}"` : ''}`;
  };
  // The HTML of each line. `marks`: [{line, from, to, kind}], lines from 0, columns in UTF-16
  // code units; an empty range is shown at the end of its line.
  return function lines(code, lang, marks = []) {
    const { tokens } = shiki.codeToTokens(code, { lang, themes, defaultColor: false });
    return tokens.map((row, n) => {
      const here = marks.filter(m => m.line === n);
      let col = 0, html = '';
      for (const token of row) {
        const text = token.content;
        const a = attrs(token.htmlStyle ?? {});
        const cuts = [...new Set([0, text.length, ...here.flatMap(m => [m.from - col, m.to - col]).filter(c => c > 0 && c < text.length)])].sort((x, y) => x - y);
        for (let k = 0; k < cuts.length - 1; k++) {
          const at = col + cuts[k];
          const mark = here.find(m => m.from <= at && at < m.to);
          const inner = esc(text.slice(cuts[k], cuts[k + 1]));
          html += `<span${a}>${mark ? `<span class="pg-mark pg-mark--${mark.kind}">${inner}</span>` : inner}</span>`;
        }
        col += text.length;
      }
      for (const m of here) if (m.from >= col && m.to <= m.from) html += `<span class="pg-mark pg-mark--${m.kind} pg-mark--end"> </span>`;
      return html;
    });
  };
}
