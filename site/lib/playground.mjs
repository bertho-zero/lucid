// What the playground needs, prepared by lib/sync.mjs at each build into src/generated/: the
// compiler for WebAssembly (wasm/build.sh), and one JSON file with the examples, each a project as
// `lucidc new` writes it, the SIP traits that Clarinet needs beside them, and the grammars and
// themes of the site's code blocks, which Shiki uses in the page.
//
// The examples (v0.16, step 16b-2): the templates of `lucidc new`, written here by running it, and
// Token, Asset Reader and Fallback, each a project of one contract laid out as the template
// `token` is; and what a new project of the visitor starts from (v0.17, step 17j): an empty
// project, the same to start from a deployed contract, a Clarity file to convert to Lucid, and the
// project that a conversion to a new project writes (step 17g). A
// project is its files by their path from the folder of its manifest (`lucid.json`, `src/…`),
// what the page edits and builds, and the files that `lucidc new` adds beside them (`.gitignore`,
// `README.md`), which only the download holds. Their manifests leave out the
// `"deny_warnings": true` that `lucidc new` writes, removed by the module of the page as it edits
// a manifest, its layout kept: in the page, a warning is listed while the reader types, and the
// build goes on; a reader who adds it gets it.
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative, sep } from 'node:path';
import json from '@shikijs/langs/json';
import { load } from '../../wasm/lucidc.mjs';
import { EXAMPLE_GROUPS, kebab } from './curation.mjs';
import { clarityGrammar, lucidDark, lucidGrammar, lucidLight } from './palette.mjs';
import { CLARINET_PKG, LUCID_WASM, LUCIDC, REPO } from './paths.mjs';

const read = f => readFileSync(join(REPO, f), 'utf8');
// The files of a folder, by their path from it, with `/` whatever the system.
const filesOf = dir => Object.fromEntries(readdirSync(dir, { recursive: true, withFileTypes: true })
  .filter(e => e.isFile())
  .map(e => {
    const path = join(e.parentPath, e.name);
    return [relative(dir, path).split(sep).join('/'), readFileSync(path, 'utf8')];
  }));
// What the page edits: the manifest and the sources; the rest is what the download adds.
const isProject = path => path === 'lucid.json' || path.startsWith('src/');
const split = files => {
  const project = {}, extras = {};
  for (const [path, text] of Object.entries(files)) (isProject(path) ? project : extras)[path] = text;
  return { project, extras };
};

// The Clarity file of *Clarity file…*, to convert to Lucid (v0.17, step 17g): the counter of
// docs/import.md, in Clarity 2, whose code run at deployment stays in a `clarity { }` block and
// whose `block-height` is migrated.
const CLARITY_FILE = `;; A counter (Clarity 2).
(define-constant err-too-big (err u100))
(define-data-var count uint u0)
(define-data-var started uint u0)

;; Run once, at deployment.
(var-set started block-height)

(define-public (add (n uint))
  (begin
    (asserts! (< n u10) err-too-big)
    (var-set count (+ (var-get count) n))
    (ok (var-get count))))

(define-read-only (age)
  (- block-height (var-get started)))
`;

// The name of each template in the select of the page, which says what it holds; its id is in
// the link and in the description under the files.
const TEMPLATE_LABELS = {
  token: 'Clarity Coin — SIP-010 token',
  nft: 'Collectible — NFT',
  marketplace: 'Marketplace — NFT sold for Clarity Coin',
  dao: 'DAO — with its council',
};

