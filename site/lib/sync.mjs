// Prepares the content that Starlight builds, at each build: docs/ is the only copy of the guide,
// so its pages are written into src/content/docs/, a folder that git ignores and that this script
// empties first; then the reference generated from the compiler. Starlight needs a title in the
// frontmatter of each page and links written as routes: the H1 of a page becomes its title, and
// each link becomes a route of the site or a link to GitHub (lib/curation.mjs). Nothing in docs/
// is changed. Then the Markdown of each page, llms.txt and llms-full.txt, from `lucidc docs export`
// (lib/agents.mjs).
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { BUILT, checkCuration, mapLink, relativeUrl, rewriteLine } from './curation.mjs';
import { siteFigures } from './figures.mjs';
import { DOCS, EDIT_BRANCH, GITHUB, SITE, SITE_URL } from './paths.mjs';
import { coverageGrid } from './pages.mjs';
import { importExample } from './imported.mjs';
import { runExchange } from './exchange.mjs';
import { copyClarinet, copyWasm, playgroundData } from './playground.mjs';
import { clarityPrimitives, commandLine, knownContracts, REF_CLOSE, REF_OPEN, warningsTable } from './reference.mjs';
import { exportDocs, webTools, writeAgents } from './agents.mjs';

checkCuration();
// Every figure the site quotes is read here first: a sentence that changed fails the build now.
const figures = siteFigures();

const content = join(SITE, 'src', 'content', 'docs');
rmSync(content, { recursive: true, force: true });
// What the free pages need from the compiler, which Astro does not run: the conversion of Why Lucid,
// a contract of the corpus as `lucidc import` writes it, and the exchange of the home.
const generated = join(SITE, 'src', 'generated');
rmSync(generated, { recursive: true, force: true });
mkdirSync(generated, { recursive: true });
const imported = importExample();
writeFileSync(join(generated, 'imported.json'), JSON.stringify(imported, null, 2) + '\n');
// The exchange of the home between an agent and `lucidc mcp`, as the server answers it.
writeFileSync(join(generated, 'exchange.json'), JSON.stringify(runExchange(), null, 2) + '\n');
// The playground: the compiler for WebAssembly, Clarinet's check, and its data.
copyWasm(join(generated, 'lucidc.wasm'));
copyClarinet(generated);
const playground = await playgroundData();
writeFileSync(join(generated, 'playground.json'), JSON.stringify(playground));
// The tools that the pages register with WebMCP, from the module.
await webTools(generated, playground);
// Astro keeps rendered Markdown in a cache that a change of the code theme does not invalidate.
for (const cache of [join(SITE, '.astro'), join(SITE, 'node_modules', '.astro')]) rmSync(cache, { recursive: true, force: true });

const yaml = s => JSON.stringify(s);
const write = (route, frontmatter, body) => {
  const file = join(content, route.replace(/^\/|\/$/g, '') + '.md');
  mkdirSync(dirname(file), { recursive: true });
  const fm = Object.entries(frontmatter).map(([k, v]) => `${k}: ${typeof v === 'string' ? yaml(v) : JSON.stringify(v)}`).join('\n');
  writeFileSync(file, `---\n${fm}\n---\n\n${body.replace(/^\n+/, '')}`);
};

// The first sentence of the first paragraph, as plain text: the page's description.
function description(lines) {
  const para = [];
  for (const l of lines) {
    if (!l.trim()) { if (para.length) break; continue; }
    if (/^(#|```|<!--|\||-|\*|>|<)/.test(l.trim())) { if (para.length) break; continue; }
    para.push(l.trim());
  }
  const text = para.join(' ').replace(/\[([^\]]+)\]\([^)]*\)/g, '$1').replace(/`([^`]*)`/g, '$1').replace(/\*\*?([^*]+)\*\*?/g, '$1');
  return (text.match(/^.*?[.!?](?=\s|$)/) ?? [text])[0];
}

// The primitives of Clarity 7 as a grid, after the first paragraph of « Coverage matrix »: the figure
// belongs to the page that states the counts, and the site has no second page about verification.
function insertGrid(body) {
  const at = body.indexOf('## Coverage matrix');
  if (at < 0) throw new Error('docs/verification.md: the section « Coverage matrix » not found, where the site inserts the grid of the primitives');
  let end = at + 1;
  while (end < body.length && !body[end].trim()) end++;
  while (end < body.length && body[end].trim()) end++;
  body.splice(end, 0, '', coverageGrid());
}

// The table of the warnings, from the compiler, after the first paragraph of « Warnings »: the site
// has no second page about them. On GitHub the page keeps its own text.
function insertWarnings(body) {
  let start = 0;
  while (start < body.length && !body[start].trim()) start++;
  if (start === body.length || /^(#|```|<!--|\||<)/.test(body[start])) throw new Error('docs/warnings.md: no first paragraph, after which the site inserts the table of the warnings');
  let end = start;
  while (end < body.length && body[end].trim()) end++;
  body.splice(end, 0, '', ...warningsTable());
}

