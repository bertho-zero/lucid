// The documentation for agents, from `lucidc docs export`, the pages that the compiler holds:
// beside each page of the site, its Markdown (`/docs/storage/index.md`, which the page names in
// its head); llms.txt, the map of those files (llmstxt.org, v2.1); llms-full.txt, every page for
// writing, building and auditing a contract in one file; docs-index.json, the pages for the
// compiler for WebAssembly to search. Written into src/generated/agents/,
// which the build copies into dist/ (astro.config.mjs). The export is checked against the site
// first: the same pages, at the same routes. And the tools that the pages register with WebMCP
// (step 22i), as the compiler for WebAssembly gives them (`webTools`).
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { BUILT, DOCS_INDEX, mapLink, NAVIGATION, rewriteMarkdown } from './curation.mjs';
import { DOCS, LUCID_WASM, LUCIDC, SITE, SITE_URL } from './paths.mjs';
import { load } from '../../wasm/lucidc.mjs';

export const AGENTS = join(SITE, 'src', 'generated', 'agents');
// The Markdown of a route: `/docs/storage/` has `/docs/storage/index.md`.
export const markdownOf = route => `${route}index.md`;

export function exportDocs() {
  if (!existsSync(LUCIDC)) throw new Error(`site: ${LUCIDC} not found: build the compiler first (cargo build --release --locked), or set LUCIDC`);
  const docs = JSON.parse(execFileSync(LUCIDC, ['docs', 'export'], { encoding: 'utf8', maxBuffer: 1 << 26 }));
  if (docs.schema !== 1 || docs.type !== 'docs-export') throw new Error('site: `lucidc docs export` gave no export of schema 1');
  if (docs.site !== SITE_URL) throw new Error(`site: the compiler places the site at ${docs.site}, not ${SITE_URL}`);
  // Each page of docs/ that the site builds is a page of the compiler at the same route, and each
  // page of the compiler with a route is built.
  const routes = new Map(NAVIGATION.flatMap(g => g.items).map(i => [i.route, i]));
  for (const page of BUILT.filter(p => p !== DOCS_INDEX && p.file)) {
    const exported = docs.pages.find(p => `${p.id}.md` === page.file);
    if (!exported) throw new Error(`site: docs/${page.file} is built but not in \`lucidc docs export\`: add it to src/manual/mod.rs`);
    if (exported.route !== page.route) throw new Error(`site: docs/${page.file} is at ${page.route}, and at ${exported.route} for the compiler (src/manual/mod.rs)`);
  }
  for (const p of docs.pages.filter(p => p.route)) {
    if (!routes.has(p.route)) throw new Error(`site: \`lucidc docs export\` places ${p.id} at ${p.route}, which the site does not build`);
  }
  return docs;
}

// The pages, written; what each page of the site names in its head, by route.
export function writeAgents(docs, extra) {
  const pages = [
    ...docs.pages.filter(p => p.route).map(p => ({ route: p.route, title: p.title, note: p.note, scope: p.scope, group: p.group, markdown: p.markdown, from: `${p.id}` })),
    { route: DOCS_INDEX.route, title: 'Lucid documentation', markdown: readFileSync(join(DOCS, DOCS_INDEX.file), 'utf8'), from: 'README' },
    ...extra,
  ];
  const withMarkdown = new Set(pages.filter(p => p.markdown !== null).map(p => p.route));
  // A link of a page, absolute: a page of the site by its Markdown, the rest as the site links it.
  const absolute = (href, page) => {
    if (/^(https?:|mailto:)/.test(href)) return href;
    if (href.startsWith('#')) return SITE_URL + markdownOf(page.route).slice(1) + href;
    const mapped = mapLink(href, '/', `the Markdown of ${page.route}`);
    if (/^(https?:|mailto:)/.test(mapped)) return mapped;
    const [path, hash] = mapped.split('#');
    const route = '/' + path;
    return SITE_URL + (withMarkdown.has(route) ? markdownOf(route).slice(1) : path) + (hash !== undefined ? '#' + hash : '');
  };
  for (const page of pages.filter(p => p.markdown !== null)) {
    const file = join(AGENTS, markdownOf(page.route));
    mkdirSync(dirname(file), { recursive: true });
    page.published = rewriteMarkdown(page.markdown, href => absolute(href, page)).replace(/\n*$/, '\n');
    writeFileSync(file, page.published);
  }
  writeFileSync(join(AGENTS, 'llms.txt'), llms(docs, pages));
  // The documentation that the compiler for WebAssembly searches and reads, which it does not hold:
  // the pages and groups of the export, given to its `docsLoad` (wasm/lucidc.mjs).
  writeFileSync(join(AGENTS, 'docs-index.json'), JSON.stringify({ ...docs, sections: undefined }));
  writeFileSync(join(AGENTS, 'llms-full.txt'), full(docs, pages));
  const head = new Map(pages.filter(p => p.markdown !== null).map(p => [p.route, [
    { tag: 'link', attrs: { rel: 'alternate', type: 'text/markdown', href: `/lucid${markdownOf(p.route)}` } },
    { tag: 'link', attrs: { rel: 'describedby', href: '/lucid/llms.txt' } },
  ]]));
  return { head, pages };
}

