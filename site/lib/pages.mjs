// The free pages as HTML: home, why, the examples, editors and the playground. The Astro pages of
// src/pages insert them; their data comes from lib/pagedata.mjs, their text from lib/copy.mjs with
// its figures filled (lib/figures.mjs). Every link is a route of the site under its base, or the
// repository on GitHub at the ref being built.
import * as rawCopy from './copy.mjs';
import { exampleRoute, github } from './curation.mjs';
import { fillDeep, primitives } from './figures.mjs';
import { FAMILIES } from './reference.mjs';

const { editors, examplesPage, home, playground, why } = fillDeep({ ...rawCopy });

const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

// The links of a page: a route of the site (`/docs/x/`) under the base, `repo:path` on GitHub.
export function linker(base) {
  const b = base.replace(/\/?$/, '/');
  const url = to => (to.startsWith('repo:') ? github(to.slice(5)) : to.startsWith('/') ? b + to.slice(1) : to);
  // Inline syntax of the copy: `code`, [text](url), **strong**.
  const inline = s => esc(s)
    .replace(/`([^`]+)`/g, (_, c) => `<code>${c}</code>`)
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    .replace(/\[([^\]]+)\]\(([^)]+)\)/g, (_, t, u) => `<a href="${url(u)}">${t}</a>`);
  const btn = a => `<a class="lx-btn ${a.primary ? 'lx-btn--primary' : 'lx-btn--secondary'}" href="${url(a.link)}">${esc(a.text)}</a>`;
  return { url, inline, btn };
}
const cmd = c => `<div class="lx-cmd"><code>${esc(c)}</code><button class="lx-copy" type="button" data-copy="${esc(c)}">Copy</button></div>`;
const numberedLines = ls => ls.map(l => `<span class="line" data-ln="${l.n}">${l.html || ' '}</span>`).join('');

// --------------------------------------------------------------------------- pieces

// Two panes of the same frame, aligned at the top, each with its own line numbers.
function facing(d) {
  const pane = (name, file, ls) => `<section class="lx-pane2" aria-label="${name}">
      <div class="lx-facing__head"><strong>${name}</strong><span>${file}</span></div>
      <pre class="lx-pane2__code"><code>${numberedLines(ls)}</code></pre>
    </section>`;
  return `<figure class="lx-spread"><div class="lx-facing2">
      ${pane('Lucid', 'examples/Token.luc', d.hero.lucid)}
      ${pane('Clarity', 'examples/clarity/token.clar', d.hero.clarity)}
    </div></figure>`;
}

// The editor as the developer sees it: the warning on hover (home), or the completion (editors).
function editorWindow(d, L, { completion = false } = {}) {
  if (completion) {
    const c = d.completion;
    const ls = c.lines.map((l, i) => `<span class="line" data-ln="${c.first + i}">${l || ' '}${i === c.row ? '<span class="lx-caret" aria-hidden="true"></span>' : ''}</span>`).join('');
    const items = c.items.map((it, i) => `<li${i === 0 ? ' class="is-active"' : ''}><span class="lx-ci" aria-hidden="true">ƒ</span><code>${esc(it.label)}</code><small>${esc(it.detail)}</small></li>`).join('');
    return `<figure class="lx-window lx-window--complete" aria-label="Completion in an editor">
      <div class="lx-window__bar"><span class="lx-window__tab">Token.luc</span><span class="lx-window__state">Lucid</span></div>
      <div class="lx-window__body"><pre class="lx-window__code"><code>${ls}</code></pre>
        <div class="lx-pop lx-complete" style="--row:${c.row + 1};--col:${c.column}"><ul>${items}</ul></div></div>
      <figcaption>${L.inline(editors.completionNote)}</figcaption>
    </figure>`;
  }
  const e = d.editor, s = e.shown;
  const ls = e.lines.map((l, i) => `<span class="line${i + 1 === s.line ? ' is-diag' : ''}" data-ln="${i + 1}">${l || ' '}</span>`).join('');
  return `<figure class="lx-window" aria-label="A warning in an editor">
    <div class="lx-window__bar"><span class="lx-window__tab">${esc(e.file)}</span><span class="lx-window__state"><span class="lx-dot lx-dot--warn"></span>${e.count} warnings</span></div>
    <div class="lx-window__body"><pre class="lx-window__code"><code>${ls}</code></pre>
      <div class="lx-pop lx-hover" style="--row:${s.line};--col:${s.column - 1}">
        <p class="lx-pop__title"><span class="lx-sev">warning</span> <code>${esc(s.name)}</code></p>
        <p>${L.inline(s.message)}</p>
      </div></div>
    <figcaption>${L.inline(home.editor.note)}</figcaption>
  </figure>`;
}

function card(e, L) {
  return `<article class="lx-card">
    <div class="lx-card__code${e.previewLong ? ' is-long' : ''}" aria-hidden="true">${e.previewHtml}</div>
    <div class="lx-card__body">
      <h3><a href="${L.url(e.route)}">${esc(e.name)}</a></h3>
      <p>${L.inline(e.description)}</p>
      <ul class="lx-tags">${e.tags.map(t => `<li>${L.inline(t)}</li>`).join('')}</ul>
    </div>
  </article>`;
}

// The primitives of Clarity 7, one square each, by family: inserted by lib/sync.mjs into the page
// How Lucid is verified, under « Coverage matrix ». One line, so that Markdown keeps it as one HTML block;
// `not-content` keeps Starlight's prose styles off it.
export function coverageGrid() {
  const all = primitives();
  const families = FAMILIES.map(([title, effects], i) => ({ title, i, entries: all.filter(e => effects.includes(e.effects)).sort((a, b) => a.clarity_name.localeCompare(b.clarity_name)) }));
  const aliases = all.filter(e => e.alias_of).length;
  const cells = families.map(f => f.entries.map(e => `<span class="lx-px f${f.i}${e.alias_of ? ' is-alias' : ''}" title="${esc(`${e.lucid_name ?? e.clarity_name} → ${e.clarity_name}`)}"></span>`).join('')).join('');
  const keys = families.map(f => `<li><span class="lx-px f${f.i}" aria-hidden="true"></span>${esc(f.title)} <small>${f.entries.length}</small></li>`).join('');
  const label = `The ${all.length} primitives of Clarity 7: ${all.length - aliases} with a Lucid form, ${aliases} aliases of one.`;
  return `<figure class="lx-cov not-content"><div class="lx-cov__cells" role="img" aria-label="${esc(label)}">${cells}</div><figcaption><p>One square per primitive of Clarity 7, by family; a hatched square is an alias. Generated from the registry of the compiler at build time.</p><ul class="lx-cov__keys">${keys}<li><span class="lx-px is-alias" aria-hidden="true"></span>Alias <small>${aliases}</small></li></ul></figcaption></figure>`;
}

// --------------------------------------------------------------------------- pages

export function homeHtml(d, base) {
  const L = linker(base);
  const ed = home.editor, pr = home.proof, sh = home.showcase, cl = home.closing;
  const picks = sh.pick.map(n => d.examples.find(e => e.name === n)).filter(Boolean);
  return `<div class="lx lx-home">
  <section class="lx-night lx-hero2">
    <div class="lx-wrap lx-hero2__text">
      <h1>${home.title.map(t => `<span>${esc(t)}</span>`).join(' ')}</h1>
      <p class="lx-hero2__lede">${esc(home.lede)}</p>
      <div class="lx-actions">${home.actions.map(L.btn).join('')}</div>
      <p class="lx-hero2__facts">${esc(home.facts)}</p>
    </div>
    <div class="lx-wrap lx-wrap--wide">${facing(d)}</div>
  </section>

  <section class="lx-band" aria-labelledby="h-editor">
    <div class="lx-wrap lx-duo">
      <div class="lx-duo__text">
        <h2 id="h-editor" class="lx-h2">${esc(ed.title)}</h2>
        <p class="lx-lede">${esc(ed.lede)}</p>
        <ul class="lx-checks">${ed.points.map(p => `<li>${L.inline(p)}</li>`).join('')}</ul>
        <a class="lx-go" href="${L.url(ed.link.href)}">${esc(ed.link.text)}</a>
      </div>
      ${editorWindow(d, L)}
    </div>
  </section>

  <section class="lx-band lx-band--paper" aria-labelledby="h-examples">
    <div class="lx-wrap">
      <div class="lx-head2"><h2 id="h-examples" class="lx-h2">${esc(sh.title)}</h2><p class="lx-lede">${L.inline(sh.lede)}</p></div>
      <div class="lx-cards lx-cards--three">${picks.map(e => card(e, L)).join('')}</div>
      <a class="lx-go" href="${L.url(sh.link.href)}">${esc(sh.link.text)}</a>
    </div>
  </section>

  <section class="lx-band lx-band--short" aria-labelledby="h-proof">
    <div class="lx-wrap">
      <h2 id="h-proof" class="lx-h2">${esc(pr.title)}</h2>
      <ul class="lx-figures">${pr.figures.map(f => `<li><strong>${esc(f.n)}</strong><span>${esc(f.text)}</span></li>`).join('')}</ul>
      <p class="lx-proof__line">${esc(pr.sentence)} <a class="lx-go" href="${L.url(pr.link.href)}">${esc(pr.link.text)}</a></p>
    </div>
  </section>

  <section class="lx-night lx-closing" aria-label="Try Lucid or install it">
    <div class="lx-wrap lx-closing__grid">
      <div class="lx-closing__try">
        <h2 class="lx-h2">${esc(cl.try.title)}</h2>
        <p class="lx-lede">${esc(cl.try.text)}</p>
        <div class="lx-mini" aria-hidden="true">
          <div class="lx-mini__bar"><span>Token.luc</span><span>token.clar</span></div>
          <div class="lx-mini__panes"><div>${d.teaser.lucid}</div><div>${d.teaser.clarity}</div></div>
        </div>
        <div class="lx-actions">${L.btn(cl.try.action)}<p class="lx-placeholder">${esc(cl.try.placeholder)}</p></div>
      </div>
      <div class="lx-closing__install">
        <h2 class="lx-h2">${esc(cl.install.title)}</h2>
        <ol class="lx-steps2">${cl.install.steps.map(st => `<li>
          <span class="lx-steps2__name">${esc(st.name)}</span>
          ${cmd(st.cmd)}
          ${st.placeholder ? `<p class="lx-placeholder">${L.inline(st.placeholder)}</p>` : ''}
        </li>`).join('')}</ol>
        <p class="lx-closing__needs">${esc(cl.install.needs)} <a href="${L.url(cl.install.link.href)}">${esc(cl.install.link.text)}</a></p>
      </div>
    </div>
  </section>
