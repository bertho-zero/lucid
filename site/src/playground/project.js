// The project of the playground, without the page (v0.16, step 16b-2): its paths, what each file
// is, the row of each in the list of files. Shared by the page at build time (the first paint)
// and by the script in the browser.
//
// A path is written from the folder of the manifest, plainly: `lucid.json`, `src/Token.luc`,
// never `./`, as the module takes it. A `.luc` that `lucid.json` lists in `contracts` is a
// contract; one that it does not list is a module, or, if it declares a contract, a contract that
// the build leaves out until it is added. A `.clar` that it lists in `dependencies` is a Clarity
// dependency, and the `.json` beside it its interface. A deployed contract that it lists, named
// `ADDRESS.name`, whose source or interface the project lacks, is listed as missing, with *Fetch*
// (v0.16, step 16b-3). A `.md` is notes, which the build does not read: `IMPORT.md`, what `lucidc
// import` did (v0.17, step 17g).

export const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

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
// The files that a manifest lists, by their path: their list, their index in it, their name.
export function listed(manifest) {
  const found = new Map();
  for (const list of ['contracts', 'dependencies']) {
    const entries = Array.isArray(manifest?.[list]) ? manifest[list] : [];
    entries.forEach((entry, index) => {
      if (typeof entry?.source === 'string' && !found.has(plain(entry.source))) {
        found.set(plain(entry.source), { list, index, name: typeof entry.name === 'string' ? entry.name : '' });
      }
    });
  }
  return found;
}
// What a file of the project is, `kind`, and how the list says it, `text`.
export function kindOf(path, text, lists) {
  if (path === 'lucid.json') return { kind: 'manifest', text: 'manifest' };
  const entry = lists.get(path);
  if (entry?.list === 'contracts') return { kind: 'contract', text: `contract ${entry.name}`, name: entry.name };
  if (entry?.list === 'dependencies') return { kind: 'dependency', text: `Clarity dependency ${entry.name}`, name: entry.name };
  if (path.endsWith('.luc')) {
    const contract = declared(text);
    return contract ? { kind: 'unlisted', text: 'contract, not in lucid.json', contract } : { kind: 'module', text: 'module' };
  }
  if (path.endsWith('.json') && lists.get(path.replace(/\.json$/, '.clar'))?.list === 'dependencies') return { kind: 'interface', text: 'interface of a dependency' };
  if (path.endsWith('.clar')) return { kind: 'clarity', text: 'Clarity, not in lucid.json' };
  if (path.endsWith('.md')) return { kind: 'file', text: path === 'IMPORT.md' ? 'what lucidc import did' : 'notes' };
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
// What a file holds of the problems, in words: `2 errors`, `1 warning`.
export const problemsText = c => c ? (c.errors ? counted(c.errors, 'error') : counted(c.warnings, 'warning')) : '';

// The list of the files: a button each, the one in the editor `aria-current`; then the files of a
// deployed dependency that the project lacks, each with *Fetch*.
export function fileRows(files, active, problems = new Map()) {
  const manifest = readManifest(files.get('lucid.json'));
  const lists = listed(manifest);
  const name = path => {
    const cut = path.lastIndexOf('/') + 1;
    return `<span class="pg-file__name"><span class="pg-file__dir">${esc(path.slice(0, cut))}</span>${esc(path.slice(cut))}</span>`;
  };
  return ordered(files.keys()).map(path => {
    const { kind, text } = kindOf(path, files.get(path), lists);
    const c = problems.get(path);
    const count = c ? ` · <span class="pg-file__count pg-file__count--${c.errors ? 'error' : 'warning'}">${problemsText(c)}</span>` : '';
    return `<li><button type="button" class="pg-file pg-file--${kind}" data-path="${esc(path)}" aria-current="${path === active}">`
      + `${name(path)} <span class="pg-file__kind">${esc(text)}${count}</span></button></li>`;
  }).join('') + missing(files, manifest).map(({ id, paths }) => `<li class="pg-missing"><span class="pg-file pg-file--missing">${name(paths[0])} `
    + `<span class="pg-file__kind">missing${paths.length > 1 ? ', with its interface' : ''}</span></span>`
    + `<button type="button" class="pg-btn pg-btn--small" data-fetch="${esc(id)}" aria-label="Fetch ${esc(id)}">Fetch</button></li>`).join('');
}
// The same as the options of the select of a narrow screen.
export function fileOptions(files, active, problems = new Map()) {
  const lists = listed(readManifest(files.get('lucid.json')));
  return ordered(files.keys()).map(path => {
    const { text } = kindOf(path, files.get(path), lists);
    const c = problems.get(path);
    return `<option value="${esc(path)}"${path === active ? ' selected' : ''}>${esc(path)} · ${esc(text)}${c ? `, ${problemsText(c)}` : ''}</option>`;
  }).join('');
}
// What an example is, as the list of files introduces it (lib/playground.mjs writes it, for a
// template its id in `lucidc new`); `code` spans for its backquotes.
export const about = example => esc(example.what).replace(/`([^`]+)`/g, '<code>$1</code>');