const SUMMARY = 'Lucid is a language for Stacks smart contracts that compiles to readable Clarity. It is newer than most models: write Lucid as these pages show it, not Clarity, Solidity or Rust.';

// llms.txt: the groups of the documentation, each page by its Markdown, with what it holds; the
// pages about the project last.
function llms(docs, pages) {
  const byRoute = new Map(pages.map(p => [p.route, p]));
  const out = [
    '# Lucid', '', `> ${SUMMARY}`, '', `Base URL: ${SITE_URL}`, '',
    `Each link is the Markdown of a page of the site, for Lucid ${docs.version}. [llms-full.txt](llms-full.txt) holds the pages for writing, building and auditing a contract in one file. With \`lucidc\` installed, \`lucidc docs search QUERY\` and \`lucidc docs read ID\` search and read the same pages for its version.`,
    '', `Each HTML page of the site registers tools with WebMCP for the agent of a browser: the documentation searched and read, Lucid checked and formatted, Clarity converted, the files of a template, a link to the playground; the playground adds tools that open, import, edit and run its project ([Agents](${markdownOf('/docs/agents/').slice(1)}#on-the-site)).`,
  ];
  const line = page => `- [${page.title}](${markdownOf(page.route).slice(1)})${page.note ? `: ${page.note}` : ''}`;
  for (const group of docs.groups) {
    out.push('', `## ${group.title}`, '');
    for (const id of group.pages) {
      const p = docs.pages.find(x => x.id === id);
      if (p.route) out.push(line(byRoute.get(p.route)));
    }
    // The reference pages that the site generates from the compiler, after those of the compiler.
    if (group.title === 'Reference') for (const p of pages.filter(x => x.extra)) out.push(p.markdown === null ? `- [${p.title}](${p.route.slice(1)}): ${p.note}` : line(p));
  }
  return out.join('\n') + '\n';
}

// llms-full.txt: the pages for writing, building and auditing a contract, in the order of the
// documentation, each after the address of its page.
function full(docs, pages) {
  const byRoute = new Map(pages.map(p => [p.route, p]));
  const out = [`# Lucid ${docs.version}: the documentation`, '', `> ${SUMMARY}`, '', `Base URL: ${SITE_URL}`, ''];
  for (const group of docs.groups) {
    for (const id of group.pages) {
      const p = docs.pages.find(x => x.id === id);
      if (!p.route || p.scope !== 'user') continue;
      out.push('---', '', `Source: ${SITE_URL}${p.route.slice(1)}`, '', byRoute.get(p.route).published.trimEnd(), '');
    }
  }
  return out.join('\n');
}

// The tools of an agent that the pages register with WebMCP (src/webmcp/), as the module's `tools()`
// gives them: its mapping of the table (src/tools.json, src/tools.rs), so that the page's
// definitions are the module's, and a page loads no module to register them. Those of every page,
// with the paths of the empty project, which `lucid_playground_link` writes its files over; those
// of the playground's page apart, which the other pages do not carry.
export async function webTools(generated, playground) {
  const lucidc = await load(readFileSync(LUCID_WASM));
  const { tools, playground: own, page } = lucidc.tools();
  const empty = playground.examples.find(e => e.key === 'example=empty');
  if (!empty) throw new Error('site: the playground has no example=empty, over which lucid_playground_link writes its files');
  const handled = new Set(page);
  for (const t of own) if (!handled.has(t.name)) throw new Error(`site: ${t.name}, a tool of the playground, is not run by the page`);
  // The templates and the examples that lucid_playground_open names are those of the select.
  const opening = own.find(t => t.name === 'lucid_playground_open')?.inputSchema.properties ?? {};
  for (const kind of ['template', 'example']) {
    const named = JSON.stringify(opening[kind]?.enum ?? []), listed = JSON.stringify(playground.examples.filter(e => e.kind === kind).map(e => e.slug));
    if (named !== listed) throw new Error(`site: lucid_playground_open names the ${kind}s ${named} in src/tools.json, the playground has ${listed}`);
  }
  writeFileSync(join(generated, 'webmcp-site.json'), JSON.stringify({ tools, page: page.filter(n => tools.some(t => t.name === n)), empty: { key: empty.key, paths: Object.keys(empty.files) } }));
  writeFileSync(join(generated, 'webmcp-playground.json'), JSON.stringify({ tools: own }));
}
