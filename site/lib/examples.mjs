// The examples, read at build time: each row of the table of docs/examples.md (its description),
// its source in examples/ and its Clarity in examples/clarity/, and the function its card shows.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { EXAMPLE_GROUPS, EXAMPLE_PREVIEW, EXAMPLE_TAGS, exampleRoute, kebab } from './curation.mjs';
import { DOCS, REPO } from './paths.mjs';

// From the function's attributes (`@allow(…)`), or its signature, to its closing brace: the comments
// above it are left out, those inside kept. Several names: from the first to the end of the last,
// as the source has them. Dedented.
export function functionPreview(source, names, file) {
  const lines = source.split('\n');
  const span = name => {
    const sig = new RegExp(`^\\s*(?:public|private|readonly)\\s+fn\\s+${name}\\s*\\(`);
    const at = lines.findIndex(l => sig.test(l));
    if (at < 0) throw new Error(`site: no function ${name} in ${file}, which lib/curation.mjs previews`);
    let first = at;
    while (first > 0 && /^\s*@\w/.test(lines[first - 1])) first--;
    let depth = 0, opened = false, last = at;
    for (; last < lines.length; last++) {
      const code = lines[last].replace(/"(?:[^"\\]|\\.)*"/g, '""').replace(/\/\/.*$/, '');
      for (const ch of code) { if (ch === '{') { depth++; opened = true; } else if (ch === '}') depth--; }
      if (opened && depth === 0) break;
    }
    return [first, last];
  };
  const spans = [names].flat().map(span);
  const body = lines.slice(spans[0][0], spans.at(-1)[1] + 1);
  const indent = Math.min(...body.filter(l => l.trim()).map(l => l.match(/^ */)[0].length));
  return body.map(l => l.slice(indent)).join('\n');
}

let cache = null;
export function examples() {
  if (cache) return cache;
  const table = readFileSync(join(DOCS, 'examples.md'), 'utf8');
  const rows = [...table.matchAll(/^\| \[(\w+)\.luc\]\(\.\.\/examples\/\w+\.luc\) \| (.+) \|$/gm)].map(m => [m[1], m[2]]);
  if (!rows.length) throw new Error('site: the table of docs/examples.md not found');
  const placed = EXAMPLE_GROUPS.flatMap(([group, names]) => names.map(name => [name, group]));
  for (const [name] of rows) if (!placed.some(([n]) => n === name)) throw new Error(`site: the example ${name} is in no group: place it in site/lib/curation.mjs`);
  const description = Object.fromEntries(rows);
  cache = placed.filter(([name]) => name in description).map(([name, group]) => {
    const file = `examples/${name}.luc`, out = `examples/clarity/${kebab(name)}.clar`;
    if (!existsSync(join(REPO, out))) throw new Error(`site: ${out} not found for ${file}`);
    const lucid = readFileSync(join(REPO, file), 'utf8');
    return {
      name, slug: kebab(name), route: exampleRoute(name), group, file, out,
      description: description[name], tags: EXAMPLE_TAGS[name] ?? [],
      lucid, clarity: readFileSync(join(REPO, out), 'utf8'),
      preview: functionPreview(lucid, EXAMPLE_PREVIEW[name] ?? [], file),
    };
  });
  return cache;
}
