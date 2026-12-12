// Checks the built site: every internal link and resource of every page (href and src) names a
// file of dist/, and every #anchor an id of its page. The same for the links of the Markdown
// pages, llms.txt and llms-full.txt, written as addresses of the site; and every section that
// `lucidc docs` gives has its anchor on its page. A link of the content of a page names the site
// relatively, so that a preview stays on itself: one written with the site's address is broken,
// but in the head (`<link rel=canonical>`, `<meta property=og:url>`), which stays absolute.
// External links are not fetched. Run after the build; exit status 1 if anything is broken.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { BASE, SITE, SITE_URL } from './paths.mjs';

const dist = join(SITE, 'dist');
const base = BASE;
if (!existsSync(dist)) { console.error('site: no dist/: build the site first'); process.exit(1); }

const files = dir => readdirSync(dir, { withFileTypes: true }).flatMap(e => e.isDirectory() ? files(join(dir, e.name)) : [join(dir, e.name)]);
const pages = files(dist).filter(f => f.endsWith('.html'));
const ids = new Map();
function anchors(file) {
  if (!ids.has(file)) ids.set(file, new Set([...readFileSync(file, 'utf8').matchAll(/\s(?:id|name)="([^"]+)"/g)].map(m => m[1])));
  return ids.get(file);
}
// The file of dist/ that a path of the site names, or null.
function target(path) {
  if (!path.startsWith(base)) return null;
  const rel = decodeURIComponent(path.slice(base.length));
  const candidates = rel === '' || rel.endsWith('/') ? [join(dist, rel, 'index.html')] : [join(dist, rel), join(dist, rel, 'index.html')];
  return candidates.find(f => existsSync(f) && statSync(f).isFile()) ?? null;
}

const broken = [];
let checked = 0, external = 0, own = 0;
for (const page of pages) {
  const rel = relative(dist, page).replace(/index\.html$/, '');
  const url = new URL(base + rel, 'https://site.invalid');
  const html = readFileSync(page, 'utf8');
  for (const [tag, name] of html.matchAll(/<([a-z][a-z0-9]*)\b[^>]*>/g)) {
    if (name === 'link' || name === 'meta') continue;
    const link = tag.match(/\s(?:href|src)="([^"]*)"/)?.[1];
    if (link === undefined) continue;
    own++;
    if (link.startsWith(SITE_URL)) broken.push(`${relative(dist, page)}: ${link} is the site's own address: link to it relatively`);
  }
  for (const m of html.matchAll(/\s(?:href|src)="([^"]*)"/g)) {
    const raw = m[1].replace(/&amp;/g, '&');
    if (/^(https?:|mailto:|data:|javascript:)/.test(raw) || raw === '') { if (/^https?:/.test(raw)) external++; continue; }
    checked++;
    const resolved = new URL(raw, url);
    if (resolved.origin !== url.origin) { external++; continue; }
    const file = resolved.pathname === url.pathname ? page : target(resolved.pathname);
    if (!file) { broken.push(`${relative(dist, page)}: ${raw} names no file`); continue; }
    const hash = decodeURIComponent(resolved.hash.slice(1));
    // The playground reads its state from the fragment (`#template=dao&file=src/Council.luc`):
    // an example it has, and a file of it.
    if (hash.includes('=')) {
      const params = new URLSearchParams(hash);
      const kind = ['template', 'example'].find(k => params.has(k));
      const project = kind && playgroundExamples().get(`${kind}=${params.get(kind)}`);
      const named = params.get('file');
      if (!file.endsWith(join('playground', 'index.html')) || !project) broken.push(`${relative(dist, page)}: ${raw} names no example of the playground`);
      else if (named !== null && !(named in project.files)) broken.push(`${relative(dist, page)}: ${raw} names no file of ${kind} ${params.get(kind)}`);
      continue;
    }
    if (hash && file.endsWith('.html') && !anchors(file).has(hash)) broken.push(`${relative(dist, page)}: ${raw} names no anchor of ${relative(dist, file)}`);
  }
}
// The Markdown for agents: a link of the site names a file of dist/, its anchor an id of the page
// that the Markdown stands for.
const texts = files(dist).filter(f => f.endsWith('.md') || f.endsWith('.txt'));
let markdownLinks = 0;
for (const text of texts) {
  const content = readFileSync(text, 'utf8');
  for (const m of content.matchAll(/\]\((\S+?)\)|^\[[^\]]+\]:\s*(\S+)/gm)) {
    const raw = m[1] ?? m[2];
    const absolute = raw.startsWith(SITE_URL) ? raw : /^[a-z]+:/.test(raw) || raw.startsWith('#') ? null : text.endsWith('llms.txt') ? SITE_URL + raw : null;
    if (!absolute) continue;
    markdownLinks++;
    const url = new URL(absolute);
    const path = url.pathname.replace(/index\.md$/, '');
    const file = target(url.pathname) ?? null;
    if (!file) { broken.push(`${relative(dist, text)}: ${raw} names no file`); continue; }
    const page = target(path);
    const hash = decodeURIComponent(url.hash.slice(1));
    if (hash && (!page || !page.endsWith('.html') || !anchors(page).has(hash))) broken.push(`${relative(dist, text)}: ${raw} names no anchor of its page`);
  }
}
// Every section of `lucidc docs` on the site, at its anchor.
let sections = 0;
for (const s of JSON.parse(readFileSync(join(SITE, 'src', 'generated', 'docs.json'), 'utf8')).sections) {
  if (!s.url.startsWith(SITE_URL)) continue;
  sections++;
  const url = new URL(s.url);
  const page = target(url.pathname);
  const hash = decodeURIComponent(url.hash.slice(1));
  if (!page) broken.push(`lucidc docs: ${s.id} is at ${s.url}, which names no page`);
  else if (hash && !anchors(page).has(hash)) broken.push(`lucidc docs: ${s.id} is at ${s.url}, whose page has no such anchor`);
}
function playgroundExamples() {
  playgroundExamples.cache ??= new Map(JSON.parse(readFileSync(join(SITE, 'src', 'generated', 'playground.json'), 'utf8')).examples.map(e => [e.key, e]));
  return playgroundExamples.cache;
}
for (const b of broken) console.error(b);
console.log(`site links: ${pages.length} pages, ${checked} internal links and resources checked, the ${own} links of their content checked for the site's address; ${texts.length} Markdown and text files, ${markdownLinks} links of the site checked; ${sections} sections of lucidc docs at their anchors; ${broken.length} broken (${external} external, not fetched)`);
process.exit(broken.length ? 1 : 0);
