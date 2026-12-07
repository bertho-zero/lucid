// Checks the internal links of the Markdown documentation: every relative link must name an
// existing file or folder, and every #anchor must name a heading (GitHub slug) or an explicit
// <a id> / <a name> of the target page. External links (http, https, mailto) are not fetched.
// Usage: node tests/links.mjs        (exit status 1 if a link is broken)
import { execFileSync } from 'node:child_process';
import { readFileSync, statSync, existsSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');

// The Markdown files of the repository: tracked, or new and not ignored (git ls-files), so that
// neither a dependency, a build output nor a folder excluded locally (a worktree) is read.
function markdown() {
  return execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', '-z', '--', '*.md'], { cwd: root, encoding: 'utf8' })
    .split('\0').filter(Boolean).map(f => join(root, f)).filter(f => existsSync(f));
}

// Markdown text outside fenced code blocks and code spans, line by line.
function proseLines(text) {
  const lines = [];
  let fence = null;
  for (const [i, line] of text.split('\n').entries()) {
    const marker = line.match(/^\s*(```+|~~~+)/);
    if (marker) {
      if (!fence) fence = marker[1][0];
      else if (marker[1][0] === fence) fence = null;
      continue;
    }
    if (!fence) lines.push([i + 1, line]);
  }
  return lines;
}

// GitHub heading slug (github-slugger): lower case, punctuation and symbols removed except `-`
// and `_`, each space turned into `-`; a repeated slug gets -1, -2…
function slugger() {
  const seen = new Map();
  return text => {
    let slug = text.toLowerCase().replace(/[^\p{L}\p{M}\p{N}\p{Pc}\- ]/gu, '').replace(/ /g, '-');
    const n = seen.get(slug);
    seen.set(slug, (n ?? -1) + 1);
    if (n !== undefined) slug = slug + '-' + (n + 1);
    return slug;
  };
}

function headingText(raw) {
  return raw
    .replace(/\s+#+\s*$/, '')
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/<[^>]+>/g, '')
    .replace(/(`+)(.+?)\1/g, (_, ticks, code) => code.replace(/^ (.*) $/, '$1'))
    .trim();
}

const anchorCache = new Map();
function anchors(file) {
  if (anchorCache.has(file)) return anchorCache.get(file);
  const text = readFileSync(file, 'utf8');
  const set = new Set();
  const slug = slugger();
  for (const [, line] of proseLines(text)) {
    const h = line.match(/^(#{1,6})\s+(.*)$/);
    if (h) set.add(slug(headingText(h[2])));
    for (const a of line.matchAll(/<a\s+(?:id|name)="([^"]+)"/g)) set.add(a[1]);
  }
  anchorCache.set(file, set);
  return set;
}

const files = [...new Set(markdown())].sort();
const broken = [];
let checked = 0, external = 0;
for (const file of files) {
  const text = readFileSync(file, 'utf8');
  for (const [lineNo, rawLine] of proseLines(text)) {
    const line = rawLine.replace(/``[^`]*``|`[^`]*`/g, '');
    const targets = [];
    for (const m of line.matchAll(/\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)/g)) targets.push(m[1]);
    const ref = line.match(/^\s*\[[^\]]+\]:\s*(\S+)/);
    if (ref) targets.push(ref[1]);
    for (const m of line.matchAll(/<a\s+href="([^"]+)"/g)) targets.push(m[1]);
    for (const target of targets) {
      if (/^(https?:|mailto:)/.test(target)) { external++; continue; }
      checked++;
      const [pathPart, anchor] = target.split('#');
      const dest = pathPart ? resolve(dirname(file), decodeURIComponent(pathPart)) : file;
      const where = relative(root, file) + ':' + lineNo;
      if (!existsSync(dest)) { broken.push(`${where}: missing file ${target}`); continue; }
      if (anchor !== undefined && anchor !== '') {
        if (!dest.endsWith('.md')) continue;
        if (!anchors(dest).has(decodeURIComponent(anchor))) broken.push(`${where}: missing anchor ${target}`);
      }
    }
  }
}
for (const b of broken) console.error(b);
console.log(`links: ${files.length} Markdown files, ${checked} internal links checked, ${broken.length} broken` +
  ` (${external} external links not fetched)`);
process.exit(broken.length ? 1 : 0);