</div>`;
}

export function whyHtml(d, base) {
  const L = linker(base);
  return `<div class="lx">
  <section class="lx-night lx-hero2 lx-hero2--page">
    <div class="lx-wrap lx-hero2__text"><h1>${esc(why.heading)}</h1><p class="lx-hero2__lede">${esc(why.lede)}</p></div>
  </section>
  <div class="lx-wrap">
    <section class="lx-section" aria-labelledby="adds">
      <header><h2 id="adds">${esc(why.adds.title)}</h2><p>${esc(why.adds.text)}</p></header>
      <div class="lx-prose">
        <table class="lx-table lx-table--pairs"><thead><tr><th scope="col">Lucid</th><th scope="col">Clarity</th></tr></thead>
        <tbody>${d.pairs.map(r => `<tr><td><code>${esc(r.lucid)}</code></td><td><code>${esc(r.clarity)}</code></td></tr>`).join('')}</tbody></table>
        <ul>${why.adds.tools.map(t => `<li>${L.inline(t)}</li>`).join('')}</ul>
      </div>
    </section>
    <section class="lx-section" aria-labelledby="never">
      <header><h2 id="never">${esc(why.never.title)}</h2><p>${L.inline(why.never.text)}</p></header>
      <table class="lx-table"><thead><tr><th scope="col">Proposed</th><th scope="col">Why not</th></tr></thead>
      <tbody>${d.rejected.map(r => `<tr><td>${L.inline(r[0])}</td><td>${L.inline(r[1])}</td></tr>`).join('')}</tbody></table>
    </section>
    <section class="lx-section" aria-labelledby="clarinet">
      <header><h2 id="clarinet">${esc(why.clarinet.title)}</h2></header>
      <div class="lx-prose"><p>${L.inline(why.clarinet.text)}</p></div>
    </section>
    <section class="lx-section" aria-labelledby="the-evidence">
      <header><h2 id="the-evidence">${esc(why.evidence.title)}</h2><p>${L.inline(why.evidence.text)}</p></header>
      <ul class="lx-ledger">${why.evidence.rows.map(r => `<li><h3>${esc(r.claim)}</h3><p>${L.inline(r.measure)}</p><a href="${L.url(r.href)}">${esc(r.where)}</a></li>`).join('')}</ul>
    </section>
    <section class="lx-section" aria-labelledby="limits">
      <header><h2 id="limits">${esc(why.limits.title)}</h2></header>
      <ul class="lx-limits">${why.limits.rows.map(t => `<li>${L.inline(t)}</li>`).join('')}</ul>
    </section>
  </div>