// The templates of `lucidc new`, written into a temporary folder by the compiler of the site.
function templates() {
  if (!existsSync(LUCIDC)) throw new Error(`site: ${LUCIDC} not found: build the compiler first (cargo build --release --locked), or set LUCIDC`);
  const help = execFileSync(LUCIDC, ['new', '--help'], { encoding: 'utf8' });
  const names = help.match(/--template ([a-z|]+)\]/)?.[1].split('|');
  if (!names?.length) throw new Error('site: the templates are not in `lucidc new --help`');
  const top = tmpdir();
  const folder = mkdtempSync(join(top, 'lucid-playground-'));
  if (!folder.startsWith(join(top, 'lucid-playground-'))) throw new Error(`site: unexpected temporary folder ${folder}`);
  try {
    return names.map(name => {
      execFileSync(LUCIDC, ['new', name, '--template', name], { cwd: folder, encoding: 'utf8' });
      const files = filesOf(join(folder, name));
      const what = files['README.md']?.match(/from the template `[a-z]+` of `lucidc new`: (.+)\.\n/)?.[1];
      if (!what) throw new Error(`site: the README of the template ${name} does not say what it holds`);
      return { name, what, files };
    });
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

export async function playgroundData() {
  const manifest = JSON.parse(read('lucid.json'));
  const written = templates();
  // `deny_warnings` left out, by the module that the page loads (wasm/build.sh).
  if (!existsSync(LUCID_WASM)) throw new Error(`site: ${LUCID_WASM} not found: build it with wasm/build.sh (rustup target add wasm32-unknown-unknown), or set LUCID_WASM`);
  const lucidc = await load(readFileSync(LUCID_WASM));
  for (const t of written) {
    const text = t.files['lucid.json'];
    if (!('deny_warnings' in JSON.parse(text))) continue;
    const edited = lucidc.edit({ manifest: text, remove: ['deny_warnings'] });
    if (!edited.manifest) throw new Error(`site: the manifest of the template ${t.name}: ${edited.error}`);
    t.files['lucid.json'] = edited.manifest;
  }
  const token = written.find(t => t.name === 'token');
  if (!token) throw new Error('site: `lucidc new` has no template token');
  // The pin of the templates is the compiler's version, which the module of the page has too.
  const version = JSON.parse(token.files['lucid.json']).lucidc;
  if (version !== manifest.lucidc) throw new Error(`site: lucidc new pins ${version}, lucid.json ${manifest.lucidc}: rebuild the compiler`);
  // The first file the editor shows: the contract named as the template (Marketplace, Dao), or
  // the first contract.
  const opened = (files, name) => {
    const sources = JSON.parse(files['lucid.json']).contracts.map(c => c.source);
    return sources.find(s => s === `src/${name.replace(/(^|-)([a-z])/g, (m, d, c) => c.toUpperCase())}.luc`) ?? sources[0];
  };
  const examples = written.map(t => {
    const { project, extras } = split(t.files);
    const label = TEMPLATE_LABELS[t.name];
    if (!label) throw new Error(`site: the template ${t.name} of lucidc new has no name in the playground: add it to TEMPLATE_LABELS in lib/playground.mjs`);
    const what = `The template \`${t.name}\` of \`lucidc new\`: ${t.what}.`;
    return { kind: 'template', slug: t.name, label, what, files: project, extras, open: opened(project, t.name) };
  });
  // Token, Asset Reader and Fallback: the project of the template token, its contract replaced.
  const [coin] = JSON.parse(token.files['lucid.json']).contracts;
  const coinEntry = `{ "name": "${coin.name}", "source": "${coin.source}" }`;
  const singles = ['Token', 'AssetReader', 'Fallback'];
  for (const name of singles) {
    const contract = manifest.contracts.find(c => c.source === `examples/${name}.luc`);
    if (!contract) throw new Error(`site: examples/${name}.luc is not in lucid.json`);
    const source = `src/${name}.luc`;
    const lucidJson = token.files['lucid.json'].replace(coinEntry, `{ "name": "${contract.name}", "source": "${source}" }`);
    if (lucidJson === token.files['lucid.json']) throw new Error('site: the manifest of the template token changed: update lib/playground.mjs');
    const label = name.replace(/([a-z])([A-Z])/g, '$1 $2');
    const slug = kebab(name);
    const intro = /^# token\n\nA Lucid project from the template `token` of `lucidc new`: [^\n]+\n/;
    if (!intro.test(token.files['README.md'])) throw new Error('site: the README of the template token changed: update lib/playground.mjs');
    const readme = token.files['README.md'].replace(intro, `# ${slug}\n\nA Lucid project from the playground of Lucid: the example ${label}.\n`);
    // What it is: the first sentence of the doc comment of its contract.
    const text = read(`examples/${name}.luc`);
    const doc = text.match(/((?:^\/\/\/.*\n)+)contract /m)?.[1].replace(/^\/\/\/ ?/gm, '').replace(/\s+/g, ' ').trim();
    const what = doc?.match(/^.*?\.(?=\s|$)/)?.[0];
    if (!what) throw new Error(`site: examples/${name}.luc has no doc comment before its contract`);
    examples.push({
      kind: 'example', slug, label, what,
      files: { 'lucid.json': lucidJson, [source]: text },
      extras: { ...split(token.files).extras, 'README.md': readme },
      open: source,
    });
  }
  // What a new project starts from (*New project*, step 17j): the project of the template token
  // with one contract, Main, empty as *New contract* writes one; once as it is, once to start from
  // a deployed contract, which the page fetches into it with the form of *Add dependency*, open
  // while the project has no dependency (`fetches`), and once with a Clarity file beside it,
  // contract.clar, to convert to Lucid, the form of *Convert to Lucid* open on it to ask its version
  // (`converts`). Then what *Convert to a new project* starts from (`converted`), which it writes as
  // `lucidc import` writes it: lucid.json, its contract and IMPORT.md, which the page holds, and the
  // .gitignore, which only the download holds. None is in the select: each new project is the
  // visitor's.
  const mainEntry = '{ "name": "main", "source": "src/Main.luc" }';
  const blank = { 'lucid.json': token.files['lucid.json'].replace(coinEntry, mainEntry), 'src/Main.luc': 'contract Main {\n    \n}\n' };
  if (!blank['lucid.json'].includes(mainEntry)) throw new Error('site: the manifest of the template token changed: update lib/playground.mjs');
  const starts = [
    ['empty', 'Empty project', 'An empty project: lucid.json and one contract, src/Main.luc, with nothing in it yet.', 'started from an empty project'],
    ['deployed', 'From a deployed contract…', 'Add dependency fetches a deployed contract into an empty project, and the run panel calls it; Convert to Lucid, above it in the editor, writes it in Lucid, in this project at its id or in a new project. The simnet starts empty, not from the state of the contract on chain.', 'started from a deployed contract'],
    ['clarity', 'Clarity file…', 'A Clarity file to convert to Lucid, contract.clar: paste a contract in place of this one, give its version of Clarity, and Convert writes it in Lucid as lucidc import does, in this project or in a new one. The name of the file is its deployment name; the contracts of the project are given to the import.', 'started from a Clarity file'],
    ['converted', 'Converted to Lucid', 'A contract converted to Lucid by Convert to a new project, as lucidc import writes it, with IMPORT.md, and the original beside it so that the run panel calls both. The simnet starts empty, not from the state of the contract on chain.', 'converted to Lucid'],
  ];
  for (const [slug, label, what, how] of starts) {
    const readme = token.files['README.md'].replace(/^# token\n\nA Lucid project from the template `token` of `lucidc new`: [^\n]+\n/, `# ${slug}\n\nA Lucid project from the playground of Lucid, ${how}.\n`);
    const files = slug === 'clarity' ? { ...blank, 'contract.clar': CLARITY_FILE } : { ...blank };
    const extras = slug === 'converted' ? { '.gitignore': split(token.files).extras['.gitignore'] } : { ...split(token.files).extras, 'README.md': readme };
    const flags = { deployed: { fetches: true }, clarity: { converts: true }, converted: { converted: true } }[slug] ?? {};
    examples.push({ kind: 'start', key: `example=${slug}`, slug, label, what, files, extras, open: slug === 'clarity' ? 'contract.clar' : 'src/Main.luc', ...flags });
  }
  for (const e of examples) {
    e.key ??= `${e.kind}=${e.slug}`;
    // Every file of a project builds from its folder: an import out of it would not.
    for (const [path, text] of Object.entries(e.files)) {
      for (const [, imported] of text.matchAll(/\bfrom\s+"(\.{1,2}\/[^"]+)"/g)) {
        const target = new URL(imported, `file:///p/${path}`).pathname.slice(3);
        if (!(target in e.files)) throw new Error(`site: ${e.key}: ${path} imports ${imported}, which the project does not hold`);
      }
    }
  }
  // The links of the playground before v0.16, `#example=collectible&files=…`: each example of
  // examples/ by its slug, with the project that holds it, the smallest, and its file there. The
  // paths of such a link are from examples/, those of a project from its manifest's folder, `src/`.
  const legacy = {};
  for (const name of EXAMPLE_GROUPS.flatMap(([, names]) => names)) {
    const file = `src/${name}.luc`;
    const home = examples.filter(e => file in e.files).sort((a, b) => Object.keys(a.files).length - Object.keys(b.files).length)[0];
    if (!home) throw new Error(`site: examples/${name}.luc is in no project of the playground`);
    legacy[kebab(name)] = { key: home.key, open: file };
  }
  // The texts once: the projects share their sources.
  const texts = [];
  const index = new Map();
  const shared = files => Object.fromEntries(Object.entries(files).map(([path, text]) => {
    if (!index.has(text)) { index.set(text, texts.length); texts.push(text); }
    return [path, index.get(text)];
  }));
  for (const e of examples) { e.files = shared(e.files); e.extras = shared(e.extras); }
  // The SIP traits that the examples implement or take, deployed at their mainnet address.
  const traitDir = join(REPO, 'src', 'traits');
  const traits = readdirSync(traitDir).filter(f => f.endsWith('.clar')).map(f => {
    const id = f.replace(/\.clar$/, '');
    const meta = JSON.parse(readFileSync(join(traitDir, `${id}.json`), 'utf8'));
    const version = Number(String(meta.clarity_version).replace(/^Clarity/, ''));
    const epoch = String(meta.epoch).replace(/^Epoch/, '').replace(/^(\d)(\d)$/, '$1.$2').replace(/^(\d)_(\d+)$/, '$1.$2');
    return { id, source: readFileSync(join(traitDir, f), 'utf8'), version, epoch };
  });
  return {
    version, examples, legacy, texts, traits,
    // The examples of the select, in its groups: the projects of `lucidc new`, then the examples
    // of one contract; after the visitor's projects and the new ones (step 17j), each from what it
    // starts from and under the name it takes first.
    groups: [['Example projects', examples.filter(e => e.kind === 'template').map(e => e.key)], ['Example contracts', examples.filter(e => e.kind === 'example').map(e => e.key)]],
    news: [
      { key: 'new=empty', label: 'Empty', base: 'example=empty', name: 'Empty project' },
      { key: 'new=deployed', label: 'From a deployed contract…', base: 'example=deployed', name: 'Deployed contract' },
      { key: 'new=clarity', label: 'Clarity file…', base: 'example=clarity', name: 'Clarity file' },
    ],
    grammars: { lucid: lucidGrammar(), clarity: clarityGrammar(), json: json[0] },
    themes: { light: lucidLight, dark: lucidDark },
  };
}

// The link of the playground that opens an example of examples/, by its slug: the project that
// holds it, and its file when the project opens another first (`#template=dao&file=src/Council.luc`).
export function playgroundLink(data, slug) {
  const home = data.legacy[slug];
  if (!home) throw new Error(`site: the example ${slug} is in no project of the playground`);
  const project = data.examples.find(e => e.key === home.key);
  return `#${home.key}${home.open === project.open ? '' : `&file=${home.open}`}`;
}

// The module of wasm/build.sh, copied beside the data; the build fails without it.
export function copyWasm(to) {
  if (!existsSync(LUCID_WASM)) throw new Error(`site: ${LUCID_WASM} not found: build it with wasm/build.sh (rustup target add wasm32-unknown-unknown), or set LUCID_WASM`);
  copyFileSync(LUCID_WASM, to);
}
// Clarinet's check of wasm/clarinet/build.sh (v0.16, step 16f), its module and its bindings, copied
// into the folder `to`; the build fails without them.
export function copyClarinet(to) {
  for (const file of ['clarinet.js', 'clarinet_bg.wasm']) {
    if (!existsSync(join(CLARINET_PKG, file))) throw new Error(`site: ${join(CLARINET_PKG, file)} not found: build it with wasm/clarinet/build.sh, or set CLARINET_PKG`);
    copyFileSync(join(CLARINET_PKG, file), join(to, file));
  }
}
