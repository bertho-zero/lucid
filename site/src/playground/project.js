// The project of the playground, without the page (v0.16, step 16b-2): its paths, what each file
// is, the row of each in the list of files. Shared by the page at build time (the first paint)
// and by the script in the browser.
//
// A path is written from the folder of the manifest, plainly: `lucid.json`, `src/Token.luc`,
// never `./`, as the module takes it. A `.luc` that `lucid.json` lists in `contracts` is a
// contract; one that the `tests` of a contract list, the tests of that contract (v0.20); one that
// it does not list is a module, or, if it declares a contract, a contract that the build leaves
// out until it is added. A `.clar` that it lists in `dependencies` is a Clarity dependency, and
// the `.json` beside it its interface. A deployed contract that it lists, named
// `ADDRESS.name`, whose source or interface the project lacks, is listed as missing, with *Fetch*
// (v0.16, step 16b-3). A `.md` is notes, which the build does not read.
//
// The list shows a contract by its name, `v0-vault-sbtc`, the id `SP….v0-vault-sbtc` in its title
// (v0.17, step 17k); the dependencies under their own heading, a deployed one read-only, the
// interface beside each left out of the list, which the page still reads and the download holds;
// so is the interface of the original of a contract converted, kept once the original has left
// the project, `deps/ID.json` (step 17m). A contract written in Lucid at the id of a deployed one,
// which `lucidc import --into` writes in `deps/`, is listed with the dependencies, as the project
// calls it without owning it, by its id shortened, `contract SP3K8….alex-vault`: the visitor's own
// `alex-vault`, converted from it, is told apart. A file that two entries name, the visitor's
// contract deployed at the id too, is listed once with both names.