</div>`;
}

function examplesNav(d, L, current) {
  const groups = [...new Set(d.examples.map(e => e.group))];
  return `<nav class="lx-exnav" aria-label="Examples">
    <a class="lx-exnav__all"${current ? '' : ' aria-current="page"'} href="${L.url('/examples/')}">All examples</a>
    ${groups.map(g => `<p>${esc(g)}</p><ul>${d.examples.filter(e => e.group === g).map(e => `<li><a href="${L.url(e.route)}"${e.slug === current ? ' aria-current="page"' : ''}>${esc(e.name)}</a></li>`).join('')}</ul>`).join('')}
  </nav>`;
}

export function examplesHtml(d, base) {
  const L = linker(base);
  const groups = [...new Set(d.examples.map(e => e.group))];
  return `<div class="lx">
  <header class="lx-pagehead"><div class="lx-wrap"><h1>${esc(examplesPage.title)}</h1><p>${L.inline(examplesPage.lede)}</p></div></header>
  <div class="lx-wrap lx-exlayout">
    ${examplesNav(d, L, null)}
    <div>${groups.map(g => `<section class="lx-exgroup"><h2>${esc(g)}</h2><div class="lx-cards">${d.examples.filter(e => e.group === g).map(e => card(e, L)).join('')}</div></section>`).join('')}</div>
  </div>