// A source as someone may write it, ```lucid unformatted, and the block after it, its text formatted
// (the docs suite checks the pair): on the site, titled Before and After, the language kept.
function labelFormatted(body) {
  let after = false;
  for (let i = 0; i < body.length; i++) {
    if (/^```lucid unformatted\s*$/.test(body[i])) { body[i] = '```lucid title="Before"'; after = true; }
    else if (after && /^```lucid(\s+fragment)?\s*$/.test(body[i])) { body[i] += ' title="After"'; after = false; }
  }
}

// A block that is a file of the page, ```ts file=PATH (the docs suite and tests/vitest.mjs write
// it at PATH): on the site, titled with its path.
function titleFiles(body) {
  for (let i = 0; i < body.length; i++) {
    const file = body[i].match(/^```\w+\s.*\bfile=(\S+)/);
    if (file) body[i] += ` title="${file[1]}"`;
  }
}

// The reference generated from the compiler, then the Markdown of every page for agents, which
// each page names in its head.
const reference = [['/reference/primitives/', clarityPrimitives], ['/reference/cli/', commandLine], ['/reference/contracts/', knownContracts]];
const generatedPages = [];
for (const [route, generate] of reference) generatedPages.push({ route, ...await generate(route) });
const docs = exportDocs();
const cli = generatedPages.find(p => p.route === '/reference/cli/');
const contracts = generatedPages.find(p => p.route === '/reference/contracts/');
const agents = writeAgents(docs, [
  { route: cli.route, title: cli.title, note: cli.description.replace(/\.$/, ''), markdown: `# ${cli.title}\n\n${cli.body}\n`, extra: true },
  { route: contracts.route, title: contracts.title, note: contracts.description.replace(/\.$/, ''), markdown: null, extra: true },
]);
const head = route => (agents.head.has(route) ? { head: agents.head.get(route) } : {});

let links = 0;
for (const page of BUILT) {
  const lines = readFileSync(join(DOCS, page.file), 'utf8').split('\n');
  const h1 = lines.findIndex(l => l.startsWith('# '));
  if (h1 < 0) throw new Error(`docs/${page.file} has no title (# …)`);
  const title = lines[h1].slice(2).replace(/`/g, '').trim();
  // A link to the site written absolute, so that it works on GitHub and in `lucidc docs read`, is
  // relative in the HTML page, as the links between pages are: a preview stays on itself. The
  // Markdown of each page and llms.txt keep it absolute (./agents.mjs).
  const map = href => (href.startsWith(SITE_URL) ? relativeUrl(page.route, href.slice(SITE_URL.length) || '/') : mapLink(href, page.route, `docs/${page.file}`));
  let fence = null;
  const body = lines.filter((_, i) => i !== h1).map(line => {
    const marker = line.match(/^\s*(```+|~~~+)/);
    if (marker) { if (!fence) fence = marker[1][0]; else if (marker[1][0] === fence) fence = null; return line; }
    if (fence) return line;
    const out = rewriteLine(line, map);
    if (out !== line) links++;
    return out;
  });
  labelFormatted(body);
  titleFiles(body);
  if (page.file === 'verification.md') insertGrid(body);
  if (page.file === 'warnings.md') insertWarnings(body);
  write(page.route, { title, description: description(lines.slice(h1 + 1)), editUrl: `${GITHUB}/edit/${EDIT_BRANCH}/docs/${page.file}`, ...head(page.route) }, body.join('\n'));
}

for (const page of generatedPages) {
  write(page.route, { title: page.title, description: page.description, editUrl: false, tableOfContents: { minHeadingLevel: 2, maxHeadingLevel: 2 }, ...head(page.route) }, [REF_OPEN, '', page.body, '', REF_CLOSE].join('\n'));
}
// What the link checker compares with the built pages: every section of the compiler at its
// anchor.
writeFileSync(join(generated, 'docs.json'), JSON.stringify({ sections: docs.sections.map(s => ({ id: s.id, url: s.url })) }));

console.log(`site: ${BUILT.length} pages of docs/ (${links} lines with links rewritten) and ${reference.length} reference pages; ${agents.pages.filter(p => p.markdown !== null).length} pages in Markdown, llms.txt and llms-full.txt; ${imported.name} imported; lucidc ${figures.version}, ` +
  `${figures.warnings} warnings, ${figures.primitives} primitives, ${figures.knownContracts} known contracts`);