export const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
// The code spans of a message, `x` or `` a`b ``, as Markdown reads them: a run of backquotes
// that the next run of as many closes, a space inside each end dropped; one without its pair is
// text (step 17m). As HTML, each span `code`, the rest escaped; bare, without the backquotes.
function spans(text) {
  const s = String(text), parts = [];
  let at = 0;
  for (const open of s.matchAll(/`+/g)) {
    if (open.index < at) continue;
    const from = open.index + open[0].length;
    const close = new RegExp(`(?<!\`)${open[0]}(?!\`)`, 'g');
    close.lastIndex = from;
    const found = close.exec(s);
    if (!found) continue;
    const code = s.slice(from, found.index);
    parts.push({ text: s.slice(at, open.index) }, { code: true, text: /^ .*[^ ].* $/s.test(code) ? code.slice(1, -1) : code });
    at = found.index + found[0].length;
  }
  return [...parts, { text: s.slice(at) }];
}
export const inline = text => spans(text).map(p => (p.code ? `<code>${esc(p.text)}</code>` : esc(p.text))).join('');
export const bare = text => spans(text).map(p => p.text).join('');

// `path` written plainly: no `.` nor empty step, a `..` folded into the step before it.
export function plain(path) {
  const out = [];
  for (const step of String(path).split('/')) {
    if (step === '' || step === '.') continue;
    if (step === '..' && out.length && out.at(-1) !== '..') out.pop();
    else out.push(step);
  }
  return out.join('/');
}
// Whether the page takes `path` for a file of a project: plain, inside the folder, a source, a
// Clarity file, JSON or notes in Markdown.
export const allowed = path => typeof path === 'string' && path === plain(path) && !path.split('/').includes('..')
  && /^[\w.-]+(?:\/[\w.-]+)*\.(luc|clar|json|md)$/.test(path);
// The language of a file, for the highlighting.
export const language = path => path.endsWith('.luc') ? 'lucid' : path.endsWith('.clar') ? 'clarity' : path.endsWith('.json') ? 'json' : 'text';

// A contract as the page shows it: its name, without the address of an id (`v0-vault-sbtc` for
// `SP….v0-vault-sbtc`); in a text, each id so, and a path, `deps/v0-vault-sbtc.clar` (step 17k).
export const short = text => String(text).replace(/\bS[0-9A-Z]{20,}\.([A-Za-z][\w-]*)/g, '$1');
// An id whose address is shortened to its first characters, `SP3K8….alex-vault`, where its name
// alone would not tell it from a contract of the project; an address, `SP3K8…KBR9`.
export const shortId = id => String(id).replace(/^(S[0-9A-Z]{4})[0-9A-Z]{16,}\./, '$1….');
export const shortAddress = address => String(address).replace(/^(S[0-9A-Z]{4})[0-9A-Z]{12,}([0-9A-Z]{4})$/, '$1…$2');
// Whether `path` is the source of a deployed contract, which the editor does not change.
export const readOnly = (path, lists) => {
  const entry = lists.get(path);
  return entry?.list === 'dependencies' && entry.name.includes('.');
};

// The contract that a source declares, or none: `contract Vault {` at the start of a line.
export const declared = text => text.match(/^[ \t]*contract[ \t]+([A-Za-z_]\w*)/m)?.[1] ?? null;
// Why `name` is not the name of a new contract (PascalCase, one capital per word), or null.
export const nameProblem = name => /^[A-Z][A-Za-z0-9]*$/.test(name) && !/[A-Z]{2}/.test(name) ? null
  : 'Write the name in PascalCase, one capital per word: Vault, PriceFeed.';
// The deployment name of a contract, from its name, as `lucidc` derives it: `PriceFeed` gives
// `price-feed`.
export const deployed = name => name.replace(/(?!^)([A-Z])/g, '-$1').toLowerCase();

// The manifest's text read, or null when it is not a JSON object.
export function readManifest(text) {
  try {
    const value = JSON.parse(text ?? '');
    return value && typeof value === 'object' && !Array.isArray(value) ? value : null;
  } catch {
    return null;
  }
}
// The files that a manifest lists, by their path: the list of their first entry, its index in it,
// its name; `names`, the name of each entry that names the file, which two contracts may share. A
// test file that no entry names is listed in `tests`, with the index and the name of its contract.
export function listed(manifest) {
  const found = new Map();
  for (const list of ['contracts', 'dependencies']) {
    const entries = Array.isArray(manifest?.[list]) ? manifest[list] : [];
    entries.forEach((entry, index) => {
      if (typeof entry?.source !== 'string') return;
      const name = typeof entry.name === 'string' ? entry.name : '';
      const at = found.get(plain(entry.source));
      if (at) at.names.push(name);
      else found.set(plain(entry.source), { list, index, name, names: [name] });
    });
  }
  (Array.isArray(manifest?.contracts) ? manifest.contracts : []).forEach((entry, index) => {
    const name = typeof entry?.name === 'string' ? entry.name : '';
    for (const test of Array.isArray(entry?.tests) ? entry.tests : []) {
      if (typeof test === 'string' && !found.has(plain(test))) found.set(plain(test), { list: 'tests', index, name, names: [name] });
    }
  });
  return found;
}
// Whether an entry of the manifest has the name `name`.
export const named = (manifest, name) => ['contracts', 'dependencies'].some(list => Array.isArray(manifest?.[list]) && manifest[list].some(e => e?.name === name));
// Every place of the manifest that names `path`, in the order of the text: the source of an entry,
// which two contracts may share, the visitor's and the same at an id, so that the dependencies call
// the visitor's version; a test file in the `tests` of a contract. Each by `value`, the path of
// the string, which a rename sets, and `entry`, what a deletion removes: the entry, or the test
// file, with its `tests` when it is the only one.
export const entriesOf = (manifest, path) => ['contracts', 'dependencies'].flatMap(list => (Array.isArray(manifest?.[list]) ? manifest[list] : [])
  .flatMap((entry, index) => {
    const tests = list === 'contracts' && Array.isArray(entry?.tests) ? entry.tests : [];
    return [
      ...(typeof entry?.source === 'string' && plain(entry.source) === path ? [{ value: [list, index, 'source'], entry: [list, index] }] : []),
      ...tests.flatMap((test, at) => (typeof test === 'string' && plain(test) === path
        ? [{ value: [list, index, 'tests', at], entry: tests.length > 1 ? [list, index, 'tests', at] : [list, index, 'tests'] }] : [])),
    ];
  }));
// The ids of the originals whose interfaces the project keeps: those that the first line of a
// contract names, `// Imported from SP….vault.` (step 17m).
export const originals = (files, lists) => new Set([...lists].filter(([, e]) => e.list === 'contracts')
  .map(([path]) => /^\/\/ Imported from (S[0-9A-Z]+\.[A-Za-z][\w-]*)\.\n/.exec(files.get(path) ?? '')?.[1]).filter(Boolean));
// The ids that a source names, `'SP….name`, or `.name` of `issuer`, the deployer of a deployed
// contract (in a contract of the project, `.name` is a contract of the project): more than it uses,
// a comment included (step 17n).
export const namedIn = (text, issuer = null) => new Set([...text.matchAll(/(?:'(S[0-9A-Z]+))?\.([A-Za-z][\w-]*)/g)]
  .flatMap(([, address, name]) => (address ?? issuer ? [`${address ?? issuer}.${name}`] : [])));
// What *Convert all to Lucid* converts (step 17n): the deployed Clarity dependencies whose source
// the project holds, each by its path and its id (`deps`); and the original of a contract converted
// beside it (`left`), which leaves the project rather than converts, its Lucid being there already,
// when no other source of the project names it. One that a source names is converted at its id
// with the others: a contract that calls it back calls it there (step 19a), and the import of a
// contract that names it fetches it again into the project, which lacks it.
export function dependenciesToConvert(files, lists) {
  const kept = originals(files, lists);
  const deployed = [...lists].filter(([path, e]) => e.list === 'dependencies' && e.name.includes('.') && files.has(path)).map(([path, e]) => ({ path, id: e.name }));
  const named = new Set([...lists].filter(([path]) => files.has(path)).flatMap(([path, e]) => {
    const issuer = e.list === 'dependencies' && e.name.includes('.') ? e.name.slice(0, e.name.indexOf('.')) : null;
    return [...namedIn(files.get(path), issuer)].filter(id => id !== e.name);
  }));
  const left = deployed.filter(d => kept.has(d.id) && !named.has(d.id));
  return { deps: deployed.filter(d => !left.includes(d)), left };
}
// What a file of the project is, `kind`, and how the list says it, `text`.
export function kindOf(path, text, lists, kept = new Set()) {
  if (path === 'lucid.json') return { kind: 'manifest', text: 'manifest' };
  const entry = lists.get(path);
  // Each name of a contract, `contracts alex-vault and SP3K8….alex-vault` when two share it.
  if (entry?.list === 'contracts') {
    const all = entry.names.map(shortId);
    return { kind: 'contract', text: all.length > 1 ? `contracts ${all.slice(0, -1).join(', ')} and ${all.at(-1)}` : `contract ${all[0]}`, name: entry.name, names: entry.names };
  }
  if (entry?.list === 'tests') return { kind: 'test', text: `tests of ${shortId(entry.name)}`, name: entry.name };
  if (entry?.list === 'dependencies') {
    if (entry.name.includes('.')) return { kind: 'dependency', text: kept.has(entry.name) ? 'original, read-only' : 'deployed, read-only', name: entry.name };
    const file = path.slice(path.lastIndexOf('/') + 1).replace(/\.clar$/, '');
    return { kind: 'dependency', text: file === entry.name ? 'Clarity dependency' : `Clarity dependency ${entry.name}`, name: entry.name };
  }
  if (path.endsWith('.luc')) {
    const contract = declared(text);
    return contract ? { kind: 'unlisted', text: 'contract, not in lucid.json', contract } : { kind: 'module', text: 'module' };
  }
  if (path.endsWith('.json') && lists.get(path.replace(/\.json$/, '.clar'))?.list === 'dependencies') return { kind: 'interface', text: 'interface of a dependency' };
  if (kept.has(/^deps\/(.+)\.json$/.exec(path)?.[1])) return { kind: 'interface', text: 'interface of the original' };
  if (path.endsWith('.clar')) return { kind: 'clarity', text: 'Clarity, not in lucid.json' };
  if (path.endsWith('.md')) return { kind: 'file', text: 'notes' };
  return { kind: 'file', text: 'JSON' };
}
// The deployed contracts that the manifest lists and whose files the project lacks, its source or
// the interface beside it: their id, which fetches them, and those paths. A source outside the
// folder of the manifest is not one that the page can hold.
export function missing(files, manifest = readManifest(files.get('lucid.json'))) {
  const found = [];
  for (const d of Array.isArray(manifest?.dependencies) ? manifest.dependencies : []) {
    if (typeof d?.name !== 'string' || !d.name.includes('.') || typeof d.source !== 'string') continue;
    const source = plain(d.source);
    if (!allowed(source) || !source.endsWith('.clar')) continue;
    const paths = [source, source.replace(/\.clar$/, '.json')].filter(path => !files.has(path));
    if (paths.length) found.push({ id: d.name, paths });
  }
  return found;
}
// The paths of a project in the order of the list: the manifest, then the others by path.
export const ordered = paths => [...paths].sort((a, b) => (a === 'lucid.json' ? -1 : b === 'lucid.json' ? 1 : a < b ? -1 : a > b ? 1 : 0));
export const counted = (n, what) => `${n} ${what}${n === 1 ? '' : 's'}`;
// What a file holds of the problems, in words: `2 errors`, `1 warning`; `12 lints` in a file as a
// conversion wrote it, whose warnings are lints on the original (`lints`, v0.17, step 17l).
export const problemsText = c => c ? (c.errors ? counted(c.errors, 'error') : counted(c.warnings, c.lints ? 'lint' : 'warning')) : '';

// The files that the list shows, in its order, each with what it is: the project's, then what it
// calls without owning (`apart`), its dependencies and its contracts at the id of a deployed one;
// not the interface beside a dependency, nor an original's.
function shown(files, lists) {
  const kept = originals(files, lists);
  return ordered(files.keys()).map(path => ({ path, ...kindOf(path, files.get(path), lists, kept) }))
    .filter(f => f.kind !== 'interface')
    .map(f => ({ ...f, apart: f.kind === 'dependency' || (f.kind === 'contract' && f.names.every(n => n.includes('.'))) }))
    .sort((a, b) => a.apart - b.apart);
}
// *Convert all to Lucid* (step 17n), for `n` dependencies: its text at the right of the heading
// *Dependencies*, which says the rest (`short`); beside the select of a narrow screen, which does
// not (`long`); its name, and its title.
export function convertAll(n) {
  const name = n === 1 ? 'Convert the dependency to Lucid' : `Convert all ${n} dependencies to Lucid`;
  return { short: n === 1 ? 'Convert' : `Convert all ${n}`, long: n === 1 ? name : `Convert all ${n} to Lucid`, name, title: 'Write each deployed dependency in Lucid at its id, as lucidc import --into does' };
}
// The list of the files: a button each, the one in the editor `aria-current`; under the heading
// *Dependencies*, the Clarity dependencies and the contracts at an id, then those of a deployed
// contract that the project lacks, each with *Fetch*; on the heading, *Convert all to Lucid* while
// a deployed one is Clarity.
export function fileRows(files, active, problems = new Map()) {
  const manifest = readManifest(files.get('lucid.json'));
  const lists = listed(manifest);
  const name = path => {
    const shortened = short(path);
    const cut = shortened.lastIndexOf('/') + 1;
    return `<span class="pg-file__name"><span class="pg-file__dir">${esc(shortened.slice(0, cut))}</span>${esc(shortened.slice(cut))}</span>`;
  };
  const row = ({ path, kind, text, names }) => {
    const c = problems.get(path);
    const count = c ? ` · <span class="pg-file__count pg-file__count--${c.errors ? 'error' : 'warning'}">${problemsText(c)}</span>` : '';
    const full = kind === 'contract' && names.some(n => n.includes('.')) ? names.join(', ') : short(path) === path ? '' : path;
    const title = full ? ` title="${esc(full)}"` : '';
    return `<li><button type="button" class="pg-file pg-file--${kind}" data-path="${esc(path)}" aria-current="${path === active}"${title}>`
      + `${name(path)} <span class="pg-file__kind">${esc(text)}${count}</span></button></li>`;
  };
  const all = shown(files, lists);
  const own = all.filter(f => !f.apart).map(row).join('');
  const deps = all.filter(f => f.apart).map(row).join('')
    + missing(files, manifest).map(({ id, paths }) => `<li class="pg-missing"><span class="pg-file pg-file--missing" title="${esc(paths[0])}">${name(paths[0])} `
      + `<span class="pg-file__kind">missing${paths.length > 1 ? ', with its interface' : ''}</span></span>`
      + `<button type="button" class="pg-btn pg-btn--small" data-fetch="${esc(id)}" aria-label="Fetch ${esc(id)}">Fetch</button></li>`).join('');
  const n = dependenciesToConvert(files, lists).deps.length;
  const said = n && convertAll(n);
  const action = n ? `<button type="button" class="pg-btn pg-btn--small" data-convert-all aria-label="${esc(said.name)}" title="${esc(said.title)}">${esc(said.short)}</button>` : '';
  return `<ul class="pg-filelist" role="list" aria-labelledby="pg-files-title">${own}</ul>`
    + (deps ? `<div class="pg-files__group"><h3 id="pg-deps-title">Dependencies</h3>${action}</div><ul class="pg-filelist" role="list" aria-labelledby="pg-deps-title">${deps}</ul>` : '');
}
// The same as the options of the select of a narrow screen.
export function fileOptions(files, active, problems = new Map()) {
  const lists = listed(readManifest(files.get('lucid.json')));
  return shown(files, lists).map(({ path, text }) => {
    const c = problems.get(path);
    return `<option value="${esc(path)}"${path === active ? ' selected' : ''}>${esc(short(path))} · ${esc(text)}${c ? `, ${problemsText(c)}` : ''}</option>`;
  }).join('');
}
// What an example is, as the list of files introduces it (lib/playground.mjs writes it, for a
// template its id in `lucidc new`): two lines at most, the whole in its title; `code` spans for
// its backquotes, and a link to the documentation, `[Docs](../docs/import/#…)`, in a new tab, as
// every link of the playground to the documentation, so that the page keeps its state.
export const NEW_TAB = 'target="_blank" rel="noopener"';
export const NEW_TAB_SAID = '<span class="pg-sr">, opens in a new tab</span>';
export const about = example => esc(example.what).replace(/`([^`]+)`/g, '<code>$1</code>')
  .replace(/\[([^\]]+)\]\((\.\.\/docs\/[\w/#-]+)\)/g, `<a href="$2" ${NEW_TAB}>$1${NEW_TAB_SAID}</a>`);