</div>`;
}

export function exampleHtml(d, base, slug) {
  const L = linker(base);
  const e = d.examples.find(x => x.slug === slug);
  return `<div class="lx lx-example">
  <div class="lx-wrap lx-exlayout">
    ${examplesNav(d, L, slug)}
    <div>
      <header class="lx-exhead">
        <h1>${esc(e.name)}</h1>
        <p>${L.inline(e.description)}</p>
        <div class="lx-actions">
          <a class="lx-btn lx-btn--primary" href="${L.url('/playground/')}">Open in the playground</a>
          <a class="lx-btn lx-btn--secondary" href="${github(e.file)}">Source on GitHub</a>
        </div>
      </header>
      <div class="lx-split">
        <section class="lx-split__pane" aria-label="Lucid source"><div class="lx-facing__head"><strong>Lucid</strong><span>${esc(e.file)}</span></div>${e.lucidHtml}</section>
        <section class="lx-split__pane" aria-label="Clarity output"><div class="lx-facing__head"><strong>Clarity</strong><span>${esc(e.out)}</span></div>${e.clarityHtml}</section>
      </div>
    </div>
  </div>
</div>`;
}
export const exampleRoutes = d => d.examples.map(e => ({ slug: e.slug, name: e.name, description: e.description.replace(/`/g, ''), route: exampleRoute(e.name) }));

export function editorsHtml(d, base) {
  const L = linker(base);
  const e = editors;
  return `<div class="lx">
  <header class="lx-pagehead"><div class="lx-wrap lx-duo lx-duo--head">
    <div><h1>${esc(e.title)}</h1><p>${L.inline(e.lede)}</p>
    <ul class="lx-checks">${e.gives.map(g => `<li>${L.inline(g)}</li>`).join('')}</ul></div>
    ${editorWindow(d, L, { completion: true })}
  </div></header>
  <div class="lx-wrap">
    <div class="lx-editors">${['vscode', 'neovim', 'helix'].map(k => `<section class="lx-editor">
      <h2>${esc(e[k].title)}</h2>
      <p>${L.inline(e[k].text)}</p>
      <div class="lx-editor__code">${d.configs[k]}</div>
      ${e[k].after ? `<p>${L.inline(e[k].after)}</p>` : ''}
    </section>`).join('')}</div>
    <p class="lx-note">${L.inline(e.more)}</p>
  </div>
</div>`;
}

export function playgroundHtml(d, base) {
  const L = linker(base);
  const p = playground;
  return `<div class="lx lx-play">
  <div class="lx-play__bar">
    <h1 class="lx-play__title">${esc(p.title)}</h1>
    <label for="lx-example">Example</label>
    <select id="lx-example" class="lx-select" disabled><option>Token</option></select>
    <span class="lx-status"><span class="lx-dot lx-dot--idle"></span>${esc(p.status)}</span>
  </div>
  <p class="lx-play__note">${L.inline(p.note)}</p>
  <section class="lx-panel" aria-label="Lucid source">
    <div class="lx-panel__head"><span class="lx-tab" aria-selected="true">Token.luc</span><span class="lx-grow"></span><span>Lucid</span></div>
    <div class="lx-panel__body">${d.playground.lucid}</div>
  </section>
  <section class="lx-panel" aria-label="Clarity">
    <div class="lx-panel__head"><span class="lx-tab" aria-selected="true">Clarity</span><span class="lx-grow"></span><span>token.clar</span></div>
    <div class="lx-panel__body">${d.playground.clarity}</div>
  </section>
  <section class="lx-panel" aria-label="Problems">
    <div class="lx-panel__head"><span class="lx-tab" aria-selected="true">Problems</span></div>
    <div class="lx-panel__body lx-empty"><p>The diagnostics of Lucid and of Clarinet will show here.</p></div>
  </section>
  <section class="lx-panel" aria-label="Run in simnet">
    <div class="lx-panel__head"><span class="lx-tab" aria-selected="true">Run in simnet</span></div>
    <div class="lx-panel__body lx-empty"><p>${esc(p.run)}</p></div>
  </section>
</div>`;
}
