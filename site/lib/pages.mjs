// The free pages as HTML: home, why, the examples and editors (the playground is its own page,
// src/pages/playground.astro). The Astro pages of
// src/pages insert them; their data comes from lib/pagedata.mjs, their text from lib/copy.mjs with
// its figures filled (lib/figures.mjs). Every link is a route of the site under its base, or the
// repository on GitHub at the ref being built.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import * as rawCopy from './copy.mjs';
import { exampleRoute, github } from './curation.mjs';
import { fillDeep, primitives, siteFigures, warnings } from './figures.mjs';
import { SITE, SITE_URL } from './paths.mjs';
import { excerpt } from './exchange.mjs';
import { playgroundLink } from './playground.mjs';
import { FAMILIES } from './reference.mjs';

const { editors, examplesPage, home, imports, why } = fillDeep({ ...rawCopy });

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

// An agent and `lucidc mcp` (lib/exchange.mjs): each step, what the agent does, the Lucid it
// writes, its call, then the part of the result that the step is about. A line of JSON keeps its
// indent as a hanging one, so that a long string wraps under itself.
function jsonLines(lines, L) {
  const token = ([kind, text, hot]) => kind === 'u'
    ? `<a class="j-u${hot ? ' j-h' : ''}" href="${esc(L.url('/' + JSON.parse(text).slice(SITE_URL.length)))}">${esc(text)}</a>`
    : `<span class="j-${kind}${hot ? ' j-h' : ''}">${esc(text)}</span>`;
  return lines.map(tokens => {
    const text = tokens.map(t => t[1]).join('');
    const indent = text.length - text.trimStart().length;
    let cut = indent;
    const rest = tokens.flatMap(([k, t, hot]) => { const n = Math.min(cut, t.length - t.trimStart().length); cut -= n; const s = t.slice(n); return s ? [[k, s, hot]] : []; });
    return `<span class="lx-xchg__j" style="--i:${indent}">${rest.map(token).join('')}</span>`;
  }).join('');
}
function exchangeFigure(d, L) {
  const x = d.exchange, a = home.agents;
  if (!x.search.version || ![x.search.results[0], ...x.first.diagnostics].every(g => g.url?.startsWith(SITE_URL))) throw new Error('site: the exchange of the home has no version, or a url outside the site (lib/exchange.mjs)');
  const call = (name, args) => `<p class="lx-xchg__call"><code><span class="lx-xchg__tool">${esc(name)}</span> ${jsonLines([args], L)}</code></p>`;
  const result = (r, kind, state) => `<div class="lx-xchg__band lx-xchg__band--result">
          <p class="lx-xchg__label"><span>lucidc mcp</span>${state ?? ''}</p>
          <pre class="lx-xchg__json"><code>${jsonLines(excerpt(r, kind), L)}</code></pre>
        </div>`;
  const state = r => r.warnings
    ? `<span class="lx-xchg__state"><span class="lx-dot lx-dot--warn"></span>${r.warnings} warning${r.warnings > 1 ? 's' : ''}</span>`
    : `<span class="lx-xchg__state"><span class="lx-dot"></span>No warnings</span>`;
  const code = (label, rows) => `<div class="lx-xchg__band lx-xchg__band--code">
          <p class="lx-xchg__label"><span>${esc(x.file)}</span>${label ? `<span>${esc(label)}</span>` : ''}</p>
          <pre class="lx-xchg__code"><code>${rows}</code></pre>
        </div>`;
  const filesArg = [['p', '{'], ['k', '"files"'], ['p', ': {'], ['k', JSON.stringify(x.file)], ['p', ': '], ['x', '…'], ['p', '}}']];
  const written = x.written.map(l => `<span class="line" data-ln="${l.n}">${l.html || ' '}</span>`).join('');
  const added = x.added.map((l, i) => `${i && l.n !== x.added[i - 1].n + 1 ? '<span class="line is-gap" data-ln="">…</span>' : ''}<span class="line is-added" data-ln="${l.n}">${l.html || ' '}</span>`).join('');
  const say = i => `<p class="lx-xchg__say"><span>${L.inline(a.steps[i])}</span></p>`;
  return `<figure class="lx-xchg" aria-label="${esc(a.head)}">
      <div class="lx-xchg__frame">
        <div class="lx-xchg__head"><strong>${esc(a.head)}</strong><span>lucidc ${esc(x.search.version)}</span></div>
        <ol class="lx-xchg__steps" role="list">
          <li>${say(0)}
            ${call('lucid_docs_search', [['p', '{'], ['k', '"query"'], ['p', ': '], ['s', JSON.stringify(x.query)], ['p', '}']])}
            ${result(x.search, 'search')}</li>
          <li>${say(1)}
            ${code('', written)}
            ${call('lucid_check', filesArg)}
            ${result(x.first, 'check', state(x.first))}</li>
          <li>${say(2)}
            ${code(`${x.added.length} lines added`, added)}
            ${call('lucid_check', filesArg)}
            ${result(x.second, 'check', state(x.second))}</li>
        </ol>
      </div>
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

// What `lucidc import` gives on the families of mainnet (docs/mainnet.md, lib/figures.mjs), on the
// home: one bar, its parts in proportion, then each part with its share. The list carries the figures; the
// bar, which repeats them, is hidden from assistive technology.
function importBar(L) {
  const m = siteFigures().mainnet;
  const parts = imports.parts.map(p => ({ ...p, ...m[p.key] }));
  const bar = parts.filter(p => Number(p.families) > 0).map(p => `<span class="lx-share__part is-${p.key}" style="--share:${p.families}"></span>`).join('');
  const keys = parts.map(p => `<li class="is-${p.key}"><span class="lx-share__swatch" aria-hidden="true"></span><strong>${p.families}&nbsp;%</strong> <span>${L.inline(p.text)}${p.more ? ` <small>(${esc(p.more)})</small>` : ''}</span></li>`).join('');
  return `<figure class="lx-share">
      <p class="lx-share__label">${esc(imports.label)}</p>
      <div class="lx-share__bar" aria-hidden="true">${bar}</div>
      <ul class="lx-share__keys">${keys}</ul>
      <figcaption>${L.inline(imports.caption)} <a href="${L.url(imports.link.href)}">${esc(imports.link.text)}</a></figcaption>
    </figure>`;
}

// A function of a contract of the corpus and the Lucid that `lucidc import` wrote for it
// (lib/imported.mjs), one pane above the other: their lines, and the import's notes more so, are
// too long to face each other. Each pane keeps the line numbers of its file.
function conversion(d, L) {
  const c = d.conversion, f = why.reason.figure;
  const pane = (name, file, ls) => `<section class="lx-convert__pane" aria-label="${esc(name)}">
        <div class="lx-convert__head"><strong>${esc(name)}</strong> <span>${esc(file)}</span></div>
        <pre class="lx-convert__code"><code>${ls.map(l => `<span class="line${l.note ? ' is-note' : ''}" data-ln="${l.n}">${l.html || ' '}</span>`).join('')}</code></pre>
      </section>`;
  return `<figure class="lx-convert">
      <div class="lx-convert__frame">
      ${pane(f.panes.clarity.replace('$v', c.clarityVersion), c.original, c.clarity)}
      ${pane(f.panes.lucid, `${c.name}/${c.file}`, c.lucid)}
      </div>
      <figcaption>${L.inline(f.caption)}</figcaption>
    </figure>`;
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
  return `<figure class="lx-cov not-content"><div class="lx-cov__cells" role="img" aria-label="${esc(label)}">${cells}</div><figcaption><p>One square per primitive of Clarity 7, by family; a hatched square is an alias.</p><ul class="lx-cov__keys">${keys}<li><span class="lx-px is-alias" aria-hidden="true"></span>Alias <small>${aliases}</small></li></ul></figcaption></figure>`;
}

// --------------------------------------------------------------------------- pages

export function homeHtml(d, base) {
  const L = linker(base);
  const ed = home.editor, ag = home.agents, pr = home.proof, sh = home.showcase, cl = home.closing;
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

  <section class="lx-band lx-agents" aria-labelledby="h-agents">
    <div class="lx-wrap">
      <div class="lx-head2"><h2 id="h-agents" class="lx-h2">${esc(ag.title)}</h2><p class="lx-lede">${L.inline(ag.lede)}</p></div>
      <div class="lx-agents__grid">
        <div class="lx-agents__ways">
          ${ag.ways.map(w => `<div class="lx-agents__way">
            <h3>${esc(w.title)}</h3>
            ${w.cmd ? cmd(w.cmd) : ''}
            <p>${L.inline(w.text)}</p>
          </div>`).join('')}
          <a class="lx-go" href="${L.url(ag.link.href)}">${esc(ag.link.text)}</a>
        </div>
        ${exchangeFigure(d, L)}
      </div>
    </div>
  </section>

  <section class="lx-band lx-band--paper" aria-labelledby="h-examples">
    <div class="lx-wrap">
      <div class="lx-head2"><h2 id="h-examples" class="lx-h2">${esc(sh.title)}</h2><p class="lx-lede">${L.inline(sh.lede)}</p></div>
      <div class="lx-cards lx-cards--three">${picks.map(e => card(e, L)).join('')}</div>
      <a class="lx-go" href="${L.url(sh.link.href)}">${esc(sh.link.text)}</a>
    </div>
  </section>

  <section class="lx-band lx-band--short lx-proof" aria-labelledby="h-proof">
    <div class="lx-wrap">
      <div class="lx-head2"><h2 id="h-proof" class="lx-h2">${esc(pr.title)}</h2><p class="lx-lede">${L.inline(pr.lede)}</p></div>
      ${importBar(L)}
      <p class="lx-proof__same">${L.inline(pr.same)} <a class="lx-go" href="${L.url(pr.sameLink.href)}">${esc(pr.sameLink.text)}</a></p>
      <p class="lx-proof__line"><span>${esc(pr.sentence)}</span> ${pr.links.map(k => `<a class="lx-go" href="${L.url(k.href)}">${esc(k.text)}</a>`).join(' ')}</p>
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
        <div class="lx-actions">${L.btn(cl.try.action)}</div>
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

// Why Lucid exists: Clarity as a target, what writing it by hand costs, what Lucid does about it,
// then a contract of the corpus beside the Lucid that lucidc import writes for it, which shows both.
// Each defect named is one that a warning of lucidc flags: a name that is no longer a warning fails
// the build, and the link goes to its section of Warnings.
function reason(d, L) {
  const r = why.reason, known = new Set(warnings().map(w => w.name));
  for (const d of r.defects) if (!known.has(d.warning)) throw new Error(`site: Why Lucid names the warning ${d.warning}, which lucidc does not have: update lib/copy.mjs`);
  const defects = `<ul class="lx-reason__defects">${r.defects.map(d => `<li><span>${L.inline(d.text)}</span> <a href="${L.url(`/docs/warnings/#${d.warning}`)}"><code>warning[${esc(d.warning)}]</code></a></li>`).join('')}</ul>`;
  return `<section class="lx-section lx-reason" aria-labelledby="reason">
      <header><h2 id="reason">${esc(r.title)}</h2></header>
      <div class="lx-reason__body">${r.points.map((p, i) => `<p><strong>${esc(p.lead)}</strong> ${L.inline(p.text)}</p>${i === 1 ? defects : ''}`).join('')}</div>
      ${conversion(d, L)}
    </section>`;
}

export function whyHtml(d, base) {
  const L = linker(base);
  return `<div class="lx lx-why">
  <section class="lx-night lx-hero2 lx-hero2--page">
    <div class="lx-wrap lx-hero2__text"><h1>${esc(why.heading)}</h1><p class="lx-hero2__lede">${esc(why.lede)}</p></div>
  </section>
  <div class="lx-wrap">
    ${reason(d, L)}
    <section class="lx-section" aria-labelledby="never">
      <header><h2 id="never">${esc(why.never.title)}</h2><p>${L.inline(why.never.text)}</p></header>
      <div class="lx-prose">
        <table class="lx-table lx-table--stack"><thead><tr><th scope="col">Proposed</th><th scope="col">Why not</th></tr></thead>
        <tbody>${d.rejected.map(r => `<tr><td>${L.inline(r[0])}</td><td>${L.inline(r[1])}</td></tr>`).join('')}</tbody></table>
        <p>${L.inline(why.never.after)}</p>
      </div>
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
  <section class="lx-night lx-closing lx-closing--page" aria-labelledby="h-try">
    <div class="lx-wrap">
      <h2 id="h-try" class="lx-h2">${esc(why.closing.title)}</h2>
      <p class="lx-lede">${esc(why.closing.text)}</p>
      <div class="lx-actions">${why.closing.actions.map(L.btn).join('')}</div>
    </div>
  </section>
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

// The data of the playground, which lib/sync.mjs writes before Astro builds the pages.
const playground = () => (playground.data ??= JSON.parse(readFileSync(join(SITE, 'src', 'generated', 'playground.json'), 'utf8')));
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
          <a class="lx-btn lx-btn--primary" href="${esc(L.url('/playground/') + playgroundLink(playground(), e.slug))}">Open in the playground</a>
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
