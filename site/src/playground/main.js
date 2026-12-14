// The playground: a small project, built on each change by the compiler for WebAssembly
// (wasm/build.sh, through wasm/lucidc.mjs) as `lucidc build` builds it, Clarinet apart (v0.16,
// step 16b-2). The project is its files, `lucid.json` first; the list beside the editor shows what
// each one is (./project.js), and Shiki colours them (./render.js, loaded beside the compiler).
// Clarinet validates and lints the Clarity of every contract as `clarinet check` does in `lucidc
// build` (v0.16, step 16f): its check built for WebAssembly from its source (wasm/clarinet, through
// wasm/clarinet/clarinet.mjs), whose findings the compiler places at their Lucid line, as the
// command line does. The Clarinet SDK for the Web runs the contracts in a simnet, once Clarinet
// accepts them, and the run panel calls them in Lucid or in Clarity (v0.16, step 16c). Both load
// in the background once the page has compiled, the check first, or by a button when the browser
// asks to save data. The page says what it has checked, and nothing more: "Compiled" is lucidc's
// verdict, "Validated by Clarinet" Clarinet's.
//
// An example opens as `lucidc new` writes it, without `deny_warnings` (lib/playground.mjs): a
// warning is listed and the build goes on, unless the visitor adds it. What the visitor changes
// is the example's draft, one per example, kept in this browser (localStorage), and its link,
// which carries the files changed, added or deleted, compressed, up to 8,000 characters; beyond,
// the page offers the download. *Save as project* copies an example into a project of the visitor
// (v0.17, step 17j), one of *Your projects*, named, renamed and deleted, kept in this browser too;
// *New project* starts one: empty, or from a Clarity contract, converted or called. A link that
// carries files opens as a new project, or as the project of this browser that holds them, never
// over a draft or a project; a storage full is said, and the changes stay in the page. A project
// or a draft changed in another tab of this browser is shown as it is there (step 17k).
//
// A deployed contract is fetched as `lucidc deps add` fetches it (v0.16, step 16b-3), from the API
// of Hiro of its network, which answers any origin: the module decides what to fetch and what to
// write (`lucid_deps`), the page asks the network, and writes nothing until every contract is
// fetched and checked.
//
// *From a Clarity contract…*, in the select with *Empty*, opens its form in place of the project
// shown (step 17m): one field, the id of a deployed contract, or Clarity pasted, opened or dropped
// on the page, and two ways. *Convert it to Lucid*, the first, makes the project of `lucidc import`
// (below). *Call it from Lucid* fetches a deployed contract into a new project, named after it, as
// a dependency for the run panel to call (step 17k); Clarity pasted is not deployed, which it says
// in its place. A link `#deployed=SP….name` opens the form on that way, the id in the field, and
// nothing is fetched until the reader asks; a link `#convert=SP….name` converts it again. While the
// form is open, the address is its link, `#deployed=` and the id that its field holds.
//
// *Format* lays out the Lucid file in the editor as `lucidc fmt` lays out a file (v0.16, step 16d),
// by the compiler (`lucid_format`): one edit of the text area, which its undo takes back.
//
// The hover and the completion of the language server (v0.21, step 21c) answer in the editor from
// the compiler's last build (`lucid_hover`, `lucid_complete`): the hover after a pause of the
// pointer over a name or by Ctrl+K then Ctrl+I, the completion by Ctrl+Space and after a `.`. The
// hover starts with the problems at that place, as in VS Code (step 21e), in any file. The links
// to the documentation open in a new tab, so that the page keeps its state.
//
// *Convert to Lucid* writes the Clarity file in the editor in Lucid, as `lucidc import` writes it
// (v0.17, step 17g), by the compiler (`lucid_import`): a deployed contract fetched as the command
// fetches it, or a file with the version of Clarity that the reader gives. In this project (step
// 17j), as `lucidc import --into` converts it: a deployed contract keeps its id, a file its name.
// To a new project: the project of `lucidc import`, the original beside it for the run panel to
// call both. A refusal stands in Problems at its line. *Convert it to Lucid*, in the form of *From
// a Clarity contract…* (step 17l), converts a deployed contract by its id, or Clarity, to a new
// project. *Convert all to Lucid* (step 17n), on the heading *Dependencies* of any project, converts
// its deployed Clarity dependencies at their ids. What the import did is in the Lucid, in comments
// at their lines; whether the interface is still the original's, the build says (`original`).
//
// *Make it mine* (v0.22, step 22f), in the head of the editor on the Lucid of a contract at an id,
// makes a copy of it the project's own as `lucidc own` makes it (`lucid_own`): deployed from the
// project's address under its name, called by the project's own contracts, the original left at
// its id for the contracts at their ids that name it; *Undo* gives the project back. What still
// names the original's deployer in the copy is a note at its line, in the editor and in Problems.
//
// What an action gave is said on one line under the bar, which every action replaces (v0.17, step
// 17k): one line, in the ink of the page for what was done, warn or error for what was not; a
// contract by its name, `v0-vault-sbtc`, its id in the title of what shows it; the explanations in
// the documentation.
import { checkProject, epochOf, EPOCHS, prepare } from '../../../wasm/clarinet/clarinet.mjs';
import checkUrl from '../generated/clarinet_bg.wasm?url';
import dataUrl from '../generated/playground.json?url';
import sdkUrl from '@stacks/clarinet-sdk-wasm-browser/clarinet_sdk_bg.wasm?url';
import { about, allowed, bare, convertAll, counted, dependenciesToConvert, deployed, entriesOf, esc, fileOptions, fileRows, inline, kindOf, language, listed, nameProblem, named, NEW_TAB, NEW_TAB_SAID, ordered, originals, plain, problemsText, readManifest, readOnly, short, shortAddress, shortId } from './project.js';
import { deflate, inflate, LINK_LIMIT } from './link.js';
import playgroundTools from '../generated/webmcp-playground.json';
import { compiler } from '../webmcp/compiler.js';
import { registerTools } from '../webmcp/register.js';
import { zip } from './zip.js';

const root = document.querySelector('[data-playground]');
const $ = sel => root.querySelector(sel);
const input = $('.pg-input');
const layer = $('.pg-layer');
const gutter = $('.pg-gutter');
const scroller = $('.pg-source .pg-scroll');
const select = $('#pg-example');
const fileList = $('[data-files]');
const fileSelect = $('#pg-file');
const newForm = $('[data-new]');
const formProgress = newForm.querySelector('[data-form-progress]');
const renameForm = $('[data-rename]');
const addButton = $('[data-add]');
const statusBox = $('[data-status]');
const linkNote = $('[data-link-note]');
const copyButton = $('[data-copy-link]');
const downloadButton = $('[data-download]');
const resetButton = $('[data-reset]');
const saveButton = $('[data-save-project]');
const renameProjectButton = $('[data-rename-project]');
const deleteProjectButton = $('[data-delete-project]');
const projectForm = $('[data-project-form]');
const outTabs = $('[data-out-tabs]');
const outCode = $('[data-out-code]');
const outNote = $('[data-out-note]');
const problems = $('[data-problems]');
const runBox = $('[data-run]');
const formatButton = $('[data-format]');
const resetChainButton = $('[data-reset-chain]');
const convertButton = $('[data-convert]');
const convertForm = $('[data-convert-form]');
const ownButton = $('[data-own]');
const fromForm = $('[data-from-contract]');
const convertAllButton = $('.pg-filepick [data-convert-all]');
const startView = $('[data-start]');

// The accounts of the simnet: those that `clarinet new` writes in settings/Devnet.toml, the
// deployer and wallet_1 to wallet_8, each with its balance there, 100,000,000 STX (the faucet
// apart).
const DEPLOYER = 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM';
const ACCOUNTS = [
  ['deployer', DEPLOYER],
  ['wallet_1', 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5'],
  ['wallet_2', 'ST2CY5V39NHDPWSXMW9QDT3HC3GD6Q6XX4CFRK9AG'],
  ['wallet_3', 'ST2JHG361ZXG51QTKY2NQCVBPPRRE2KZB1HR05NNC'],
  ['wallet_4', 'ST2NEB84ASENDXKYGJPQW86YXQCEFEX2ZQPG87ND'],
  ['wallet_5', 'ST2REHHS5J3CERCRBEPMGH7921Q6PYKAADT7JP2VB'],
  ['wallet_6', 'ST3AM1A56AK2C1XAFJ4115ZSV26EB49BVQ10MGCS0'],
  ['wallet_7', 'ST3PF13W7Z0RRM42A8VZRVFQ75SV1K26RXEP8YGKJ'],
  ['wallet_8', 'ST3NBRSFKX28FQ2ZJ1MAKX58HKHSDGNV5N7R21XCP'],
];
const BALANCE = 100_000_000_000_000n;
// The example of a page opened without one, the longest link the page writes, and the entry of
// the select whose form starts a project from a Clarity contract.
const FIRST = 'example=token';
const FROM_CONTRACT = 'new=clarity';

let data, lucidc, lines;
// `files`: the text, the selection and the scroll of each file of the project; `active`: the one
// in the editor; `example`: the example shown, or the one that the project shown started from;
// `project`: the visitor's project shown, `{id, name}`, or null for an example; `origin`: what the
// page shows, the example as it is (`example`), its draft (`draft`) or a project (`project`);
// `shown`: the contracts of the last build that gave Clarity, `tab` the one to show; `unsaved`: why
// the last change is not stored.
// `refusal`: why the last conversion was refused, in Problems at its line until the project changes.
// `message`: what the last action gave, on the message line, `{text, tone, undo}`, `undo` what
// its action takes back (a snapshot) or does (`run`, `label`). `converted`: the files that a
// conversion wrote, by path, each with the hash of its text then, whose warnings are lints on the
// original while the text is the same (step 17l). A project made by a conversion from an id holds
// how, `convert`: `{id, deps, hash}`, the hash of its changes then, its link while they are the same.
// `notes`: what *Make it mine* noted in the copies, by path, each file's text then and its notes,
// `{text, notes: [{line, principal, kind, reason}]}`, until their line changes (step 22f).
const state = { notes: null, example: null, project: null, files: new Map(), active: null, origin: 'example', out: null, shown: [], tab: null, verdict: null, check: null, checkStatus: 'idle', plan: null, sdk: null, sdkStatus: 'idle', simnet: null, generation: 0, timings: {}, message: null, link: null, linkPending: false, refusal: null, unsaved: null, ready: false, converted: {} };
window.__playground = state;

const ms = t => (t < 10 ? t.toFixed(1) : Math.round(t)) + ' ms';
// A verdict in the bar; on a narrower screen, what follows it, its time or its reason, is left to
// its title, and a count of warnings stays (step 17k).
function setState(which, kind, text) {
  const el = $(`[data-${which}]`);
  el.dataset.state = kind;
  el.title = text;
  const [, head, more, tail] = /^(.+?)((?: in [\d.]+ ms|: .+?)?)((?:, \d+ warnings?)?(?:, \d+ lints? on the original)?)$/.exec(text);
  el.querySelector('[data-text]').innerHTML = `${esc(head)}<span class="pg-state__more">${esc(more)}</span>${esc(tail)}`;
}
const textOf = path => state.files.get(path)?.text;
// A hash of a text, to know it again (cyrb53, 53 bits): a file as a conversion wrote it, a project
// as its conversion gave it (step 17l).
function hashOf(text) {
  let h1 = 0xdeadbeef, h2 = 0x41c6ce57;
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    h1 = Math.imul(h1 ^ c, 2654435761);
    h2 = Math.imul(h2 ^ c, 1597334677);
  }
  h1 = Math.imul(h1 ^ (h1 >>> 16), 2246822507) ^ Math.imul(h2 ^ (h2 >>> 13), 3266489909);
  h2 = Math.imul(h2 ^ (h2 >>> 16), 2246822507) ^ Math.imul(h1 ^ (h1 >>> 13), 3266489909);
  return (4294967296 * (2097151 & h2) + (h1 >>> 0)).toString(36);
}
// Whether `path` is as a conversion wrote it: its warnings are lints on the original (step 17l).
const asConverted = path => state.files.has(path) && state.converted[path] === hashOf(textOf(path));
const lists = () => listed(readManifest(textOf('lucid.json')));
const texts = () => new Map([...state.files].map(([path, f]) => [path, f.text]));

// ---------------------------------------------------------------- the link and the draft
// The files compressed into the link, and back (./link.js).
// What the visitor changed: each file edited or added, by its text, and each deleted, null.
function edits() {
  const out = {};
  for (const [path, f] of state.files) if (state.example.files[path] !== f.text) out[path] = f.text;
  for (const path of Object.keys(state.example.files)) if (!state.files.has(path)) out[path] = null;
  return out;
}
const same = (a, b) => JSON.stringify(Object.entries(a).sort()) === JSON.stringify(Object.entries(b).sort());

// The link: `#template=nft` or `#example=token`, and `&edits=` the changes as JSON, compressed;
// `&file=src/Council.luc` opens that file first. A project of the visitor (v0.17, step 17j):
// `#project=ID`, its id in this browser, then the example it started from, its name and its
// changes, `#project=k2…&example=empty&name=Vault&edits=…`, none when it has none; a project whose
// changes are too long for a link, its id and its name only, `#project=k2…&name=Vault`, which says
// what it is but not what it holds (step 17k). A link that carries changes, or a project's, opens
// as a project: this browser's that holds them, or a new one; the draft of an example opens only
// from a link that carries what it holds, or from its own address reloaded. `#deployed=SP….name`
// opens the form of *From a Clarity contract…* on *Call it from Lucid*, the id in its field: nothing
// is asked of Hiro's API until the reader fetches it. The links of the playground before v0.16
// still open: `#example=collectible&files=…`, its paths from examples/, and the first one,
// `&source=…`, the main file only.
async function fromHash() {
  const params = new URLSearchParams(location.hash.slice(1));
  const byKey = key => data.examples.find(e => e.key === key);
  let example, changes = null, active, asked;
  // A conversion by id (step 17l), `#convert=SP….name&deps&lucidc=0.17.0`: converted again.
  if (params.has('convert')) {
    const convert = { id: params.get('convert').trim(), deps: params.has('deps'), version: params.get('lucidc') };
    return { example: byKey(FIRST) ?? data.examples[0], changes: null, active: allowed(params.get('file')) ? params.get('file') : undefined, convert };
  }
  // `#example=deployed` typed by hand is the form of *From a Clarity contract…* (step 17l).
  const typed = params.get('example') === 'deployed' && !params.has('project') && !params.has('edits');
  if (params.has('deployed') || typed) {
    example = data.examples.find(e => e.fetches);
    asked = (params.get('deployed') ?? '').trim();
  } else if (params.has('template')) example = byKey(`template=${params.get('template')}`);
  else if (params.has('example')) {
    const slug = params.get('example');
    const old = data.legacy[slug];
    if (old && (params.has('files') || params.has('source') || !byKey(`example=${slug}`))) {
      example = byKey(old.key);
      active = old.open;
      try {
        const given = params.get('files') ? JSON.parse(await inflate(params.get('files')))
          : params.get('source') ? { [old.open.slice('src/'.length)]: await inflate(params.get('source')) } : {};
        changes = {};
        for (const [path, text] of Object.entries(given ?? {})) {
          const moved = `src/${plain(path)}`;
          if (typeof text === 'string' && moved in example.files) changes[moved] = text;
        }
      } catch { changes = null; /* the example, as it is */ }
    } else example = byKey(`example=${slug}`);
  }
  if (example && !asked && params.get('edits')) {
    try {
      const given = JSON.parse(await inflate(params.get('edits')));
      changes = {};
      for (const [path, text] of Object.entries(given ?? {})) if (allowed(path) && (typeof text === 'string' || text === null)) changes[path] = text;
    } catch { changes = null; }
  }
  if (allowed(params.get('file'))) active = params.get('file');
  const project = params.get('project'), name = params.get('name')?.trim() || null;
  // Whether the link says what the project holds: the example it started from, with its changes.
  const holds = Boolean(example) && (changes !== null || !params.has('edits'));
  return { example: example ?? byKey(FIRST) ?? data.examples[0], changes: changes && Object.keys(changes).length ? changes : null, active, asked, project, name, holds };
}
// The link of the project, and its length: the example alone, or the project by its id and its
// name, when its changes are too long. The file in the editor, when the link would open another
// (step 17k): the contract fetched or converted, not the empty src/Main.luc nor lucid.json. A
// project that a conversion from an id made, as it made it (step 17l): `#convert=SP….name`, and
// `&deps` once its dependencies are converted, with the version of lucidc that converted it.
const changesHash = changes => hashOf(JSON.stringify(Object.entries(changes).sort()));
// The file that a conversion from an id opens on: its Lucid, which says where it comes from; not
// the Lucid of the original at its id, which *Convert all to Lucid* may write beside it.
const convertedOpen = () => [...state.files].find(([path, f]) => path.endsWith('.luc') && !lists().get(path)?.name.includes('.') && f.text.startsWith(`// Imported from ${state.project.convert.id}.\n`))?.[0];
async function linkFor() {
  const changes = edits();
  const p = state.project;
  const name = p && `&name=${encodeURIComponent(p.name)}`;
  const bare = p ? `#project=${p.id}&${state.example.key}${name}` : `#${state.example.key}`;
  const opened = p?.convert ? convertedOpen() : state.example.open;
  const file = state.active === [opened, ...ordered(state.files.keys())].find(path => state.files.has(path)) ? '' : `&file=${state.active}`;
  if (p?.convert && p.convert.hash === changesHash(changes)) {
    const hash = `#convert=${p.convert.id}${p.convert.deps ? '&deps' : ''}&lucidc=${data.version}${file}`;
    return { hash, length: hash.length, fits: true };
  }
  if (!Object.keys(changes).length) return { hash: bare + file, length: (bare + file).length, fits: true };
  const full = `${bare}&edits=${await deflate(JSON.stringify(changes))}${file}`;
  return full.length <= LINK_LIMIT ? { hash: full, length: full.length, fits: true } : { hash: p ? `#project=${p.id}${name}` : bare, length: full.length, fits: false };
}
// The address that the page wrote last in this tab (sessionStorage): found again by a reload or in
// the history, it is the page's own, which follows a change by 250 ms, and the draft of its example
// is newer than it (step 17k).
const ADDRESS = 'lucid-playground:address';
let hashTimer, hashRun = 0;
// `state.linkPending` holds from a change until the link that follows it is written.
// An address that changed after the change, a link opened or Back, is the visitor's, which its
// `hashchange` opens: the link is not written over it, which would leave that event nothing to open.
function writeHash(now = false) {
  clearTimeout(hashTimer);
  const run = ++hashRun;
  const at = location.hash;
  state.linkPending = true;
  hashTimer = setTimeout(async () => {
    const link = await linkFor();
    if (run !== hashRun) return;
    state.link = link;
    state.linkPending = false;
    // In the view of a new project, the address is the form's (`formLink`) until a project
    // opens, or *Cancel* gives back the one left.
    if (!away && location.hash === at) {
      if (location.hash !== link.hash) history.replaceState(null, '', link.hash);
      try { sessionStorage.setItem(ADDRESS, link.hash); } catch { /* a reload opens the link as another's */ }
    }
    paintLink();
  }, now ? 0 : 250);
}
// A link too long says so when it is asked for, by *Copy link*, not at rest (step 17l, D3); the
// button says it to a screen reader.
const linkText = link => `Link too long: ${link.length.toLocaleString('en')} characters, more than ${LINK_LIMIT.toLocaleString('en')}. Download the project to share it.`;
function paintLink() {
  const fits = state.link?.fits !== false;
  copyButton.textContent = 'Copy link';
  linkNote.textContent = fits ? '' : linkText(state.link);
  paintStatus();
}

// What this browser keeps (localStorage, which a write that does not fit refuses at once): one
// draft per example, its changes and the file in the editor; and each project of the visitor,
// under its id, its name, the example it started from, its changes and the file in the editor. A
// write refused is said until one succeeds: the changes stay in the page, and the download.
const draftKey = example => `lucid-playground:${example.key}`;
const PROJECT = 'lucid-playground:project:';
const UNSAVED = {
  full: 'Not saved: the storage of this browser is full, and your changes are only in this page.',
  blocked: 'Not saved: this browser stores nothing for this page, and your changes are only in it.',
};
function readStored(key) {
  try { return localStorage.getItem(key); } catch { return null; }
}
function readDraft(example) {
  try {
    const draft = JSON.parse(readStored(draftKey(example)));
    return draft?.edits && typeof draft.edits === 'object' ? draft : null;
  } catch { return null; }
}
// The text stored under the key of what the page shows: the draft of its example, or its project.
const storedKey = () => (state.project ? PROJECT + state.project.id : draftKey(state.example));
function store(key, raw) {
  try {
    if (raw === null) localStorage.removeItem(key);
    else localStorage.setItem(key, raw);
    state.unsaved = null;
    return true;
  } catch (e) {
    state.unsaved = /quota/i.test(`${e?.name} ${e?.message}`) ? UNSAVED.full : UNSAVED.blocked;
    return false;
  }
}
// With them, what a conversion wrote (`converted`) and how a project was converted (`convert`).
function saveDraft() {
  const changes = edits();
  const converted = Object.keys(state.converted).length ? { converted: state.converted } : {};
  if (state.project) store(storedKey(), JSON.stringify({ name: state.project.name, base: state.example.key, edits: changes, active: state.active, ...converted, ...(state.project.convert && { convert: state.project.convert }) }));
  else store(storedKey(), Object.keys(changes).length ? JSON.stringify({ edits: changes, active: state.active, ...converted }) : null);
}
// The projects of this browser, by name, the one shown among them even when it could not be
// stored.
function projects() {
  const found = [];
  try {
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i);
      if (!key?.startsWith(PROJECT)) continue;
      const p = readProject(key.slice(PROJECT.length));
      if (p) found.push(p);
    }
  } catch { /* none to read */ }
  if (state.project && !found.some(p => p.id === state.project.id)) found.push({ ...state.project, base: state.example.key, edits: edits() });
  return found.sort((a, b) => a.name.localeCompare(b.name, 'en', { sensitivity: 'base' }) || (a.id < b.id ? -1 : 1));
}
function readProject(id) {
  try {
    const p = JSON.parse(readStored(PROJECT + id));
    return typeof p?.name === 'string' && p.edits && typeof p.edits === 'object' && data.examples.some(e => e.key === p.base) ? { ...p, id } : null;
  } catch { return null; }
}
// A name that no other project of this browser has: `Vault`, else `Vault 2`, `Vault 3`…
function freeName(name, except = null) {
  const taken = new Set(projects().filter(p => p.id !== except).map(p => p.name.toLowerCase()));
  let out = name, n = 1;
  while (taken.has(out.toLowerCase())) out = `${name} ${++n}`;
  return out;
}
// A new project, from the example `example` and its `changes`, named `name` or the next free one,
// stored and shown; `convert`, how a conversion from an id made it, and `converted`, the files that
// a conversion wrote (step 17l).
function createProject(example, name, { changes = {}, active = null, convert = null, converted = {} } = {}) {
  const project = { id: `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`, name: freeName(name), ...(convert && { convert: { ...convert, hash: changesHash(changes) } }) };
  open(example, { changes, active, origin: 'project', project, converted });
  saveDraft();
  paintSelect();
  paintStatus();
  writeHash(true);
  return project;
}
function openProject(id, active = null, keep = null) {
  const p = readProject(id);
  if (!p) return false;
  open(data.examples.find(e => e.key === p.base), { changes: p.edits, active: active ?? p.active, origin: 'project', project: { id, name: p.name, ...(p.convert && { convert: p.convert }) }, converted: p.converted, keep });
  return true;
}

// The select: the visitor's projects, the projects to start, then the examples.
function paintSelect() {
  const mine = projects();
  const option = (value, label) => `<option value="${esc(value)}">${esc(label)}</option>`;
  const group = (label, options) => `<optgroup label="${esc(label)}">${options.join('')}</optgroup>`;
  select.innerHTML = [
    ...(mine.length ? [group('Your projects', mine.map(p => option(`project=${p.id}`, p.name)))] : []),
    group('New project', data.news.map(n => option(n.key, n.label))),
    ...data.groups.map(([label, keys]) => group(label, keys.map(k => option(k, data.examples.find(e => e.key === k).label)))),
  ].join('');
  select.value = away ? FROM_CONTRACT : state.project ? `project=${state.project.id}` : state.example.key;
}
// The form of *From a Clarity contract…*, in a view of its own in place of the files, the editor,
// the Clarity and the run, the select on it (step 17m): starting a project leaves the one shown,
// which nothing changes until the new one is made, and *Cancel* gives it back as it was, its
// scroll with it, the caret kept by the editor, and its link.
let away = null;
function leaveWorkspace() {
  away ??= { scrolls: [...root.querySelectorAll('.pg-scroll, .pg-filelists, .pg-head')].map(el => [el, el.scrollTop, el.scrollLeft]), y: scrollY };
  startView.hidden = false;
  root.classList.add('is-starting');
  select.value = FROM_CONTRACT;
  paintTitle();
}
function backToWorkspace() {
  if (!away) return;
  const { scrolls, y } = away;
  away = null;
  root.classList.remove('is-starting');
  startView.hidden = true;
  for (const [el, top, left] of scrolls) Object.assign(el, { scrollTop: top, scrollLeft: left });
  scrollTo(scrollX, y);
  paintSelect();
  paintTitle();
  writeHash();
}

// The message line: what the last action gave, with its action (Undo, Back to, Cancel); else a
// storage full, a link too long, or a draft or a project kept in this browser. A refusal or a
// warning stands before a storage full, which stands before what was done.
// A conversion's message counts the lints on the original once Clarinet has validated the project
// (`lints`, step 17l): ` · 12 lints on the original`, on the same line.
// What an agent did through the tools of the page (step 22i) is said there too, marked as the
// agent's (`agent`), each message anew; what it is doing, a fetch or a conversion in progress
// (`agent: 'progress'`, step 22k), marked but not lit, so that the line lights once, when it is done.
let paintedStatus = null, agentSaid = 0;
function say(text, { tone = 'ok', undo = null, lints = false, agent = false } = {}) {
  const progress = agent === 'progress';
  state.message = { text, tone, undo, lints, agent: agent && (progress ? agentSaid : ++agentSaid), progress };
  paintStatus();
}
function paintStatus() {
  const m = state.message && { ...state.message };
  const lints = m?.lints && state.verdict?.generation === state.generation && !state.verdict.refused ? lintsOnOriginal().length : 0;
  if (lints) m.text = `${m.text} · ${counted(lints, 'lint')} on the original`;
  const line = m && (m.tone !== 'ok' || !state.unsaved) ? m
    : state.unsaved ? { text: state.unsaved, tone: 'warn', unsaved: true }
    : state.origin === 'project' ? { text: 'Your project, saved in this browser', tone: 'quiet', mark: true }
    : state.origin === 'draft' ? { text: 'Your draft, saved in this browser', tone: 'quiet', mark: true }
    : { text: '', tone: 'quiet' };
  // A message names a contract by its name, the whole in its title; `code` for its backquotes.
  const shown = inline(short(line.text));
  const action = line.undo ? `<button type="button" class="pg-link" data-undo>${esc(line.undo.label ?? 'Undo')}</button>` : '';
  const agent = line.agent !== undefined && line.agent !== false;
  const mark = agent ? `<span class="pg-status__agent${line.progress ? ' pg-status__agent--busy' : ''}" aria-hidden="true"></span>` : line.mark ? '<span class="pg-status__mark" aria-hidden="true"></span>' : '';
  const html = `${mark}<span class="pg-status__text${agent && !line.progress ? ' pg-status__text--agent' : ''}"${line.unsaved ? ' data-unsaved' : ''}${agent ? ` data-agent="${line.agent}"` : ''} title="${esc(bare(line.text))}">${shown}</span>${action}`;
  // Painted again only when it changes: its action keeps the focus.
  if (paintedStatus !== html) statusBox.innerHTML = paintedStatus = html;
  statusBox.dataset.tone = line.tone;
  statusBox.dataset.origin = state.origin;
  const mine = Boolean(state.project);
  resetButton.hidden = saveButton.hidden = mine;
  renameProjectButton.hidden = deleteProjectButton.hidden = !mine || !projectForm.hidden;
  resetButton.disabled = !Object.keys(edits()).length;
}
// After a change of the files: the draft or the project stored, the link written; the message of
// the last action gone, and *Convert all to Lucid* in progress cancelled, which it would make stale
// (step 17n).
function changed() {
  if (converting?.all) cancelConvert();
  state.message = null;
  state.refusal = null;
  state.origin = state.project ? 'project' : Object.keys(edits()).length ? 'draft' : 'example';
  saveDraft();
  writeHash();
  paintStatus();
}
// What an action that removes something keeps, to undo it.
function snapshot() {
  return { files: new Map([...state.files].map(([p, f]) => [p, { ...f }])), active: state.active, origin: state.origin, stored: readStored(storedKey()), example: state.example, project: state.project, converted: { ...state.converted }, notes: state.notes && structuredClone(state.notes) };
}
// The warnings of the last build in the files as a conversion wrote them: lints on the original,
// which the conversion keeps as they were (step 17l).
const lintsOnOriginal = () => (state.out?.diagnostics ?? []).filter(d => d.severity === 'warning' && asConverted(fileOf(d)));
function undo() {
  const s = state.message?.undo;
  if (s?.run) { state.message = null; s.run(); return; }
  if (!s || s.example !== state.example || s.project?.id !== state.project?.id) return;
  state.files = s.files;
  state.origin = s.origin;
  state.converted = s.converted;
  state.notes = s.notes;
  state.project = s.project;
  state.message = null;
  store(storedKey(), s.stored);
  paintAbout();
  state.active = null;
  show(s.active);
  invalidate();
  compile();
  writeHash();
  paintStatus();
  input.focus();
}
statusBox.addEventListener('click', e => {
  if (e.target.closest('[data-undo]')) undo();
});

// ---------------------------------------------------------------- the editor
function charToUnit(text, column) {
  // A column of lucidc counts characters; the editor counts UTF-16 code units.
  let units = 0, chars = 1;
  for (const ch of text) { if (chars >= column) break; units += ch.length; chars++; }
  return units + Math.max(0, column - chars);
}
const fileOf = d => (d.file ? plain(d.file) : null);
// The problems shown: a conversion refused, then those of the last build, then the notes of
// *Make it mine*.
const problemsOf = () => [...(state.refusal ? [state.refusal] : []), ...(state.out?.diagnostics ?? []), ...notesShown()];
// The notes of *Make it mine* where their line is as it was (step 22f): an edit of a file keeps
// the notes of the lines above and below what it changed, those below moved with it, and drops
// those of the lines that it changed; a file removed drops its notes. Each a problem of the lowest
// severity, `info`, at the principal that it is about in its line.
function notesShown() {
  if (!state.notes) return [];
  const shown = [];
  for (const [path, at] of Object.entries(state.notes)) {
    const text = textOf(path);
    if (text === undefined) { delete state.notes[path]; continue; }
    if (text !== at.text) {
      const a = at.text.split('\n'), b = text.split('\n');
      let top = 0, end = 0;
      while (top < a.length && top < b.length && a[top] === b[top]) top++;
      while (end < a.length - top && end < b.length - top && a[a.length - 1 - end] === b[b.length - 1 - end]) end++;
      at.notes = at.notes.flatMap(n => (n.line <= top ? [n] : n.line > a.length - end ? [{ ...n, line: n.line + b.length - a.length }] : []));
      at.text = text;
    }
    const rows = text.split('\n');
    for (const n of at.notes) shown.push(noteProblem(path, rows[n.line - 1] ?? '', n));
  }
  return shown;
}
const columnAt = (row, unit) => [...row.slice(0, unit)].length + 1;
function noteProblem(file, row, { line, principal, kind, reason }) {
  // `'SP…` alone, or `'SP….name` whole; the line itself when it is not there.
  const found = new RegExp(`'${principal.replace(/[.]/g, '\\.')}${kind === 'address' ? '(?![\\w.])' : '(?![\\w-])'}`).exec(row);
  const indent = row.length - row.trimStart().length;
  const [from, to] = found ? [found.index, found.index + found[0].length] : [indent, row.trimEnd().length];
  const message = kind === 'address' ? reason : `\`${principal}\`, ${reason}`;
  return { severity: 'info', origin: 'own', file, message, range: { start: { line, column: columnAt(row, from) }, end: { line, column: columnAt(row, to) } } };
}
function marksOf(diagnostics, file, source) {
  const rows = source.split('\n');
  const marks = [];
  for (const d of diagnostics) {
    if (!d.range || fileOf(d) !== file) continue;
    const kind = d.severity === 'error' || d.severity === 'info' ? d.severity : 'warning';
    const { start, end } = d.range;
    for (let line = start.line; line <= end.line; line++) {
      const text = rows[line - 1] ?? '';
      const from = line === start.line ? charToUnit(text, start.column) : 0;
      const to = line === end.line ? charToUnit(text, end.column) : text.length;
      marks.push({ line: line - 1, from, to: Math.max(to, from), kind });
    }
  }
  return marks;
}
function paintSource() {
  const started = performance.now();
  const source = input.value;
  const marks = marksOf(problemsOf(), state.active, source);
  layer.innerHTML = lines(source, language(state.active), marks).join('\n') + '\n';
  const count = source.split('\n').length;
  if (Number(gutter.dataset.lines) !== count) {
    gutter.textContent = Array.from({ length: count }, (_, i) => i + 1).join('\n');
    gutter.dataset.lines = count;
  }
  state.timings.highlight = performance.now() - started;
}
function insert(text) {
  if (document.execCommand('insertText', false, text)) return;
  input.setRangeText(text, input.selectionStart, input.selectionEnd, 'end');
  input.dispatchEvent(new Event('input'));
}
let escaped = false;
input.addEventListener('keydown', e => {
  const unit = state.active?.endsWith('.json') ? '  ' : '    ';
  if (e.key === 'Escape') { escaped = true; return; }
  // Shift+Alt+F, as in VS Code: the key F, whatever character Alt makes of it (macOS).
  if (e.shiftKey && e.altKey && !e.ctrlKey && !e.metaKey && (e.code === 'KeyF' || e.key.toLowerCase() === 'f')) {
    e.preventDefault();
    format();
    return;
  }
  if (e.key === 'Tab' && !e.shiftKey && !escaped && !e.ctrlKey && !e.metaKey && !e.altKey) { e.preventDefault(); insert(unit); }
  else if (e.key === 'Enter' && !e.shiftKey && !e.ctrlKey && !e.metaKey && !e.altKey) {
    const before = input.value.slice(0, input.selectionStart);
    const line = before.slice(before.lastIndexOf('\n') + 1);
    const indent = line.match(/^ */)[0] + (/[{(\[]\s*$/.test(line) ? unit : '');
    e.preventDefault();
    insert('\n' + indent);
  }
  escaped = false;
});
// The editor grows with its text inside its own scroller: the caret is kept in view by hand.
function revealCaret() {
  const style = getComputedStyle(input);
  const lineHeight = parseFloat(style.lineHeight);
  const top = parseFloat(style.paddingTop);
  const row = input.value.slice(0, input.selectionEnd).split('\n').length - 1;
  const y = top + row * lineHeight;
  if (y < scroller.scrollTop) scroller.scrollTop = y - 4;
  else if (y + lineHeight > scroller.scrollTop + scroller.clientHeight) scroller.scrollTop = y + lineHeight - scroller.clientHeight + 8;
}
let compileTimer;
function scheduleCompile() {
  clearTimeout(compileTimer);
  compileTimer = setTimeout(compile, 120);
}
// An edit of the text area: the file changed, painted, and built soon.
function edited() {
  state.files.get(state.active).text = input.value;
  paintSource();
  revealCaret();
  changed();
  invalidate();
  scheduleCompile();
}
// Format paints after its edit, not during it: Chrome takes some 600 ms to insert the 4 KB of
// Collectible when the layer is painted during the insertion, 18 ms when it is painted after.
let quiet = false;
input.addEventListener('input', () => quiet || edited());
input.addEventListener('keyup', revealCaret);
input.addEventListener('click', revealCaret);
function selectRange(d) {
  const file = fileOf(d);
  if (!d.range || !state.files.has(file)) return;
  if (file !== state.active) show(file);
  const rows = input.value.split('\n');
  const offset = (line, column) => rows.slice(0, line - 1).reduce((n, r) => n + r.length + 1, 0) + charToUnit(rows[line - 1] ?? '', column);
  input.focus({ preventScroll: true });
  input.setSelectionRange(offset(d.range.start.line, d.range.start.column), offset(d.range.end.line, d.range.end.column));
  revealSelection();
}
// A jump to a place of the text (a problem, the first error of Format, a refusal of a conversion),
// as an editor goes to a problem: its line centred in the editor when it is out of view or within
// three lines of an edge, left where it is otherwise; the start of the selection in view across,
// with four characters of margin, a third of the way in when the view moves; the editor in the
// window. Typing keeps the caret in view with the least scroll (`revealCaret`).
function revealSelection() {
  const m = metrics();
  const { row, col } = screenOf(input.value, input.selectionStart);
  const y = m.top + row * m.line, top = scroller.scrollTop, height = scroller.clientHeight;
  if (y < top + 3 * m.line || y + m.line > top + height - 3 * m.line) scroller.scrollTop = y + m.line / 2 - height / 2;
  const side = gutter.offsetWidth, x = side + m.left + col * m.char, margin = 4 * m.char;
  const left = scroller.scrollLeft, width = scroller.clientWidth;
  if (x < left + side + margin || x > left + width - margin) scroller.scrollLeft = Math.max(0, x - side - Math.max(margin, (width - side) / 3));
  const shown = scroller.getBoundingClientRect();
  if (shown.top < 0 || shown.bottom > innerHeight) scroller.scrollIntoView({ block: 'nearest' });
}

// ---------------------------------------------------------------- hover and completion
// What a name is, and what may be written (v0.21, step 21c): the hover and the completion of the
// language server, answered by the compiler from its last build (`lucid_hover`, `lucid_complete`),
// in Lucid files. The text area draws no text of its own: a place of the text and a point of the
// screen are reckoned from its metrics, the width of a character of its monospace font and its
// line height, a tab to the next multiple of 4. The hover shows after a pause of the pointer over a
// name, or by Ctrl+K then Ctrl+I at the caret, as in VS Code; the editor takes Ctrl+K while it has
// the focus, and Ctrl+K again opens the site's search. Over a squiggle, in any file, it starts with
// the problems there, as Problems lists them, the errors first (step 21e): the text area hides the
// layer that draws the squiggles from the pointer. The completion opens by Ctrl+Space and after a
// `.`, the list filtered as the word is typed. Both float above the page (the popover API), so that
// no scroller cuts them.
const hoverBox = $('[data-hover]');
const menuBox = $('[data-complete]');
const editorSaid = $('[data-editor-said]');
const hintText = $('[data-hint]');
const layered = typeof HTMLElement.prototype.showPopover === 'function';
for (const box of [hoverBox, menuBox]) box.removeAttribute(layered ? 'hidden' : 'popover');
const isOpen = box => (layered ? box.matches(':popover-open') : !box.hidden);
function openBox(box) {
  if (isOpen(box)) return;
  if (layered) box.showPopover();
  else box.hidden = false;
}
function closeBox(box) {
  if (!isOpen(box)) return;
  if (layered) box.hidePopover();
  else box.hidden = true;
}
// The metrics of the text area: its line height, its padding, and the width of a character,
// measured on a run of them in its font.
const probe = Object.assign(document.createElement('span'), { className: 'pg-code pg-probe', textContent: '0'.repeat(64) });
probe.setAttribute('aria-hidden', 'true');
$('.pg-source').append(probe);
function metrics() {
  const style = getComputedStyle(input);
  return { line: parseFloat(style.lineHeight), top: parseFloat(style.paddingTop), left: parseFloat(style.paddingLeft), char: probe.getBoundingClientRect().width / 64 };
}
// The row of a UTF-16 offset of the text, and its column on the screen, in characters.
function screenOf(text, at) {
  const from = text.lastIndexOf('\n', at - 1) + 1;
  let col = 0;
  for (const ch of text.slice(from, at)) col = ch === '\t' ? (Math.floor(col / 4) + 1) * 4 : col + 1;
  return { row: text.slice(0, from).split('\n').length - 1, col };
}
// The UTF-16 offset under a point of the screen, inside the text of its line or on the character
// after its end, where the squiggle of an empty range stands; null elsewhere.
function offsetAt(x, y) {
  const m = metrics(), rect = input.getBoundingClientRect();
  const row = Math.floor((y - rect.top - m.top) / m.line);
  const across = (x - rect.left - m.left) / m.char;
  const rows = input.value.split('\n');
  if (row < 0 || row >= rows.length || across < 0) return null;
  const start = rows.slice(0, row).reduce((n, r) => n + r.length + 1, 0);
  let col = 0, unit = 0;
  for (const ch of rows[row]) {
    const next = ch === '\t' ? (Math.floor(col / 4) + 1) * 4 : col + 1;
    if (across < next) return start + unit;
    col = next;
    unit += ch.length;
  }
  return across < col + 1 ? start + unit : null;
}
// A place of the compiler, its line and its column in characters, both from 1, from a UTF-16
// offset; and back.
function placeOf(text, at) {
  const from = text.lastIndexOf('\n', at - 1) + 1;
  return { line: text.slice(0, from).split('\n').length, column: [...text.slice(from, at)].length + 1 };
}
function offsetOf(text, { line, column }) {
  const rows = text.split('\n');
  return rows.slice(0, line - 1).reduce((n, r) => n + r.length + 1, 0) + charToUnit(rows[line - 1] ?? '', column);
}
// A box under the line of an offset of the text, or over it when it does not fit under, within the
// window.
function placeBox(box, at) {
  const m = metrics(), rect = input.getBoundingClientRect();
  const { row, col } = screenOf(input.value, at);
  const x = rect.left + m.left + col * m.char, y = rect.top + m.top + row * m.line;
  box.style.left = '0px';
  box.style.top = '0px';
  const { width, height } = box.getBoundingClientRect();
  const below = y + m.line + 2;
  const fits = below + height <= innerHeight - 8 || y - height - 2 < 8;
  box.style.left = `${Math.max(8, Math.min(x - 1, innerWidth - width - 8))}px`;
  box.style.top = `${fits ? below : y - height - 2}px`;
}
// Whether the line of an offset is in the view of the editor's scroller.
function inView(at) {
  const m = metrics(), rect = input.getBoundingClientRect(), view = scroller.getBoundingClientRect();
  const y = rect.top + m.top + screenOf(input.value, at).row * m.line;
  return y >= view.top && y + m.line <= view.bottom;
}
const tell = text => { editorSaid.textContent = ''; editorSaid.textContent = text; };
const lucidFile = () => state.ready && state.active?.endsWith('.luc');

// The Markdown of a hover, as the language server writes it, as HTML: code blocks coloured as the
// editor colours them, paragraphs, lists, inline code, bold, emphasis, line breaks and links; the
// rest as text, and all text escaped, since a doc comment is the author's Markdown. A link to a page
// of the documentation on GitHub leads to the site's, in a new tab.
const GITHUB_DOCS = 'https://github.com/bertho-zero/lucid/blob/main/docs/';
function siteLink(url) {
  if (url.startsWith(GITHUB_DOCS)) {
    const [file, anchor] = url.slice(GITHUB_DOCS.length).split('#');
    if (/^[\w-]+\.md$/.test(file)) return `../docs/${file.slice(0, -3).toLowerCase()}/${anchor ? `#${anchor}` : ''}`;
  }
  return /^https?:\/\/[^\s"<>]+$/.test(url) ? url : null;
}
function spanned(text, links = true) {
  let html = '', at = 0;
  for (const m of text.matchAll(/`([^`]+)`|\[([^\]]+)\]\(((?:[^()\s]|\([^()\s]*\))+)\)|\*\*([^*]+)\*\*|\*([^*\s][^*]*)\*| {2,}\n/g)) {
    html += esc(text.slice(at, m.index).replace(/\n/g, ' '));
    at = m.index + m[0].length;
    const href = m[2] && links ? siteLink(m[3]) : null;
    if (m[1] !== undefined) html += `<code>${esc(m[1])}</code>`;
    else if (m[2] !== undefined) html += href ? `<a href="${esc(href)}" ${NEW_TAB}>${spanned(m[2], false)}${NEW_TAB_SAID}</a>` : spanned(m[2], false);
    else if (m[4] !== undefined) html += `<strong>${spanned(m[4], links)}</strong>`;
    else if (m[5] !== undefined) html += `<em>${spanned(m[5], links)}</em>`;
    else html += '<br>';
  }
  return html + esc(text.slice(at).replace(/\n/g, ' '));
}
function rendered(markdown) {
  const out = [];
  let para = [], list = null;
  const flush = () => {
    if (para.length) out.push(`<p>${spanned(para.join('\n'))}</p>`);
    if (list) out.push(`<ul>${list.map(item => `<li>${spanned(item)}</li>`).join('')}</ul>`);
    para = [];
    list = null;
  };
  const rows = markdown.split('\n');
  for (let i = 0; i < rows.length; i++) {
    const row = rows[i], fence = /^```(\w*)\s*$/.exec(row), item = /^\s*[-*] (.*)$/.exec(row);
    if (fence) {
      flush();
      const code = [];
      while (++i < rows.length && !/^```\s*$/.test(rows[i])) code.push(rows[i]);
      const lang = ['lucid', 'clarity'].includes(fence[1]) ? fence[1] : null;
      out.push(`<pre class="pg-code pg-hover__code">${lang && lines ? lines(code.join('\n'), lang).join('\n') : esc(code.join('\n'))}</pre>`);
    } else if (!row.trim()) flush();
    else if (item) {
      if (para.length) { const kept = list; list = null; flush(); list = kept; }
      (list ??= []).push(item[1]);
    } else if (list && /^\s+\S/.test(row)) list[list.length - 1] += `\n${row.trim()}`;
    else {
      if (list) flush();
      para.push(row);
    }
  }
  flush();
  return out.join('');
}

// The hover: the range of what it shows, `{from, to}` in UTF-16, and how it was asked for.
let hovered = null, hoverTimer = 0, leaveTimer = 0;
function hideHover() {
  clearTimeout(leaveTimer);
  if (!hovered) return;
  hovered = null;
  closeBox(hoverBox);
  input.setAttribute('aria-describedby', 'pg-editor-hint');
}
// …and the one that the pointer was about to show.
function cancelHover() {
  clearTimeout(hoverTimer);
  hideHover();
}
// The problems of the file in the editor at an offset (step 21e), those of Problems: under the
// pointer, those whose range holds the character; at the caret, those whose range touches it; an
// empty range at its place. The errors first, each problem once, with its range in UTF-16.
function problemsAt(at, caret) {
  const text = input.value, seen = new Set();
  return problemsOf().filter(d => d.range && fileOf(d) === state.active)
    .map(d => ({ d, from: offsetOf(text, d.range.start), to: offsetOf(text, d.range.end) }))
    .filter(({ from, to }) => (to <= from ? at === from : from <= at && (caret ? at <= to : at < to)))
    .sort((a, b) => rank(a.d) - rank(b.d))
    .filter(({ d }) => {
      const key = `${d.severity}\n${d.name ?? d.origin}\n${d.message}`;
      return !seen.has(key) && seen.add(key);
    });
}
// A problem in the hover, as Problems shows it: its icon, its rule, its message with its code, and
// `?` to its section of Warnings; and as a screen reader is told it.
const problemHtml = ({ d }) => `<li class="pg-hover__problem pg-prule--${esc(d.severity)}">${ICONS[d.severity] ?? ''}`
  + `<p class="pg-hover__said"><span class="pg-sr">${esc(d.severity)}: </span>${ruleName(d)} ${inline(d.message)}</p>${helpLink(d)}</li>`;
const problemSaid = ({ d }) => `${d.severity}: ${d.name ?? originName(d)}, ${bare(d.message).replace(/[^.]$/, '$&.')}`;
// The hover at an offset: `pointer` after a pause over it, `key` at the caret. The problems there,
// then, in a Lucid file, what the name there is.
function showHover(at, how) {
  if (!state.ready || !state.active || menu) return;
  const text = input.value;
  const found = problemsAt(at, how === 'key');
  let out = {};
  if (lucidFile()) {
    const started = performance.now();
    out = lucidc.hover({ file: state.active, text, ...placeOf(text, at) });
    state.timings.hover = performance.now() - started;
  }
  if (!out.markdown && !found.length) {
    hideHover();
    if (how === 'key') tell('Nothing to show at the caret.');
    return;
  }
  const doc = out.markdown ? rendered(out.markdown) : '';
  hoverBox.innerHTML = (found.length ? `<ul class="pg-hover__problems" role="list">${found.map(problemHtml).join('')}</ul>` : '') + doc;
  // The box stays while the pointer is over what all of it is about.
  const spans = out.markdown ? [...found, { from: offsetOf(text, out.range.start), to: offsetOf(text, out.range.end) }] : found;
  hovered = { from: Math.max(...spans.map(r => r.from)), to: Math.min(...spans.map(r => r.to)), how };
  hoverBox.scrollTop = 0;
  openBox(hoverBox);
  placeBox(hoverBox, hovered.from);
  input.setAttribute('aria-describedby', 'pg-editor-hint pg-hover');
  if (how === 'key') {
    const named = Object.assign(document.createElement('div'), { innerHTML: doc }).textContent;
    tell([...found.map(problemSaid), named].join(' ').replace(/\s+/g, ' ').trim());
  }
}
// The pointer, not a touch: a pause over a name or a squiggle shows the hover; a move off it hides
// it, unless it goes into the hover, which stays while the pointer is over it.
input.addEventListener('pointermove', e => {
  if (e.pointerType === 'touch' || e.buttons) return;
  const at = offsetAt(e.clientX, e.clientY);
  if (hovered && at !== null && at >= hovered.from && at <= hovered.to) { clearTimeout(leaveTimer); return; }
  clearTimeout(hoverTimer);
  if (hovered?.how === 'pointer') { clearTimeout(leaveTimer); leaveTimer = setTimeout(hideHover, 300); }
  if (at !== null) hoverTimer = setTimeout(() => showHover(at, 'pointer'), 400);
});
input.addEventListener('pointerleave', () => {
  clearTimeout(hoverTimer);
  if (hovered?.how === 'pointer') leaveTimer = setTimeout(hideHover, 300);
});
hoverBox.addEventListener('pointerenter', () => clearTimeout(leaveTimer));
hoverBox.addEventListener('pointerleave', () => { if (hovered?.how === 'pointer') leaveTimer = setTimeout(hideHover, 300); });
input.addEventListener('pointerdown', cancelHover);
input.addEventListener('blur', () => { if (hovered?.how === 'key') cancelHover(); closeMenu(); });

// The completion: the items given, from the start of the word they replace (UTF-16), those that
// the word typed so far begins, and the one chosen.
let menu = null;
function closeMenu() {
  if (!menu) return;
  menu = null;
  closeBox(menuBox);
  for (const name of ['aria-activedescendant', 'aria-controls', 'aria-autocomplete']) input.removeAttribute(name);
}
// `asked`: by Ctrl+Space, which says when there is nothing to propose; not after a `.`.
function openMenu(asked = false) {
  cancelHover();
  if (!lucidFile() || input.readOnly || input.selectionStart !== input.selectionEnd) return;
  const text = input.value, caret = input.selectionEnd;
  const started = performance.now();
  const out = lucidc.complete({ file: state.active, text, ...placeOf(text, caret) });
  state.timings.complete = performance.now() - started;
  if (!out.items?.length) {
    closeMenu();
    if (asked) tell('Nothing to complete here.');
    return;
  }
  menu = { start: offsetOf(text, out.range.start), items: out.items, shown: [], chosen: 0 };
  filterMenu(true);
}
// The items that the word typed begins, whatever its case, in the order given; none once the
// caret leaves the word or the word ends.
function filterMenu(opened = false) {
  if (!menu) return;
  const caret = input.selectionEnd, typed = input.value.slice(menu.start, caret);
  if (input.selectionStart !== caret || caret < menu.start || !(typed.startsWith('`') ? /^`[\w-]*`?$/ : /^\w*$/).test(typed)) { closeMenu(); return; }
  const lower = typed.toLowerCase();
  const kept = menu.shown[menu.chosen];
  menu.shown = menu.items.filter(i => i.label.toLowerCase().startsWith(lower));
  if (!menu.shown.length) { closeMenu(); return; }
  menu.chosen = Math.max(0, menu.shown.indexOf(kept));
  menuBox.innerHTML = menu.shown.map((item, i) => `<li role="option" id="pg-complete-${i}" data-item="${i}" aria-selected="${i === menu.chosen}">`
    + `<span class="pg-complete__label"><span class="pg-complete__typed">${esc(item.label.slice(0, typed.length))}</span>${esc(item.label.slice(typed.length))}</span>`
    + `<span class="pg-complete__detail">${esc(item.detail || item.kind)}</span></li>`).join('');
  input.setAttribute('aria-controls', 'pg-complete');
  input.setAttribute('aria-autocomplete', 'list');
  openBox(menuBox);
  placeBox(menuBox, menu.start);
  choose(menu.chosen);
  if (opened) tell(`${counted(menu.shown.length, 'completion')}; up and down to choose, Enter or Tab to write it, Escape to close.`);
}
function choose(i) {
  const n = menu.shown.length;
  menu.chosen = (i + n) % n;
  for (const option of menuBox.children) option.setAttribute('aria-selected', String(Number(option.dataset.item) === menu.chosen));
  const option = menuBox.children[menu.chosen];
  input.setAttribute('aria-activedescendant', option.id);
  if (option.offsetTop < menuBox.scrollTop) menuBox.scrollTop = option.offsetTop;
  else if (option.offsetTop + option.offsetHeight > menuBox.scrollTop + menuBox.clientHeight) menuBox.scrollTop = option.offsetTop + option.offsetHeight - menuBox.clientHeight;
}
// The item chosen, written over the word typed: what it adds to the word, or the word replaced
// when their cases differ; one edit, which the undo takes back.
function acceptItem() {
  const item = menu.shown[menu.chosen], start = menu.start, caret = input.selectionEnd;
  const typed = input.value.slice(start, caret);
  closeMenu();
  if (!item.label.startsWith(typed)) input.setSelectionRange(start, caret);
  insert(item.label.startsWith(typed) ? item.label.slice(typed.length) : item.label);
}
menuBox.addEventListener('mousedown', e => e.preventDefault());
menuBox.addEventListener('click', e => {
  const option = e.target.closest('[data-item]');
  if (!option || !menu) return;
  choose(Number(option.dataset.item));
  acceptItem();
});

// The keys, before those of the editor: the list's while it is open, then Ctrl+Space, and the
// chord Ctrl+K Ctrl+I; Esc closes what is open, and still lets Tab leave the editor next.
let chord = false;
const keysSaid = hintText.textContent;
function endChord() {
  chord = false;
  hintText.textContent = keysSaid;
}
input.addEventListener('keydown', e => {
  const ctrl = e.ctrlKey || e.metaKey;
  if (['Control', 'Meta', 'Shift', 'Alt'].includes(e.key)) return;
  if (chord) {
    endChord();
    if (ctrl && e.key.toLowerCase() === 'i') {
      e.preventDefault();
      e.stopImmediatePropagation();
      showHover(input.selectionStart, 'key');
      return;
    }
    if (ctrl && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      e.stopImmediatePropagation();
      document.querySelector('[data-search]')?.click();
      return;
    }
  }
  if (e.key !== 'Escape' || !menu) cancelHover();
  if (menu && !ctrl && !e.altKey) {
    const keys = { ArrowDown: 1, ArrowUp: -1, PageDown: 8, PageUp: -8 };
    if (e.key in keys) { e.preventDefault(); choose(menu.chosen + keys[e.key]); return; }
    if ((e.key === 'Enter' || e.key === 'Tab') && !e.shiftKey) { e.preventDefault(); e.stopImmediatePropagation(); acceptItem(); return; }
    if (e.key === 'Escape') { closeMenu(); return; }
  }
  if (menu && (ctrl || e.altKey)) closeMenu();
  if (ctrl && !e.altKey && !e.shiftKey && (e.code === 'Space' || e.key === ' ')) {
    e.preventDefault();
    openMenu(true);
    return;
  }
  // Ctrl+K belongs to the editor while it has the focus: the first key of a chord, said in its hint.
  if (ctrl && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    e.stopPropagation();
    chord = true;
    hintText.textContent = 'Ctrl+K: then Ctrl+I describes what is at the caret, Ctrl+K searches';
  }
}, true);
input.addEventListener('input', e => {
  if (menu) filterMenu();
  else if (e.inputType === 'insertText' && e.data === '.') openMenu();
});
input.addEventListener('keyup', e => { if (menu && ['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(e.key)) filterMenu(); });
input.addEventListener('click', closeMenu);
input.addEventListener('blur', endChord);
// A scroll of the editor or of the page hides the hover, and moves the list with its word, which
// closes once out of view.
function scrolled() {
  cancelHover();
  if (menu && inView(menu.start)) placeBox(menuBox, menu.start);
  else closeMenu();
}
scroller.addEventListener('scroll', scrolled, { passive: true });
addEventListener('scroll', scrolled, { passive: true });
addEventListener('resize', () => { cancelHover(); closeMenu(); });
// Esc hides the hover wherever the focus is.
document.addEventListener('keydown', e => { if (e.key === 'Escape' && hovered && e.target !== input) cancelHover(); });


// ---------------------------------------------------------------- format
// *Format* (v0.16, step 16d): the Lucid file in the editor laid out as `lucidc fmt` lays out a
// file, by the compiler. The text changes by one edit of the text area, which its undo takes back
// as it takes back a keystroke, as does *Undo* in the bar; the caret stays at the same token, its
// line where it was on the screen. A file that the parser refuses is not formatted, as by `lucidc
// fmt`: the page gives its first error and selects it. lucid.json and the Clarity files are not
// formatted: `lucidc fmt` formats Lucid only, the manifest keeps the layout that it is written in,
// and a Clarity dependency is the source of a deployed contract, which `lucidc deps check`
// compares byte for byte.
const kept = ch => !/[\s,]/.test(ch);
// Where an offset of `before` stands in `after`, whose characters are the same but the spaces and
// the commas: after the same character, or before the next one when a space precedes it.
function moved(before, after, at) {
  let count = 0;
  for (let i = 0; i < at; i++) if (kept(before[i])) count++;
  let j = 0;
  for (let seen = 0; j < after.length && seen < count; j++) if (kept(after[j])) seen++;
  if (at > 0 && !kept(before[at - 1])) while (j < after.length && !kept(after[j])) j++;
  return j;
}
const rowOf = (text, at) => text.slice(0, at).split('\n').length - 1;
function format() {
  const path = state.active;
  if (input.readOnly) return;
  if (!path.endsWith('.luc')) {
    say(`lucidc fmt formats Lucid sources: ${path} keeps its layout.`);
    return;
  }
  const before = input.value;
  const started = performance.now();
  const out = lucidc.format({ file: path, source: before });
  state.timings.format = performance.now() - started;
  if (out.diagnostics) {
    const [first, ...others] = out.diagnostics;
    if (first.range) selectRange(first);
    say(`Not formatted: ${first.rendered.split('\n')[0]}${others.length ? ` (and ${counted(others.length, 'other error')})` : ''}`, { tone: 'error' });
    return;
  }
  const after = out.formatted;
  if (after === before) {
    say(`${path} is already formatted.`);
    input.focus();
    return;
  }
  // Undo puts the caret and the scroll back too.
  Object.assign(state.files.get(path), { start: input.selectionStart, end: input.selectionEnd, scroll: scroller.scrollTop, left: scroller.scrollLeft });
  const undo = snapshot();
  const [start, end] = [input.selectionStart, input.selectionEnd].map(at => moved(before, after, at));
  const row = rowOf(before, input.selectionEnd);
  const top = scroller.scrollTop;
  // Only what differs is replaced: one edit, from the first character that changes to the last.
  let head = 0;
  while (head < before.length && before[head] === after[head]) head++;
  let tail = 0;
  while (tail < before.length - head && tail < after.length - head && before.at(-1 - tail) === after.at(-1 - tail)) tail++;
  input.focus();
  input.setSelectionRange(head, before.length - tail);
  quiet = true;
  insert(after.slice(head, after.length - tail));
  quiet = false;
  input.setSelectionRange(start, end);
  edited();
  scroller.scrollTop = top + (rowOf(after, end) - row) * parseFloat(getComputedStyle(input).lineHeight);
  revealCaret();
  say(`Formatted ${path}.`, { undo });
}
formatButton.addEventListener('click', format);

// ---------------------------------------------------------------- the files
// The errors and the warnings of each file, from the last build.
function problemsByFile() {
  const found = new Map();
  for (const d of problemsOf()) {
    const file = fileOf(d);
    if (!file || d.severity === 'info') continue;
    const c = found.get(file) ?? { errors: 0, warnings: 0, lints: asConverted(file) };
    c[d.severity === 'error' ? 'errors' : 'warnings']++;
    found.set(file, c);
  }
  return found;
}
let painted = '';
function paintFiles() {
  const counts = problemsByFile();
  const files = texts();
  const rows = fileRows(files, state.active, counts);
  if (rows !== painted) {
    const focused = document.activeElement?.closest?.('[data-files] :is([data-path], [data-convert-all])');
    const path = focused?.dataset.path;
    fileList.innerHTML = rows;
    fileSelect.innerHTML = fileOptions(files, state.active, counts);
    painted = rows;
    if (focused) fileList.querySelector(path === undefined ? '[data-convert-all]' : `[data-path="${CSS.escape(state.files.has(path) ? path : state.active)}"]`)?.focus();
  }
  // The head of the editor: the file, what it is, its actions; a contract that the manifest does
  // not list is offered to it. A deployed contract by its name, its id in the title.
  const all = lists();
  const kind = kindOf(state.active, textOf(state.active), all, originals(files, all));
  $('[data-file-path]').textContent = short(state.active);
  $('[data-file-path]').title = state.active;
  $('[data-file-kind]').textContent = `${kind.text}${counts.get(state.active) ? `, ${problemsText(counts.get(state.active))}` : ''}`;
  $('[data-file-kind]').title = kind.names?.join(', ') ?? kind.name ?? '';
  // Hidden too while a form of the head is open, rename or convert.
  $('[data-file-actions]').hidden = state.active === 'lucid.json' || !renameForm.hidden || !convertForm.hidden;
  const fixed = readOnly(state.active, all);
  formatButton.hidden = !state.active.endsWith('.luc');
  convertButton.hidden = !state.active.endsWith('.clar');
  // *Make it mine* (step 22f), on the Lucid of a contract at an id.
  ownButton.hidden = !ownable(state.active);
  ownButton.disabled = !state.ready || Boolean(converting);
  // *Convert all to Lucid* (step 17n): on the heading of the list, which `fileRows` writes, and
  // beside the select of a narrow screen, its text its name there; disabled and busy while it
  // converts, the editor read-only.
  const n = dependenciesToConvert(files, all).deps.length;
  convertAllButton.hidden = !n;
  if (n && convertAllButton.textContent !== convertAll(n).long) Object.assign(convertAllButton, { textContent: convertAll(n).long, title: convertAll(n).title });
  for (const button of root.querySelectorAll('[data-convert-all]')) {
    button.disabled = !state.ready || Boolean(converting?.all);
    if (converting?.all) button.setAttribute('aria-busy', 'true');
    else button.removeAttribute('aria-busy');
  }
  $('[data-rename-file]').hidden = fixed;
  addButton.hidden = kind.kind !== 'unlisted';
  if (kind.kind === 'unlisted') $('[data-file-kind]').textContent = `contract ${kind.contract}, not in lucid.json: the build leaves it out`;
  input.readOnly = !state.ready || fixed || Boolean(converting?.all);
}
// Shows a file in the editor, with its own selection and scroll; the Clarity of a contract, as
// soon as the build gives it (step 17k); the link on that file.
function show(path) {
  cancelHover();
  closeMenu();
  const leaving = state.files.get(state.active);
  if (leaving) Object.assign(leaving, { start: input.selectionStart, end: input.selectionEnd, scroll: scroller.scrollTop, left: scroller.scrollLeft });
  state.active = path;
  const file = state.files.get(path);
  input.value = file.text;
  const what = { lucid: 'Lucid source', clarity: 'Clarity source', json: path === 'lucid.json' ? 'Manifest' : 'JSON' }[language(path)] ?? 'File';
  input.setAttribute('aria-label', `${what}, ${path}${readOnly(path, lists()) ? ', read-only' : ''}`);
  input.setSelectionRange(file.start, file.end);
  paintSource();
  scroller.scrollTop = file.scroll;
  scroller.scrollLeft = file.left;
  paintFiles();
  const entry = lists().get(path);
  if (entry?.list === 'contracts' && entry.name !== state.tab) {
    state.tab = entry.name;
    if (state.out) paintOutput();
  } else if (path.endsWith('.clar') && state.tab !== false) {
    state.tab = false;
    if (state.out) paintOutput();
  }
  writeHash();
}
fileList.addEventListener('click', e => {
  if (offerFetch(e)) return;
  if (e.target.closest('[data-convert-all]')) { convertDependencies(); return; }
  const row = e.target.closest('[data-path]');
  if (row && row.dataset.path !== state.active) show(row.dataset.path);
});
// The keyboard in the list: up and down, Home and End, each file opened as it is reached.
fileList.addEventListener('keydown', e => {
  const rows = [...fileList.querySelectorAll('[data-path]')];
  const at = rows.indexOf(document.activeElement);
  if (at < 0) return;
  const to = { ArrowDown: Math.min(at + 1, rows.length - 1), ArrowUp: Math.max(at - 1, 0), Home: 0, End: rows.length - 1 }[e.key];
  if (to === undefined) return;
  e.preventDefault();
  show(rows[to].dataset.path);
  fileList.querySelector(`[data-path="${CSS.escape(rows[to].dataset.path)}"]`)?.focus();
});
fileSelect.addEventListener('change', () => show(fileSelect.value));

// The edits of the manifest that the files ask for, made by the compiler in its text (as `lucidc
// deps add` does); when it cannot be edited, the files change and the page says why.
function editManifest(change) {
  const manifest = textOf('lucid.json');
  if (manifest === undefined) return 'the project has no lucid.json';
  const out = lucidc.edit({ manifest, ...change });
  if (out.error) return out.error.replace(/^lucid\.json: /, '');
  state.files.get('lucid.json').text = out.manifest;
  if (state.active === 'lucid.json') { input.value = out.manifest; paintSource(); }
  return null;
}
// Why a contract cannot join lucid.json under `name`: an entry has that name, which the build
// would refuse as given twice. *New contract* and *Add to lucid.json* ask it before any change.
const nameTaken = name => (named(readManifest(textOf('lucid.json')), name) ? `lucid.json already deploys a contract named ${name}.` : null);
function addContract(path, contract) {
  const refusal = editManifest({ add: ['contracts', { name: deployed(contract), source: path }] });
  return refusal && `lucid.json could not be edited (${refusal}): add ${path} to its contracts by hand.`;
}
// A new file, its first text, and the editor on it.
function create(path, text, caret = text.length) {
  state.files.set(path, { text, start: caret, end: caret, scroll: 0, left: 0 });
  show(path);
  changed();
  invalidate();
  compile();
  input.focus();
}

// The forms of the files, inline: a new contract or a new file in the list, a new path in the
// head of the editor. Each checks what it is given before anything changes.
let opener = null;
function openForm(form, mode, value = '', focus = true) {
  closeForms();
  opener = document.activeElement;
  form.dataset.mode = mode;
  form.hidden = false;
  const field = form.querySelector('input');
  const label = form.querySelector('[data-form-label]');
  if (label) label.textContent = { contract: 'New contract', file: 'New file', dependency: 'Add dependency', fetch: 'Fetch a dependency' }[mode] ?? `Rename ${short(state.active)}`;
  if (form === newForm) form.querySelector('[data-form-submit]').textContent = fetches(mode) ? 'Fetch' : 'Create';
  field.value = value;
  field.readOnly = mode === 'fetch';
  formProgress.hidden = true;
  field.removeAttribute('aria-invalid');
  form.querySelector('[data-form-error]').hidden = true;
  form.querySelector('[data-form-hint]').hidden = false;
  form.closest('[data-hides]')?.querySelectorAll('[data-hidden-by-form]').forEach(el => (el.hidden = true));
  hint(form);
  if (!focus) return;
  field.focus();
  field.setSelectionRange(value.length, value.length);
}
function closeForms(restore = false) {
  cancelFetch();
  if (converting?.form) cancelConvert();
  backToWorkspace();
  for (const form of [newForm, renameForm, convertForm]) {
    if (form.hidden) continue;
    form.hidden = true;
    form.closest('[data-hides]')?.querySelectorAll('[data-hidden-by-form]').forEach(el => (el.hidden = false));
    $('[data-file-actions]').hidden = state.active === 'lucid.json';
  }
  if (restore && opener?.isConnected) opener.focus();
  opener = null;
}
// What a form would do, or why it cannot.
const fetches = mode => mode === 'dependency' || mode === 'fetch' || mode === 'deployed';
// *Call it from Lucid* (`deployed`, step 17k) fetches into the project that it starts from, which
// is made once the contract is fetched: until then, the page stays on the project it shows.
const startOf = () => data.examples.find(e => e.fetches);
const manifestOf = mode => (mode === 'deployed' ? startOf().files['lucid.json'] : textOf('lucid.json') ?? '');
// Where a deployed contract is fetched from, by the URL of its interface.
const fetchedFrom = url => {
  const node = new URL(url).host;
  return `Fetched from ${node} (${/testnet/.test(node) ? 'testnet' : 'mainnet'}) with the contracts it names.`;
};
function check(mode, value) {
  if (fetches(mode)) {
    // The refusals of `lucidc deps add` before the network: the id, a contract that the compiler
    // knows, a dependency already there.
    const out = lucidc.deps({ [mode === 'fetch' ? 'fetch' : 'add']: value, manifest: manifestOf(mode) });
    if (out.error) return { problem: out.error };
    return { id: value, text: fetchedFrom(out.next.interface) };
  }
  if (mode === 'contract') {
    const problem = nameProblem(value);
    if (problem) return { problem };
    const path = `src/${value}.luc`;
    if (state.files.has(path)) return { problem: `${path} is already in the project.` };
    const name = deployed(value);
    const taken = nameTaken(name);
    if (taken) return { problem: taken };
    return { path, text: `Written to ${path}, added to lucid.json as ${name}.` };
  }
  const path = value.trim();
  if (mode === 'rename' && path === state.active) return { path };
  if (!allowed(path)) return { problem: 'A path in the project, ending in .luc, .clar, .json or .md.' };
  if (path === 'lucid.json' || (state.files.has(path) && (mode === 'file' || path !== state.active))) return { problem: `${path} is already in the project.` };
  const listedHere = mode === 'rename' && lists().get(state.active);
  return { path, text: listedHere ? 'Its entry in lucid.json changes with it.' : path.endsWith('.luc') ? 'A module, or a contract to add to lucid.json.' : path.endsWith('.clar') ? 'A Clarity contract, a dependency once lucid.json names it.' : path.endsWith('.md') ? 'Notes, which the build does not read.' : 'JSON, the interface of a dependency beside its .clar.' };
}
function hint(form) {
  const field = form.querySelector('input');
  const value = field.value.trim();
  const out = value ? check(form.dataset.mode, value) : null;
  const id = 'ADDRESS.name, on mainnet (SP, SM) or testnet (ST, SN).';
  form.querySelector('[data-form-hint]').textContent = (out?.problem ? null : out?.text) ?? { contract: 'In PascalCase: Vault gives src/Vault.luc.', file: 'A path in the project, such as src/lib/Math.luc.', rename: 'Its new path in the project.', dependency: id }[form.dataset.mode];
}
for (const form of [newForm, renameForm]) {
  const field = form.querySelector('input');
  field.addEventListener('input', () => {
    field.removeAttribute('aria-invalid');
    form.querySelector('[data-form-error]').hidden = true;
    form.querySelector('[data-form-hint]').hidden = false;
    hint(form);
  });
  // Escape and Cancel stop a fetch first, then close the form.
  const cancel = () => (fetching?.form === form ? cancelFetch(true) : closeForms(true));
  form.addEventListener('keydown', e => {
    if (e.key === 'Escape') { e.preventDefault(); cancel(); }
  });
  form.querySelector('[data-form-cancel]').addEventListener('click', cancel);
  form.addEventListener('submit', e => {
    e.preventDefault();
    const mode = form.dataset.mode;
    const value = field.value.trim();
    if (fetching) return;
    const out = check(mode, value);
    if (out.problem) {
      refuse(form, out.problem);
      return;
    }
    if (fetches(mode)) { fetchDependency(form, mode, out.id); return; }
    closeForms();
    if (mode === 'contract') {
      const refusal = addContract(out.path, value);
      create(out.path, `contract ${value} {\n    \n}\n`, `contract ${value} {\n    `.length);
      say(refusal ?? `Created ${out.path}, deployed as ${deployed(value)}.`, { tone: refusal ? 'warn' : 'ok' });
    } else if (mode === 'file') {
      create(out.path, '');
      say(`Created ${out.path}.`);
    } else rename(state.active, out.path);
  });
}
// The field of a form, and its refusal under it, the focus on `field`.
const fieldOf = form => form.querySelector('textarea, input:not([type="file"])');
function refuse(form, problem, field = fieldOf(form)) {
  field.setAttribute('aria-invalid', 'true');
  const error = form.querySelector('[data-form-error]');
  error.textContent = problem;
  error.hidden = false;
  form.querySelector('[data-form-hint]').hidden = true;
  field.focus();
}
$('[data-new-contract]').addEventListener('click', () => openForm(newForm, 'contract'));
$('[data-add-dependency]').addEventListener('click', () => openForm(newForm, 'dependency'));
$('[data-new-file]').addEventListener('click', () => openForm(newForm, 'file', 'src/'));
$('[data-rename-file]').addEventListener('click', () => openForm(renameForm, 'rename', state.active));
$('[data-delete-file]').addEventListener('click', () => remove(state.active));
addButton.addEventListener('click', () => {
  const kind = kindOf(state.active, textOf(state.active), lists());
  const taken = kind.kind === 'unlisted' && nameTaken(deployed(kind.contract));
  if (taken) { say(taken, { tone: 'error' }); return; }
  const refusal = kind.kind === 'unlisted' && addContract(state.active, kind.contract);
  changed();
  say(refusal || `Added ${kind.contract} to lucid.json.`, { tone: refusal ? 'warn' : 'ok' });
  invalidate();
  compile();
  input.focus();
});
// The entries that name the file change with it, each one when two share it, as does a test file
// in the `tests` of its contract.
function rename(from, to) {
  if (from === to) return;
  const file = state.files.get(from);
  const refusal = entriesOf(readManifest(textOf('lucid.json')), from).map(e => editManifest({ set: [e.value, to] })).find(Boolean);
  state.files.delete(from);
  state.files.set(to, file);
  state.active = to;
  show(to);
  changed();
  say(refusal ? `lucid.json could not be edited (${refusal}): it still names ${from}.` : `Renamed ${from} to ${to}.`, { tone: refusal ? 'warn' : 'ok' });
  invalidate();
  compile();
  $('[data-rename-file]').focus();
}
// An agent's deletion (`lucid_playground_write_file` with `text: null`) is said as its own, the
// focus left where it is.
function remove(path, { agent = false } = {}) {
  if (path === 'lucid.json') return;
  const kept = snapshot();
  const entry = lists().get(path);
  const interfaces = originals(texts(), lists());
  // Each entry that names it, or its place in `tests`, the last first, so that the indices of the
  // others hold.
  const refusal = entriesOf(readManifest(textOf('lucid.json')), path).reverse().map(e => editManifest({ remove: e.entry })).find(Boolean);
  const order = ordered(state.files.keys()).filter(p => p === path || kindOf(p, textOf(p), lists(), interfaces).kind !== 'interface');
  const next = order[order.indexOf(path) + 1] ?? order[order.indexOf(path) - 1];
  state.files.delete(path);
  // A dependency goes with its interface, which the list does not show.
  if (entry?.list === 'dependencies') state.files.delete(path.replace(/\.clar$/, '.json'));
  state.active = null;
  show(next);
  changed();
  const did = agent ? 'An agent deleted' : 'Deleted';
  say(refusal ? `${did} ${path}, but lucid.json could not be edited (${refusal}): it still names it.` : `${did} ${path}.`, { tone: refusal ? 'warn' : 'ok', undo: kept, agent });
  invalidate();
  compile();
  if (!agent) statusBox.querySelector('[data-undo]')?.focus();
}

// ---------------------------------------------------------------- dependencies fetched
// A deployed contract, then each contract that its source names, as `lucidc deps add` fetches them:
// the module says which contract to fetch next, given what the node has answered so far, and once
// every one is fetched and checked, what to write; the page asks the network, the interface then
// the source of each, from Hiro's API, which answers any origin. A refusal, an error of the
// network or a cancel writes nothing; the files are written at once, the manifest edited by the
// module in its layout, and the whole can be undone.
let fetching = null;
const CANCEL = new Error('cancelled');
// The answers of the node in this page, by URL, a 404 as null: a conversion reuses them (v0.17).
const answered = new Map();
const hostOf = url => new URL(url).host;
// A request that the node did not answer, and how (`kind`): `busy` (429), `http`, `slow` or
// `offline`, which an agent is told what to do about (`agentFailure`).
class Unanswered extends Error {
  constructor(message, kind) { super(message); this.kind = kind; }
}
// The body at `url`, or null when the node does not have it (a 404).
async function answerOf(url, signal) {
  const host = hostOf(url);
  try {
    const response = await fetch(url, { signal, credentials: 'omit', referrerPolicy: 'no-referrer' });
    if (response.status === 404) { answered.set(url, null); return null; }
    if (response.status === 429) throw new Unanswered(`${host} refused the request: too many requests (HTTP 429). Wait a minute, then fetch again.`, 'busy');
    if (!response.ok) throw new Unanswered(`${host} answered ${`HTTP ${response.status} ${response.statusText}`.trim()}.`, 'http');
    const body = await response.text();
    answered.set(url, body);
    return body;
  } catch (e) {
    if (e instanceof Unanswered) throw e;
    if (signal.aborted) throw signal.reason?.name === 'TimeoutError' ? new Unanswered(`${host} did not answer within 60 seconds.`, 'slow') : signal.reason;
    throw new Unanswered(`${host} could not be reached: this browser is offline, or it refused the answer.`, 'offline');
  }
}
function cancelFetch(said = false) {
  if (!fetching) return;
  const { controller, form } = fetching;
  fetching = null;
  controller.abort(CANCEL);
  // A fetch of an agent, its progress on the message line (`fetchDependency`).
  if (!form) { if (said) say('Fetch cancelled: nothing changed.'); return; }
  busy(form, false);
  if (!said) return;
  const progress = form.querySelector('[data-form-progress]');
  progress.textContent = 'Cancelled: nothing written.';
  progress.hidden = false;
  fieldOf(form).focus();
}
// A form at work, its field read-only and its buttons off, or usable again.
function busy(form, on) {
  form.classList.toggle('is-fetching', on);
  fieldOf(form).readOnly = on || form.dataset.mode === 'fetch';
  for (const button of form.querySelectorAll('[type="submit"]')) button.disabled = on;
}
// A fetch from a form: of the files (`dependency`, `fetch`), or *Call it from Lucid* (`deployed`).
// Without a form, an agent's (`lucid_playground_import`): its progress on the message line, with
// *Cancel*, as a conversion from a link says its own, and the focus left where it is. What it gave:
// null once done, `{cancelled}`, or `{error, kind}`, the kind of an answer that did not come.
async function fetchDependency(form, mode, id, { agent = false } = {}) {
  const run = fetching = { controller: new AbortController(), form, mode, id };
  const progress = form?.querySelector('[data-form-progress]');
  if (form) {
    busy(form, true);
    form.querySelector('[data-form-error]').hidden = true;
    form.querySelector('[data-form-hint]').hidden = true;
    progress.hidden = false;
  }
  const progressed = text => (form ? (progress.textContent = text) : say(`An agent is ${text[0].toLowerCase()}${text.slice(1)}`, { undo: { label: 'Cancel', run: () => cancelFetch(true) }, agent: 'progress' }));
  const started = performance.now();
  const answers = {};
  let out, failure = null;
  try {
    for (;;) {
      out = lucidc.deps({ [mode === 'fetch' ? 'fetch' : 'add']: id, manifest: manifestOf(mode), answers });
      if (!out.next) break;
      const { next } = out;
      progressed(fetchingText(out));
      const signal = AbortSignal.any([run.controller.signal, AbortSignal.timeout(60000)]);
      const iface = await answerOf(next.interface, signal);
      const source = iface === null ? null : await answerOf(next.source, signal);
      answers[next.id] = { interface: iface, source };
    }
  } catch (e) {
    if (e === CANCEL) return { cancelled: true };
    failure = e instanceof Unanswered ? e : new Error(String(e?.message ?? e));
  }
  if (fetching !== run) return { cancelled: true };
  fetching = null;
  if (form) busy(form, false);
  const refusal = failure?.message ?? out.error ?? (mode === 'deployed' ? startFetched(id, out, agent) : applyFetched(mode, id, out, agent));
  if (refusal) {
    if (form) {
      refuse(form, refusal);
      progress.textContent = 'Nothing written.';
    } else say(`Not fetched: ${refusal}`, { tone: 'error', agent: true });
    return { error: refusal, kind: failure?.kind };
  }
  state.timings.fetch = { took: performance.now() - started, contracts: out.written.length };
  if (!form) return null;
  closeForms();
  input.focus();
  return null;
}
// What a fetch is doing: the contract asked for, then each that a source names, with the count of
// those fetched and of those known to fetch so far, which a source read may raise.
function fetchingText(out) {
  const { next } = out;
  const more = out.known - out.done - 1;
  return `Fetching ${short(next.id)}${next.caller ? `, named by ${short(next.caller)}` : ''}…${out.done ? ` ${out.done} fetched` : ''}${more ? `, ${more} more known` : ''}`;
}
// The manifest edited as the module says, or why not.
function fetchedManifest(manifest, out) {
  for (const change of [out.set && { set: out.set }, out.add && { add: out.add }]) {
    if (!change) continue;
    const edited = lucidc.edit({ manifest, ...change });
    if (edited.error) return { error: `lucid.json could not be edited (${edited.error.replace(/^lucid\.json: /, '')}): nothing written.` };
    manifest = edited.manifest;
  }
  const files = out.files.map(([path, text]) => [plain(path), text]);
  const outside = files.find(([path]) => !allowed(path));
  if (outside) return { error: `${outside[0]} is outside the project of this page: nothing written.` };
  return { manifest, files };
}
// *Call it from Lucid*: the project made once the contract is fetched, named after it. An
// agent's, with *Back to* the project that the page showed.
function startFetched(id, out, agent = false) {
  const start = startOf();
  const { manifest, files, error } = fetchedManifest(start.files['lucid.json'], out);
  if (error) return error;
  const changes = { 'lucid.json': manifest, ...Object.fromEntries(files) };
  const from = placeNow();
  createProject(start, id.slice(id.indexOf('.') + 1), { changes, active: files[0][0] });
  const others = out.written.length - 1;
  say(`${agent ? 'An agent fetched' : 'Fetched'} ${id}${others ? ` and ${counted(others, 'contract')} that it names` : ''}${agent ? ', to call it from Lucid' : ''}.`, { agent, undo: agent ? backTo(from) : null });
  return null;
}
// The files and the edits of the manifest that the module gives, made at once; or why not, and
// nothing changes.
function applyFetched(mode, id, out, agent = false) {
  const { manifest, files, error } = fetchedManifest(textOf('lucid.json'), out);
  if (error) return error;
  const others = out.written.length - 1;
  const kept = snapshot();
  state.files.get('lucid.json').text = manifest;
  for (const [path, text] of files) {
    const file = state.files.get(path);
    if (file) Object.assign(file, { text, start: 0, end: 0, scroll: 0 });
    else state.files.set(path, { text, start: 0, end: 0, scroll: 0, left: 0 });
  }
  if (state.active === files[0][0]) state.active = null;
  show(files[0][0]);
  changed();
  const did = mode === 'fetch' ? 'fetched' : 'added';
  say(`${agent ? `An agent ${did}` : did[0].toUpperCase() + did.slice(1)} ${id}${others ? ` and ${counted(others, 'contract')} that it names` : ''}.`, { undo: kept, agent });
  invalidate();
  compile();
  return null;
}
// *Fetch*, beside a dependency that the project lacks, in the list of files or in Problems.
function offerFetch(e) {
  const button = e.target.closest('[data-fetch]');
  if (!button) return false;
  openForm(newForm, 'fetch', button.dataset.fetch);
  newForm.requestSubmit();
  return true;
}

// ---------------------------------------------------------------- convert to Lucid
// *Convert to Lucid* (v0.17, step 17g), above a Clarity file in the editor: the file written in
// Lucid as `lucidc import` writes it, by the compiler that the page loads with itself
// (`lucid_import`), which decides as the command does: nothing more to download. A dependency
// whose name is the id of a deployed contract is imported from its id: fetched as the command
// fetches it, the contract and those that its source names, from Hiro's API, the answers that the
// page has had already reused, so that a contract that *Add dependency* has just fetched asks
// nothing more. Any other Clarity file is imported as a file: the form asks its version of Clarity,
// which the command requires; its deployment name is its name in lucid.json, or the name of the
// file. Nothing changes until the conversion is decided: a refusal stands in Problems at its line
// of the file, and the project stays as it was.
//
// Two ways (step 17j). *Convert in this project*, as `lucidc import … --into lucid.json`: the Lucid
// in place of the Clarity, whose files go; a deployed contract keeps its id, where the simnet
// deploys the Lucid in place of the original, its Lucid in `deps/`, and a file its name, in `src/`;
// the contracts that the project has, its Clarity dependencies and its contracts written in Lucid,
// are given to a file; *Undo* gives the project back. *Convert to a new project*, as `lucidc
// import` writes one: a new project, *X (Lucid)*, and the original
// beside it as a dependency, so that the run panel calls both: at its id, its source and its
// interface as served; a file under the name `NAME-original`, in the last epoch that takes its
// version, as a contract on chain runs today (epoch 4.1 takes Clarity 7 only, 4.0 the others), and
// not when it names a dependency that the simnet deploys after that epoch, which the page says;
// the Clarity dependencies of the project given to a file as `--dep` gives them; *Back to* the
// project converted from.
let converting = null;
// What *Convert to Lucid* converts in `path`: a deployed contract by its id, or a file, its
// version from the `.json` beside it, or from its first line when it says it, `;; A counter
// (Clarity 2).` (step 17k).
function convertible(path) {
  if (!path?.endsWith('.clar') || !state.files.has(path)) return null;
  const entry = lists().get(path);
  if (entry?.list === 'dependencies' && entry.name.includes('.')) return { path, id: entry.name, name: entry.name.slice(entry.name.indexOf('.') + 1) };
  const beside = readManifest(textOf(path.replace(/\.clar$/, '.json')));
  const said = /^;;.*\bClarity ([1-7])\b/.exec(textOf(path))?.[1];
  const version = Number(String(beside?.clarity_version ?? '').replace(/^Clarity/, '')) || Number(said) || null;
  const name = entry?.list === 'dependencies' ? entry.name : path.slice(path.lastIndexOf('/') + 1).replace(/\.clar$/, '');
  return { path, name, version, interface: Array.isArray(beside?.functions) ? beside : null };
}
// The form of the conversion, in the head of the editor: the contract by its name, the version of
// a file, and the two ways, each with what it does; how a conversion works is in the docs.
function openConvert(target, focus = true) {
  closeForms();
  opener = document.activeElement;
  convertForm.hidden = false;
  convertForm.closest('[data-hides]').querySelectorAll('[data-hidden-by-form]').forEach(el => (el.hidden = true));
  const select = convertForm.querySelector('select');
  convertForm.querySelector('[data-convert-version]').hidden = Boolean(target.id);
  select.value = target.version ? String(target.version) : '';
  select.removeAttribute('aria-invalid');
  const title = convertForm.querySelector('[data-form-label]');
  title.textContent = `Convert ${target.id ? target.name : target.path} to Lucid`;
  title.title = target.id ?? target.path;
  convertForm.querySelector('[data-convert-here-what]').textContent = target.id
    ? 'keeps its id; the contracts that name it, unchanged'
    : `keeps its name, ${target.name}`;
  convertForm.querySelector('[data-form-error]').hidden = true;
  if (focus) (target.id || select.value ? convertForm.querySelector('[data-convert-here]') : select).focus();
}
convertForm.addEventListener('submit', e => {
  e.preventDefault();
  const target = convertible(state.active);
  const select = convertForm.querySelector('select');
  if (!target) { closeForms(); return; }
  if (!target.id && !select.value) {
    select.setAttribute('aria-invalid', 'true');
    const error = convertForm.querySelector('[data-form-error]');
    error.textContent = 'Give its version of Clarity: a file does not say it.';
    error.hidden = false;
    select.focus();
    return;
  }
  closeForms();
  convertToLucid({ ...target, version: target.id ? null : Number(select.value) }, e.submitter?.value === 'new' ? 'new' : 'here');
});
convertForm.querySelector('select').addEventListener('change', e => {
  e.target.removeAttribute('aria-invalid');
  convertForm.querySelector('[data-form-error]').hidden = true;
});
convertForm.querySelector('[data-form-cancel]').addEventListener('click', () => closeForms(true));
convertForm.addEventListener('keydown', e => {
  if (e.key === 'Escape') { e.preventDefault(); closeForms(true); }
});
convertButton.addEventListener('click', () => {
  const target = convertible(state.active);
  if (target) openConvert(target);
});
function cancelConvert(said = false) {
  if (!converting) return;
  const run = converting;
  converting = null;
  run.controller.abort(CANCEL);
  convertButton.disabled = false;
  if (run.cancelled) run.cancelled(said);
  else if (said) say('Conversion cancelled: nothing changed.');
}
// A conversion by the module, as far as the node has answered: each contract that it asks for,
// from the answers that the page has had, else from Hiro's API, `progress` said meanwhile. The
// output, the answers given and how many were fetched; CANCEL or Unanswered thrown.
async function imported(input, run, progress) {
  const answers = {};
  let fetched = 0;
  for (;;) {
    const out = lucidc.import({ ...input, answers });
    if (!out.next) return { out, answers, fetched };
    const { next } = out;
    let iface = answered.get(next.interface), source = answered.get(next.source);
    if (iface === undefined || (iface !== null && source === undefined)) {
      progress(out);
      const signal = AbortSignal.any([run.controller.signal, AbortSignal.timeout(60000)]);
      iface = await answerOf(next.interface, signal);
      source = iface === null ? null : await answerOf(next.source, signal);
      fetched++;
    }
    answers[next.id] = { interface: iface, source: iface === null ? null : source };
  }
}
// `where`: `here`, in this project, or `new`, to a new project.
async function convertToLucid(target, where) {
  if (converting) return;
  const run = converting = { controller: new AbortController(), target };
  convertButton.disabled = true;
  state.refusal = null;
  paintProblems();
  paintSource();
  const started = performance.now();
  const into = where === 'here' ? { into: Object.fromEntries(texts()) } : {};
  let out, answers = {}, failure = null, fetched = 0;
  const progress = o => say(`Converting ${target.id}: ${fetchingText(o).replace(/^F/, 'f')}`, { undo: { label: 'Cancel', run: () => cancelConvert(true) } });
  try {
    if (target.id) ({ out, answers, fetched } = await imported({ import: target.id, ...into }, run, progress));
    else if (where === 'here') {
      out = lucidc.import({ file: target.path, clarity_version: target.version, ...into });
    } else {
      const given = [...lists()].filter(([path, e]) => e.list === 'dependencies' && path !== target.path && state.files.has(path));
      const files = {};
      for (const [path] of given) for (const p of [path, path.replace(/\.clar$/, '.json')]) if (state.files.has(p)) files[p] = textOf(p);
      out = lucidc.import({
        file: target.path, source: textOf(target.path), clarity_version: target.version, name: target.name,
        ...(target.interface && { interface: target.interface }),
        dependencies: given.map(([path, e]) => ({ name: e.name, file: path })), files,
      });
    }
  } catch (e) {
    if (e === CANCEL) return;
    failure = e instanceof Unanswered ? e.message : `lucidc import failed: ${String(e?.message ?? e)}.`;
  }
  if (converting !== run) return;
  converting = null;
  convertButton.disabled = false;
  if (failure) { say(`Not converted: ${failure}`, { tone: 'error' }); return; }
  if (out.diagnostics) { refusedConversion(target, out.diagnostics); return; }
  state.timings.convert = { took: performance.now() - started, contracts: Object.keys(answers).length, fetched, where };
  if (where === 'here') convertedHere(target, out);
  else openConverted(target, out, answers);
}
// A refusal of the import in words: its line when it has one, and its reason as the page says
// it, without the options of the command line.
function refusalText(diagnostics) {
  const [first, ...others] = diagnostics;
  const more = others.length ? ` (and ${counted(others.length, 'other error')})` : '';
  const message = first.message.replace(/^the import is refused: /, '').replace(/, or give another name with --name$/, '').replace(/, without --into$/, '')
    .replace(/; give the source of each one with --dep .*$/, ': convert the contract by its id if it is deployed, which fetches what it calls, or in a project that holds them');
  return { line: first.range?.start.line, message: `${message}${more}` };
}
// A refusal: on the message line, and in Problems at its line of the file when it has one, the
// line selected; the project as it was.
function refusedConversion(target, diagnostics) {
  const [first] = diagnostics;
  const file = first.file === target.id || first.file === target.path ? target.path : null;
  const placed = first.range && file && state.files.has(file);
  if (placed) {
    state.refusal = { ...first, file };
    paintSource();
    paintProblems();
    paintFiles();
    selectRange(state.refusal);
    showBottom('problems');
  }
  say(`Not converted${placed ? `, line ${first.range.start.line}` : ''}: ${refusalText(diagnostics).message}.`, { tone: 'error' });
}
// What the import did, in one line: its definitions and its interface, then, when there is
// something to note, what it kept in Clarity and what it migrated, each said at its line in the
// Lucid (step 17l), and the lines that name the original's deployer (step 22d).
function result(out) {
  const { lucid: inLucid, clarity, deployment } = out.definitions;
  const check = out.interface.compared ? (out.interface.same ? 'same interface' : 'another interface') : 'interface not compared';
  const addressed = new Set(out.notes.filter(n => n.kind === 'address').map(n => n.lucid_line)).size;
  const noted = [clarity && `${clarity} kept in Clarity`, deployment && 'code run at deployment kept in Clarity', out.migrations && `${out.migrations} migrated`,
    addressed && `the address of the original's deployer on ${counted(addressed, 'line')}`].filter(Boolean);
  return `${counted(inLucid + clarity, 'definition')}, ${check}${noted.length ? `; ${noted.join(', ')}` : ''}`;
}
// The files that a conversion into this project writes and removes, written in the page, or in
// the copy of *Convert all to Lucid* (step 17n), the Lucid among those that a conversion wrote
// (`converted`, step 17l); the path of the Lucid.
function applyConversion(out, files = state.files, converted = state.converted) {
  const written = out.files.filter(([path]) => allowed(path));
  for (const path of out.removed) files.delete(path);
  for (const [path, text] of written) {
    const file = files.get(path);
    if (file) Object.assign(file, { text, start: 0, end: 0, scroll: 0 });
    else files.set(path, { text, start: 0, end: 0, scroll: 0, left: 0 });
  }
  converted[written[1][0]] = hashOf(written[1][1]);
  return written[1][0];
}
// The conversion in this project (step 17j), as `lucidc import --into` writes it: its files
// written, those that it replaces removed, the Lucid in the editor and its Clarity beside it;
// *Undo* gives the project back.
function convertedHere(target, out) {
  const kept = snapshot();
  const lucid = applyConversion(out);
  state.active = null;
  show(lucid);
  changed();
  say(`Converted ${target.id ?? target.path}: ${result(out)}`, { undo: kept, lints: true });
  invalidate();
  compile();
}
// The project that the import decided, with the original beside it, opened as a new project, the
// Lucid contract in the editor. From the head of a Clarity file, *X (Lucid)*, with *Back to* the
// project converted from; from *Convert it to Lucid* (`made`, step 17l), named after the contract,
// and, converted from an id, how, for its link (`convert`).
function openConverted(target, out, answers, { made = false, note = '', agent = false } = {}) {
  const example = data.examples.find(e => e.converted);
  const files = new Map(out.files.filter(([path]) => allowed(path)));
  let manifest = files.get('lucid.json');
  let original = null, apart = '';
  if (target.id) {
    // Not when the compiler knows it, which Clarinet deploys at its id already.
    if (!lucidc.deps({ add: target.id, manifest }).error) {
      const body = JSON.parse(answers[target.id].source);
      const path = `deps/${target.id}.clar`;
      original = { path, source: body.source, beside: answers[target.id].interface, entry: { name: target.id, source: path, publish_height: body.publish_height } };
    }
  } else {
    const name = `${out.contract.slice(0, 31).replace(/[-_]+$/, '')}-original`;
    const path = `deps/${name}.clar`;
    const source = target.source ?? textOf(target.path);
    const epoch = target.version === 7 ? '4.1' : '4.0';
    // The contracts that it names, `.feed` by its name and `'SP….feed` by its id, as the plan of
    // deployment reads them (wasm/clarinet/clarinet.mjs).
    const named = new Set([...source.matchAll(/(?:'(S[0-9A-Z]+))?\.([a-zA-Z][\w-]*)/g)].map(([, issuer, n]) => (issuer ? `${issuer}.${n}` : n)));
    const entries = readManifest(manifest)?.dependencies ?? [];
    const metaOf = d => readManifest(files.get(plain(d.source).replace(/\.clar$/, '.json')));
    const later = entries.find(d => typeof d?.source === 'string' && named.has(d.name) && EPOCHS.indexOf(epochOf(metaOf(d))) > EPOCHS.indexOf(epoch));
    if (later) apart = ` The original is not beside it: it names ${later.name}, deployed in epoch ${epochOf(metaOf(later))}, after ${epoch}.`;
    else if (!files.has(path)) {
      const beside = `${JSON.stringify({ epoch: `Epoch${epoch.replace('.', '')}`, clarity_version: `Clarity${target.version}` })}\n`;
      original = { path, source, beside, entry: { name, source: path } };
    }
  }
  if (original) {
    const edited = lucidc.edit({ manifest, add: ['dependencies', original.entry] });
    if (edited.manifest) {
      manifest = edited.manifest;
      files.set(original.path, original.source);
      files.set(original.path.replace(/\.clar$/, '.json'), original.beside);
    } else original = null;
  }
  files.set('lucid.json', manifest);
  const changes = {};
  for (const [path, text] of files) if (example.files[path] !== text) changes[path] = text;
  for (const path of Object.keys(example.files)) if (!files.has(path)) changes[path] = null;
  const lucid = `src/${out.label}.luc`;
  const converted = { [lucid]: hashOf(files.get(lucid)) };
  // The project converted from, to go back to.
  const from = placeNow();
  if (made) {
    createProject(example, out.contract, { changes, active: lucid, converted, convert: target.id ? { id: target.id, deps: false } : null });
    // An agent's, with *Back to* the project that the page showed.
    say(`${agent ? 'An agent converted' : 'Converted'} ${target.id ?? target.path}: ${result(out)}${apart}${note}`, { lints: true, agent, undo: agent ? backTo(from) : null });
    return;
  }
  createProject(example, `${out.contract} (Lucid)`, { changes, active: lucid, converted });
  say(`Converted ${target.id ?? target.path} to a new project: ${result(out)}${apart}`, { undo: backTo(from), lints: true });
}
// What the page shows, a project of the visitor or an example, to go back to after an action that
// opens another: a conversion to a new project, or what an agent opens (step 22k).
const placeNow = () => (state.project ? { project: state.project.id, name: state.project.name } : { example: state.example, name: state.example.label });
function backTo(from) {
  const run = () => {
    if (!from.project || !openProject(from.project)) {
      const draft = readDraft(from.example);
      open(from.example, draft ? { changes: draft.edits, active: draft.active, origin: 'draft', converted: draft.converted } : {});
    }
    paintSelect();
    writeHash(true);
  };
  return { label: `Back to ${from.name}`, run };
}

// *From a Clarity contract…*, in the select: a form in place of the project shown (step 17m), one
// field, the id of a deployed contract or its Clarity, pasted, opened as a .clar or dropped
// anywhere on the page (step 17l); for Clarity, its version, which the source does not say, the
// last one chosen remembered. Two ways, each with what it does beside it. *Convert it to Lucid*, the
// first, which Enter takes (Shift+Enter, a new line), converts the contract to a new project named
// after it, made once the conversion is decided, the Lucid in the editor and the original beside
// it. *Call it from Lucid* fetches a deployed contract into a new project (above); for Clarity, it
// says in its place that it takes an id. A refusal under the field, and *Cancel* or Esc, leave
// nothing. A link `#convert=SP….name` converts it again, a contract deployed being the same for
// good; a link `#deployed=SP….name` opens the form on *Call it from Lucid*, and is the address
// while the form is open (`formLink`).
const SOURCE_VERSION = 'lucid-playground:clarity-version';
const sourceField = fromForm.querySelector('textarea');
const sourceVersion = fromForm.querySelector('select');
const sourceProgress = fromForm.querySelector('[data-form-progress]');
const clarFile = fromForm.querySelector('[data-clar-file]');
const convertIt = fromForm.querySelector('[data-convert-it]');
const callIt = fromForm.querySelector('[data-call-it]');
const callWhat = fromForm.querySelector('[data-call-what]');
const CALL_WHAT = callWhat.textContent;
// The name of the file opened or dropped, which names the contract, in the characters of a contract
// name; `contract` for Clarity pasted. An id as Clarity writes it, `'SP….name`, is an id.
let sourceName = null;
const nameOfFile = file => file.name.replace(/\.clar$/i, '').replace(/[^A-Za-z0-9_-]+/g, '-').replace(/^[^A-Za-z]+/, '') || 'contract';
const idOf = text => {
  const id = text.trim().replace(/^'/, '');
  return /^S[0-9A-Z]{20,}\.[A-Za-z][\w-]*$/.test(id) ? id : null;
};
// The link of the form, in the address while it is open: `#deployed=` and the id that its field
// holds, which opens the form again with it on *Call it from Lucid*; Clarity pasted stays out of
// it, `#deployed=`. Replaced as `writeHash` replaces the project's, which *Cancel* writes back.
function formLink() {
  if (!away) return;
  const hash = `#deployed=${idOf(sourceField.value) ?? ''}`;
  if (location.hash !== hash) history.replaceState(null, '', hash);
  try { sessionStorage.setItem(ADDRESS, hash); } catch { /* a reload opens the link as another's */ }
}
// The form, `text` in its field, `name` the file it comes from; `call`, from a link `#deployed=…`:
// the focus on *Call it from Lucid*, or the id refused at its field as that way refuses it. Its
// link in the address, but from a link `#convert=…` (`linked`), which stays while it converts.
function openFromContract({ text = '', name = null, call = false, linked = false } = {}) {
  closeForms();
  opener = document.activeElement;
  leaveWorkspace();
  sourceField.value = text;
  sourceName = name;
  if (!linked) formLink();
  sourceVersion.value = '';
  sourceProgress.hidden = true;
  sourceField.removeAttribute('aria-invalid');
  sourceVersion.removeAttribute('aria-invalid');
  fromForm.querySelector('[data-form-error]').hidden = true;
  paintFromForm();
  if (call && text) {
    const out = check('deployed', text);
    if (out.problem) refuse(fromForm, out.problem);
    else callIt.focus();
    return;
  }
  const clarity = text && !idOf(text);
  (clarity && sourceVersion.value ? convertIt : clarity ? sourceVersion : sourceField).focus();
}
// What the field holds, said under it: an id, from which node; Clarity, its file and its version,
// that which its first line says (`;; A counter (Clarity 2).`) or the last one chosen, and why
// *Call it from Lucid* does not apply.
function paintFromForm() {
  const text = sourceField.value.trim();
  const id = idOf(text);
  const clarity = Boolean(text) && !id;
  fromForm.querySelector('[data-source-version]').hidden = !clarity;
  if (clarity) callIt.setAttribute('aria-disabled', 'true');
  else callIt.removeAttribute('aria-disabled');
  callWhat.textContent = clarity ? 'needs a deployed contract, by its id' : CALL_WHAT;
  let hint = 'The id of a deployed contract, SP….name, or its Clarity: paste it, open a .clar, or drop one on the page.';
  if (id) {
    const out = lucidc.import({ import: id });
    hint = out.next ? fetchedFrom(out.next.interface) : refusalText(out.diagnostics).message;
  } else if (clarity) {
    const said = /^;;.*\bClarity ([1-7])\b/.exec(text)?.[1];
    let remembered = null;
    try { remembered = localStorage.getItem(SOURCE_VERSION); } catch { /* none */ }
    if (said) sourceVersion.value = said;
    else if (!sourceVersion.value && /^[1-7]$/.test(remembered ?? '')) sourceVersion.value = remembered;
    hint = `${sourceName ?? 'contract'}.clar, ${counted(text.split('\n').length, 'line')} of Clarity.`;
  }
  fromForm.querySelector('[data-form-hint]').textContent = hint;
  fromForm.querySelector('[data-form-hint]').hidden = false;
}
sourceField.addEventListener('input', () => {
  sourceField.removeAttribute('aria-invalid');
  fromForm.querySelector('[data-form-error]').hidden = true;
  if (!sourceField.value.trim()) sourceName = null;
  paintFromForm();
  formLink();
});
sourceVersion.addEventListener('change', () => {
  sourceVersion.removeAttribute('aria-invalid');
  fromForm.querySelector('[data-form-error]').hidden = true;
});
// Enter takes the first way, in the field as in a field of one line, and on the version.
for (const field of [sourceField, sourceVersion]) {
  field.addEventListener('keydown', e => {
    if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return;
    e.preventDefault();
    if (!convertIt.disabled) fromForm.requestSubmit(convertIt);
  });
}
fromForm.querySelector('[data-open-clar]').addEventListener('click', () => clarFile.click());
clarFile.addEventListener('change', async () => {
  const file = clarFile.files[0];
  clarFile.value = '';
  if (file) openFromContract({ text: await file.text(), name: nameOfFile(file) });
});
// *Cancel* and Esc stop a fetch or a conversion first, then leave the form.
const cancelFrom = () => (fetching?.form === fromForm ? cancelFetch(true) : converting?.form ? cancelConvert(true) : closeForms(true));
fromForm.querySelector('[data-form-cancel]').addEventListener('click', cancelFrom);
addEventListener('keydown', e => {
  if (e.key !== 'Escape' || !away || e.defaultPrevented || !(startView.contains(e.target) || e.target === document.body)) return;
  e.preventDefault();
  cancelFrom();
});
fromForm.addEventListener('submit', e => {
  e.preventDefault();
  if (converting || fetching) return;
  const call = e.submitter === callIt;
  if (call && callIt.getAttribute('aria-disabled') === 'true') return;
  const text = sourceField.value.trim();
  const id = idOf(text);
  if (!text) { refuse(fromForm, call ? 'Give the id of a deployed contract.' : 'Give the id of a deployed contract, or its Clarity.'); return; }
  if (call) {
    const out = check('deployed', id);
    if (out.problem) refuse(fromForm, out.problem);
    else fetchDependency(fromForm, 'deployed', id);
    return;
  }
  if (id) { convertContract({ id }, { form: true }); return; }
  if (!sourceVersion.value) { refuse(fromForm, 'Give its version of Clarity: the source does not say it.', sourceVersion); return; }
  try { localStorage.setItem(SOURCE_VERSION, sourceVersion.value); } catch { /* for this page only */ }
  const name = sourceName ?? 'contract';
  convertContract({ path: `${name}.clar`, name, source: sourceField.value, version: Number(sourceVersion.value) }, { form: true });
});
// A .clar dropped anywhere on the page opens the form with it (step 17l).
addEventListener('dragover', e => {
  if ([...(e.dataTransfer?.items ?? [])].some(i => i.kind === 'file')) e.preventDefault();
});
addEventListener('drop', async e => {
  const file = [...(e.dataTransfer?.files ?? [])].find(f => /\.clar$/i.test(f.name));
  if (!file) return;
  e.preventDefault();
  if (state.ready && !converting) openFromContract({ text: await file.text(), name: nameOfFile(file) });
});
// The conversion of *Convert it to Lucid*: from the form (`form`), its progress and its refusal in
// it, or from a link, on the message line, with *Cancel*; `deps`, its dependencies converted after
// it; `version`, the lucidc of the link, said when it is not this page's.
// `agent`: an agent's (`lucid_playground_import`), said as its own, the focus left where it is. What
// it gave: null once done, `{cancelled}`, or `{error, kind}`.
async function convertContract(target, { form = false, deps = false, version = null, agent = false } = {}) {
  if (converting) return { error: 'a conversion is in progress' };
  const run = converting = { controller: new AbortController(), target, form };
  const started = performance.now();
  const progress = text => {
    if (!form) { say(agent ? `An agent is ${text[0].toLowerCase()}${text.slice(1)}` : text, { undo: { label: 'Cancel', run: () => cancelConvert(true) }, agent: agent && 'progress' }); return; }
    sourceProgress.textContent = text;
    sourceProgress.hidden = false;
  };
  run.cancelled = said => {
    if (form) { busy(fromForm, false); sourceProgress.textContent = 'Cancelled: nothing written.'; sourceField.focus(); }
    else if (said) say('Conversion cancelled: nothing changed.');
  };
  if (form) {
    busy(fromForm, true);
    fromForm.querySelector('[data-form-error]').hidden = true;
    fromForm.querySelector('[data-form-hint]').hidden = true;
  }
  let out, answers = {}, failure = null, fetched = 0, kind;
  try {
    if (target.id) {
      progress(`Converting ${target.id}…`);
      ({ out, answers, fetched } = await imported({ import: target.id }, run, o => progress(`Converting ${target.id}: ${fetchingText(o).replace(/^F/, 'f')}`)));
    } else out = lucidc.import({ file: target.path, source: target.source, clarity_version: target.version, name: target.name });
  } catch (e) {
    if (e === CANCEL) return { cancelled: true };
    failure = e instanceof Unanswered ? e.message : `lucidc import failed: ${String(e?.message ?? e)}.`;
    kind = e?.kind;
  }
  if (converting !== run) return { cancelled: true };
  converting = null;
  if (form) busy(fromForm, false);
  if (!failure && out.diagnostics) {
    const { line, message } = refusalText(out.diagnostics);
    failure = `${line ? `line ${line}: ` : ''}${message}.`;
  }
  if (failure) {
    if (!form) { say(`Not converted: ${failure}`, { tone: 'error', agent }); return { error: failure, kind }; }
    refuse(fromForm, `Not converted: ${failure}`);
    sourceProgress.textContent = 'Nothing written.';
    return { error: failure, kind };
  }
  state.timings.convert = { took: performance.now() - started, contracts: Object.keys(answers).length, fetched, where: 'made' };
  closeForms();
  const note = version && version !== data.version ? ` · converted by lucidc ${data.version}; the link was made with ${version}` : '';
  openConverted(target, out, answers, { made: true, note, agent });
  if (!agent) input.focus();
  // A link's conversion is the project as the link gives it: nothing of the reader's to undo (17m).
  if (deps) await convertDependencies(note, { undo: false });
  return null;
}

// *Convert all to Lucid* (step 17n), at the right of the heading *Dependencies* of the list, beside
// the select of the files on a narrow screen, in any project: its deployed Clarity dependencies
// converted in it at their ids, as *Convert in this project* converts each, in one go. It is
// *Convert its N dependencies too* of step 17l, which only a project converted from an id offered.
// In the order of `lucidc import ID… --into` (step 23b), which the module gives: a contract that a
// dependency deployed before epoch 4.1 uses after that dependency, which the import refuses
// otherwise, else in the order of the list. Before them, the original of a contract converted
// beside it leaves the project, its interface kept, which Clarinet cannot deploy after them (an
// older epoch, while the Lucid deploys in 4.1); one that another source of the project names
// stays, and is converted at its id with them, as `lucidc import --into` converts it: a contract
// that calls it back calls it there (step 19a). On a
// copy of the files, which the project takes at the end: until then the page, its build, Clarinet
// and the storage have the project as it was, and the editor is read-only; a refusal, *Cancel* or a
// change of the project meanwhile leaves it so. Its progress on the message line, with *Cancel*;
// one message, one *Undo*. Not the default: a contract may have hundreds of dependencies.
// `ids`: an agent's (`lucid_playground_import`, `mode: "into"`, step 23c), the contracts given
// converted as `lucidc import ID… --into` converts them, a Clarity dependency of the project or
// another, said as the agent's, the focus left where it is; no original leaves the project. What
// it gave: null once done, `{cancelled}`, or `{error, kind}`.
function dependenciesOf() {
  const found = dependenciesToConvert(texts(), lists());
  return found.deps.length ? found : null;
}
async function convertDependencies(note = '', { undo = true, ids = null } = {}) {
  if (converting) return { error: 'a conversion is in progress' };
  const agent = Boolean(ids);
  const found = agent ? { deps: ids.map(id => ({ id, path: [...lists()].find(([, e]) => e.list === 'dependencies' && e.name === id)?.[0] })), left: [] } : dependenciesOf();
  if (!found) return null;
  const run = converting = { controller: new AbortController(), all: true, ids };
  const kept = snapshot();
  const started = performance.now();
  const total = found.deps.length;
  // The copy that the conversion writes, and what a conversion wrote in it.
  const work = new Map([...kept.files].map(([path, f]) => [path, { ...f }]));
  const converted = { ...kept.converted };
  convertButton.disabled = true;
  paintFiles();
  run.cancelled = said => {
    paintFiles();
    if (!said) return;
    say('Conversion cancelled: nothing changed.');
    if (!agent) [...root.querySelectorAll('[data-convert-all]')].find(b => b.offsetParent)?.focus();
  };
  const cancel = { label: 'Cancel', run: () => cancelConvert(true) };
  // Its progress, the contract converted and how far its fetch went, as the agent's or not.
  const progress = (d, out) => {
    const fetching = out && fetchingText(out).replace(/^F/, 'f');
    const at = !agent ? `Converting the dependencies: ${done + 1} of ${total}` : total > 1 ? `An agent is converting into the project: ${done + 1} of ${total}` : null;
    const text = at ? `${at}, ${fetching ?? `${agent ? d.id : short(d.id)}…`}` : `An agent is converting ${d.id} into the project${fetching ? `: ${fetching}` : '…'}`;
    say(text, { undo: cancel, agent: agent && 'progress' });
  };
  let failure = null, kind, definitions = 0, same = 0, done = 0;
  // The file that each one converted or gone leaves in its place: its Lucid.
  const lucidOf = new Map();
  // The originals out first, the last entry first; each interface kept, `deps/ID.json` (step 17m).
  const all = lists();
  let manifest = work.get('lucid.json').text;
  for (const o of [...found.left].sort((a, b) => all.get(b.path).index - all.get(a.path).index)) {
    const edited = lucidc.edit({ manifest, remove: ['dependencies', all.get(o.path).index] });
    if (edited.error) { failure = `lucid.json could not be edited (${edited.error.replace(/^lucid\.json: /, '')}).`; break; }
    manifest = edited.manifest;
    const beside = o.path.replace(/\.clar$/, '.json'), interfaceKept = `deps/${o.id}.json`;
    work.delete(o.path);
    if (beside !== interfaceKept && work.has(beside)) {
      work.set(interfaceKept, work.get(beside));
      work.delete(beside);
    }
    lucidOf.set(o.path, [...work].find(([path, f]) => path.endsWith('.luc') && f.text.startsWith(`// Imported from ${o.id}.\n`))?.[0]);
  }
  work.get('lucid.json').text = manifest;
  const sequence = failure ? { order: [] } : lucidc.import({ order: found.deps.map(d => d.id), into: Object.fromEntries([...work].map(([path, f]) => [path, f.text])) });
  if (!sequence.order) failure = refusalText(sequence.diagnostics).message + '.';
  const queue = (sequence.order ?? []).map(id => found.deps.find(d => d.id === id));
  const order = queue.map(d => d.id);
  try {
    while (queue.length) {
      const d = queue.shift();
      progress(d);
      // The page paints, and *Cancel* answers, between two conversions.
      await new Promise(go => setTimeout(go));
      if (converting !== run) return { cancelled: true };
      const into = Object.fromEntries([...work].map(([path, f]) => [path, f.text]));
      const { out } = await imported({ import: d.id, into }, run, o => progress(d, o));
      if (out.diagnostics) {
        const { line, message } = refusalText(out.diagnostics);
        failure = `${agent ? d.id : short(d.id)}${line ? `, line ${line}` : ''}: ${message}.`;
        break;
      }
      const lucid = applyConversion(out, work, converted);
      if (d.path) lucidOf.set(d.path, lucid);
      definitions += out.definitions.lucid + out.definitions.clarity;
      if (out.interface.same === true) same++;
      done++;
    }
  } catch (e) {
    if (e === CANCEL) return { cancelled: true };
    failure = e instanceof Unanswered ? e.message : `lucidc import failed: ${String(e?.message ?? e)}.`;
    kind = e?.kind;
  }
  if (converting !== run) return { cancelled: true };
  converting = null;
  convertButton.disabled = false;
  // Changed meanwhile by an action that does not cancel it: not written over.
  if (!failure && (state.files.size !== kept.files.size || [...state.files].some(([path, f]) => kept.files.get(path)?.text !== f.text))) failure = 'the project changed meanwhile.';
  if (failure) {
    paintFiles();
    say(`Not converted: ${failure}`, { tone: 'error', agent });
    return { error: failure, kind };
  }
  // The link of a conversion from an id, `&deps`, while it was the link of the project (step 17l):
  // its original among the dependencies taken, left or converted.
  const p = state.project, live = p?.convert?.hash === changesHash(edits());
  state.files = work;
  state.converted = converted;
  state.timings.dependencies = { took: performance.now() - started, contracts: total };
  if (p?.convert && [...found.left, ...found.deps].some(d => d.id === p.convert.id)) state.project = { ...p, convert: { ...p.convert, deps: true, hash: live ? changesHash(edits()) : p.convert.hash } };
  paintAbout();
  // The file in the editor, or the Lucid in its place; the focus, which the button had, on *Undo*.
  const active = work.has(state.active) ? state.active : lucidOf.get(state.active) ?? ordered(work.keys())[0];
  const focus = !document.activeElement || document.activeElement === document.body || document.activeElement.matches('[data-convert-all], [data-status] *');
  state.active = null;
  show(active);
  changed();
  const what = agent ? `${listedWords(order)} at ${total === 1 ? 'its id' : 'their ids'}` : total === 1 ? `${short(found.deps[0].id)} at its id` : `the ${total} dependencies at their ids`;
  const iface = same === total ? `same interface${total === 1 ? '' : 's'}` : total === 1 ? 'another interface' : `${total - same} of ${total} with another interface`;
  const gone = found.left.length ? `; the original${found.left.length === 1 ? '' : 's'} ${found.left.map(o => short(o.id)).join(', ')} left the project` : '';
  say(`${agent ? 'An agent converted' : 'Converted'} ${what}: ${counted(definitions, 'definition')}, ${iface}${gone}${note}`, { undo: undo ? kept : null, lints: true, agent });
  if (focus && !agent) statusBox.querySelector('[data-undo]')?.focus();
  invalidate();
  compile();
  return null;
}
convertAllButton.addEventListener('click', () => convertDependencies());

// *Make it mine* (step 22f), in the head of the editor on the Lucid of a contract at an id, which
// *Convert in this project* or *Convert all to Lucid* wrote: a copy of the contract made the
// project's own, deployed from its address under its name, as `lucidc own` makes it, by the
// compiler (`lucid_own`), at once. The files written and removed, the editor on the copy, and
// *Undo*, which gives the project back; the message says when the original stays at its id, for
// the contracts left at their ids that name it, and counts the lines of the notes, each at its
// line of the copy in the editor and in Problems (`notesShown`). A refusal on the message line,
// in the module's words, what to do in the page's.
// The ids of the contract whose Lucid `path` holds at an id, or null.
function ownable(path) {
  const entry = lists().get(path);
  if (entry?.list !== 'contracts' || !path.endsWith('.luc')) return null;
  const ids = entry.names.filter(n => n.includes('.'));
  return ids.length ? ids : null;
}
// `text` with each id shortened to the first characters of its address, `SP3K8….alex-vault`,
// where its name alone would name another contract of the project, or another id of the text, as
// the list of the files tells them apart; the others are left whole, for `short`.
const ID = /\bS[0-9A-Z]{20,}\.[A-Za-z][\w-]*/g;
function distinct(text) {
  const manifest = readManifest(textOf('lucid.json'));
  const entries = ['contracts', 'dependencies'].flatMap(list => (Array.isArray(manifest?.[list]) ? manifest[list] : []).map(e => e?.name));
  const all = [...new Set([...entries.filter(n => typeof n === 'string'), ...(String(text).match(ID) ?? [])])];
  return String(text).replace(ID, id => (all.some(other => other !== id && short(other) === short(id)) ? shortId(id) : id));
}
// A refusal of `lucid_own` as the page says it: the module's words, the commands of `lucidc` given
// as what the page or its tool does (`agent`).
function ownSaid(message, agent = false) {
  const into = agent ? 'which the user does with Convert to Lucid, In this project, on its file' : 'with Convert to Lucid, In this project, on its file';
  return message.replace(/^lucid\.json: (?=the project)/, '').replace(/, and nothing is made yours: `lucidc own` takes a project that compiles$/,
    agent ? ': fix the errors that lucid_playground_read gives first' : ': fix the errors that Problems lists first')
    .replace(/`lucidc import \S+ --into lucid\.json` converts a dependency there/, `${agent ? "the user's " : ''}Convert to Lucid, In this project, on its file converts a dependency there`)
    .replace(/`lucidc import \S+ --into lucid\.json`/g, into)
    .replace(/`lucidc own`/g, agent ? 'lucid_playground_own' : 'Make it mine');
}
const listedWords = words => (words.length < 3 ? words.join(' and ') : `${words.slice(0, -1).join(', ')} and ${words.at(-1)}`);
// What `out` made yours, for the message line, one line: each contract by its name; a contract of
// the project that was its copy already; each original that stays at its id, the first contract
// left at its id that names it and how many others; how many lines of the copies still name the
// original's deployer, each a note at its line, which Problems lists.
function ownMade(out, agent) {
  const one = out.contracts.length === 1;
  const lead = `${agent ? 'An agent made' : 'Made'} ${listedWords(out.contracts.map(c => c.name))} yours`;
  const already = out.contracts.filter(c => c.already).map(c => (one ? `: ${c.source} is its copy already` : `; ${c.source} is the copy of ${c.name} already`));
  const kept = out.contracts.filter(c => c.kept_for.length).map(c => {
    const others = c.kept_for.length - 1;
    return `; the original${one ? '' : ` of ${c.name}`} stays at its id, named by ${c.kept_for[0]}${others ? ` and ${counted(others, 'other')}` : ''}`;
  });
  const lines = new Set(out.notes.map(n => `${n.file}\n${n.line}`)).size;
  const whose = new Set(out.notes.map(n => n.file)).size > 1 ? "their originals' deployers" : "its original's deployer";
  const noted = lines ? `; ${counted(lines, 'line')} still ${lines === 1 ? 'names' : 'name'} ${whose}: Problems lists ${lines === 1 ? 'it' : 'them'}` : '';
  return `${lead}${already.join('')}${kept.join('')}${noted}.`;
}
// The contracts made yours, written in the page: `out.files`, `out.removed`, the Lucid that a
// conversion wrote still marked as such in its copy (`converted`); the editor on the copy of the
// contract that it showed, or, for an agent, on the file it showed while it stays; the message,
// with *Undo*. Returns the message, its ids whole.
function applyOwn(out, { agent = false } = {}) {
  const kept = snapshot();
  const shown = lists().get(kept.active)?.names ?? [];
  const converted = { ...state.converted };
  for (const c of out.contracts) if (c.copied_from && converted[c.copied_from]) converted[c.source] = converted[c.copied_from];
  for (const path of out.removed) {
    delete converted[path];
    state.files.delete(path);
  }
  for (const [path, text] of out.files.filter(([path]) => allowed(path))) {
    const file = state.files.get(path);
    if (file) file.text = text;
    else state.files.set(path, { text, start: 0, end: 0, scroll: 0, left: 0 });
  }
  state.converted = converted;
  // The notes of the copies made now, at their lines, in place of those of these files before.
  const notes = { ...(state.notes && structuredClone(state.notes)) };
  for (const path of new Set(out.contracts.map(c => c.source))) {
    if (!state.files.has(path)) continue;
    const here = out.notes.filter(n => n.file === path).map(({ line, principal, kind, reason }) => ({ line, principal, kind, reason }));
    if (here.length) notes[path] = { text: textOf(path), notes: here };
    else delete notes[path];
  }
  state.notes = Object.keys(notes).length ? notes : null;
  const copy = out.contracts.find(c => shown.includes(c.id))?.source;
  const active = (agent || !copy) && state.files.has(kept.active) ? kept.active : copy ?? out.contracts[0].source;
  state.active = null;
  show(active);
  changed();
  const text = ownMade(out, agent);
  say(distinct(text), { undo: kept, agent });
  invalidate();
  compile();
  if (agent) for (const path of new Set(out.contracts.map(c => c.source))) lit(path);
  return text;
}
// *Make it mine* on the contract in the editor: made yours, or a refusal.
function makeMine() {
  const ids = ownable(state.active);
  if (!ids || converting) return;
  const out = lucidc.own({ own: ids, files: Object.fromEntries(texts()) });
  if (out.diagnostics) {
    say(`Not made yours: ${ownRefusal(out)}.`, { tone: 'error' });
    return;
  }
  const focus = document.activeElement === ownButton;
  applyOwn(out);
  if (focus) statusBox.querySelector('[data-undo]')?.focus();
}
// Why `lucid_own` refused, its last diagnostic, after the errors of a project that does not
// compile: those of the project as it is, which Problems lists, or else the first of the project
// made yours. For the page, each id that its name alone would not tell apart shortened.
function ownRefusal(out, agent = false) {
  const said = out.diagnostics.at(-1), errors = out.diagnostics.slice(0, -1);
  const listed = /^lucid\.json: the project does not compile, and nothing is made yours/.test(said.message);
  const first = errors.length && !listed ? ` (${errors[0].message.replace(/\.$/, '')}${errors.length > 1 ? `, and ${counted(errors.length - 1, 'other error')}` : ''})` : '';
  const text = `${ownSaid(said.message, agent).replace(/\.$/, '')}${first}`;
  return agent ? text : distinct(text);
}
ownButton.addEventListener('click', makeMine);

// ---------------------------------------------------------------- compiling
function compile() {
  clearTimeout(compileTimer);
  const started = performance.now();
  const out = lucidc.build({ files: Object.fromEntries(texts()) });
  const took = performance.now() - started;
  state.out = out;
  state.timings.compile = took;
  state.timings.firstCompile ??= performance.now();
  state.generation++;
  paintBuild();
  // Under `deny_warnings`, Clarinet checks the contracts before a warning refuses them.
  if (state.checkStatus === 'ready' && (out.contracts.length || readManifest(textOf('lucid.json'))?.deny_warnings === true)) scheduleValidation();
  else {
    if (state.checkStatus === 'ready') setState('clarinet', 'none', 'Not validated: nothing compiled');
    paintRun();
  }
}
// The build shown: lucidc's verdict, the source underlined, the files, the Clarity, the problems.
function paintBuild() {
  const out = state.out;
  const errors = out.diagnostics.filter(d => d.severity === 'error');
  if (out.contracts.length) setState('lucid', 'ok', `Compiled in ${ms(state.timings.compile)}`);
  else setState('lucid', 'error', `Not compiled: ${counted(errors.length, 'error')}`);
  paintSource();
  paintFiles();
  paintOutput();
  paintProblems();
}
let paintedClarity = null;
// The Clarity of the contract that `state.tab` asks for, the one in the editor once the build has
// it (step 17k), or of the contract of the editor, or of the first; each tab by the contract's
// name, its id in its title. A Clarity file in the editor: the pane says so, its tabs at hand
// (`state.tab` false, step 17l, D1). A contract converted whose interface is still the original's,
// as the build computes it, says it on its tab.
function paintOutput() {
  const fresh = state.out.contracts.length > 0;
  if (fresh) state.shown = state.out.contracts;
  const shown = state.shown;
  const entry = lists().get(state.active);
  const clarity = state.tab === false && state.active?.endsWith('.clar');
  const tab = clarity ? null : [state.tab, entry?.list === 'contracts' && entry.name, shown[0]?.name].find(n => n && shown.some(c => c.name === n)) ?? null;
  const mark = c => (c.original?.same_interface ? `<span class="pg-tab__mark" title="${esc(`The interface of ${c.original.id}`)}">same interface</span>` : '');
  const tabs = shown.map(c => `<button type="button" role="tab" class="pg-tab" aria-selected="${c.name === tab}" data-tab="${esc(c.name)}" title="${esc(c.name)}">${esc(short(distinct(c.name)))}.clar${mark(c)}</button>`).join('')
    || '<span class="pg-tab" aria-selected="true">Clarity</span>';
  if (outTabs.innerHTML !== tabs) {
    outTabs.innerHTML = tabs;
    // The tab shown in view, the head scrolled when the tabs do not fit in it.
    const head = outTabs.parentElement, on = outTabs.querySelector('[aria-selected="true"]');
    const [a, b] = [on?.getBoundingClientRect(), head.getBoundingClientRect()];
    if (a && (a.left < b.left || a.right > b.right)) head.scrollLeft += a.left - b.left - 12;
  }
  const c = shown.find(c => c.name === tab);
  if (clarity) {
    const name = short(entry?.name || state.active.slice(state.active.lastIndexOf('/') + 1).replace(/\.clar$/, ''));
    // The tabs above are another thing, the Clarity that the project's Lucid compiles to (17m).
    const above = shown.length ? ` ${shown.length === 1 ? 'The tab above is' : 'The tabs above are'} the Clarity of its Lucid.` : '';
    outCode.innerHTML = `<span class="pg-empty">${esc(name)} is Clarity: the editor shows it.${esc(above)}</span>`;
    paintedClarity = null;
  } else if (c?.clarity !== paintedClarity || !c) {
    outCode.innerHTML = c?.clarity ? lines(c.clarity.replace(/\n$/, ''), 'clarity').join('\n') + '\n'
      : c ? '<span class="pg-empty">No Clarity yet: the contract defines nothing.</span>'
      : '<span class="pg-empty">No Clarity: lucidc refused the project.</span>';
    paintedClarity = c?.clarity ?? null;
  }
  outNote.hidden = fresh || !c;
  root.classList.toggle('is-refused', !fresh);
}
outTabs.addEventListener('click', e => {
  const tab = e.target.closest('[data-tab]');
  if (!tab) return;
  state.tab = tab.dataset.tab;
  paintOutput();
});
// The id of the deployed contract whose files a diagnostic says are missing: it offers *Fetch*.
const fetchable = d => d.message.match(/`lucidc deps add (S[0-9A-Z]+\.[A-Za-z][\w-]*)` fetches/)?.[1];
// The problems of the build, Clarinet's among them once it has checked the project, as the Problems
// panel of an editor lists them (step 17m): by file, with its count, those with an error first,
// those without a file before them; in a file, by rule and message, the errors first, each once
// with its count, a warning by its name, an error by the stage that refused it; its message on
// one line, its code spans as code, the whole in its title, and `?` to the warning's section of
// Warnings; under it, each place, its line and column and the line of the file there, which
// selects it in the editor. A problem without a place says its message whole. Each group folds,
// by a click, Enter or Space, and the arrows move between the rows as in a tree. Their count in
// the tab, coloured by the worst.
const folded = new Set();
let paintedProblems = null;
const CHEVRON = '<svg class="pg-chev" viewBox="0 0 16 16" aria-hidden="true"><path d="M6 3.5 10.5 8 6 12.5"/></svg>';
const ICONS = {
  error: '<svg class="pg-sevicon" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6"/><path d="m5.7 5.7 4.6 4.6m0-4.6-4.6 4.6"/></svg>',
  warning: '<svg class="pg-sevicon" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 2.3 14.2 13.2H1.8Z"/><path d="M8 6.5v3.2m0 1.8v.2"/></svg>',
  info: '<svg class="pg-sevicon" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6"/><path d="M8 7.2v3.8m0-6v.2"/></svg>',
};
// The errors first, then the warnings, then the notes.
const RANK = { error: 0, warning: 1, info: 2 };
const rank = d => RANK[d.severity] ?? 1;
// What made a problem, when it has no name: Clarinet, *Make it mine*, or a stage of lucidc.
const ORIGINS = { clarinet: 'Clarinet', own: 'Make it mine' };
const originName = d => ORIGINS[d.origin] ?? d.origin;
// A warning's section of Warnings, on this site: the address that its diagnostic gives, `url`,
// read from the site's root.
const helpHref = url => { const u = new URL(url); return '..' + u.pathname.replace(/^\/lucid/, '') + u.hash; };
// The rule of a problem, as Problems and the hover name it: a warning by its name, as code, an
// error by the stage that refused it; and `?`, to the warning's section of Warnings in a new tab.
const ruleName = d => (d.name ? `<code class="pg-prule__name">${esc(d.name)}</code>` : `<span class="pg-prule__name">${esc(originName(d))}</span>`);
const helpLink = d => (d.name && d.url ? `<a class="pg-help" href="${esc(helpHref(d.url))}" ${NEW_TAB} title="${esc(d.name)}, in Warnings and lints (opens in a new tab)" aria-label="${esc(d.name)}, in Warnings and lints, opens in a new tab">?</a>` : '');
// The line of a file at a place, without its indentation, the range marked; from just before the
// range when it starts far in.
function excerpt(rows, d) {
  const row = rows[d.range.start.line - 1] ?? '';
  const from = charToUnit(row, d.range.start.column);
  const to = d.range.end.line === d.range.start.line ? Math.max(charToUnit(row, d.range.end.column), from) : row.length;
  const indent = row.length - row.trimStart().length;
  const start = from - indent > 48 ? from - 16 : Math.min(indent, from);
  return `${start > indent ? '…' : ''}${esc(row.slice(start, from))}<span class="pg-ploc__mark">${esc(row.slice(from, to))}</span>${esc(row.slice(to).trimEnd())}`;
}
function paintProblems() {
  const all = problemsOf();
  const files = new Map();
  all.forEach((d, i) => {
    const file = fileOf(d) ?? '';
    if (!files.has(file)) files.set(file, { file, errors: 0, count: 0, rules: new Map() });
    const f = files.get(file);
    const key = `${d.severity}\n${d.name ?? d.origin}\n${d.message}`;
    if (!f.rules.has(key)) f.rules.set(key, { key, d, at: [] });
    f.rules.get(key).at.push(i);
    f.count++;
    if (d.severity === 'error') f.errors++;
  });
  const place = i => (all[i].range ? all[i].range.start.line * 1e6 + all[i].range.start.column : 0);
  const worse = (a, b) => rank(a.d) - rank(b.d) || place(a.at[0]) - place(b.at[0]);
  let n = 0;
  const rule = (f, r, rows) => {
    const { d } = r;
    const placed = r.at.filter(i => all[i].range).sort((a, b) => place(a) - place(b));
    const head = `${ICONS[d.severity] ?? ''}<span class="pg-sr">${esc(d.severity)}: </span>${ruleName(d)}${r.at.length > 1 ? `<span class="pg-prule__n">×${r.at.length}</span>` : ''}<span class="pg-prule__msg">${inline(d.message)}</span>`;
    const id = fetchable(d);
    const after = (id ? `<button type="button" class="pg-btn pg-btn--small" data-fetch="${esc(id)}" aria-label="Fetch ${esc(id)}">Fetch</button>` : '') + helpLink(d);
    const attrs = `class="pg-prule pg-prule--${esc(d.severity)}${placed.length ? '' : ' pg-prule--whole'}" data-rule="${esc(d.name ?? d.origin)}" data-severity="${esc(d.severity)}" data-origin="${esc(d.origin)}"`;
    if (!placed.length) return `<li ${attrs}><div class="pg-prule__head"><span class="pg-prule__fold"><span class="pg-chev"></span>${head}</span>${after}</div></li>`;
    const key = `r\n${f.file}\n${r.key}`, list = `pg-pr-${n++}`, open = !folded.has(key);
    const rowsOf = placed.map(i => {
      const p = all[i], at = `${p.range.start.line}:${p.range.start.column}`;
      return `<li><button type="button" class="pg-ploc" data-problem="${i}" data-key="${esc(`l\n${f.file}\n${at}\n${r.key}`)}"${rows ? '' : ' disabled'}>`
        + `<span class="pg-ploc__at">${at}</span><span class="pg-ploc__line">${rows ? excerpt(rows, p) : ''}</span></button></li>`;
    }).join('');
    return `<li ${attrs} data-group><div class="pg-prule__head"><button type="button" class="pg-prule__fold" data-fold="${esc(key)}" data-key="${esc(key)}" aria-expanded="${open}" aria-controls="${list}" title="${esc(bare(d.message))}">${CHEVRON}${head}</button>${after}</div>`
      + `<ul class="pg-plocs" id="${list}" role="list"${open ? '' : ' hidden'}>${rowsOf}</ul></li>`;
  };
  const html = [...files.values()].sort((a, b) => (b.file === '') - (a.file === '') || (b.errors > 0) - (a.errors > 0)).map(f => {
    const rows = state.files.has(f.file) ? textOf(f.file).split('\n') : null;
    const rules = [...f.rules.values()].sort(worse).map(r => rule(f, r, rows)).join('');
    if (!f.file) return rules;
    const key = `f\n${f.file}`, list = `pg-pf-${n++}`, open = !folded.has(key);
    const shown = short(f.file), cut = shown.lastIndexOf('/') + 1;
    return `<li class="pg-pfile" data-file="${esc(f.file)}" data-group><button type="button" class="pg-pfile__head" data-fold="${esc(key)}" data-key="${esc(key)}" aria-expanded="${open}" aria-controls="${list}" title="${esc(f.file)}">`
      + `${CHEVRON}<span class="pg-file__name"><span class="pg-file__dir">${esc(shown.slice(0, cut))}</span>${esc(shown.slice(cut))}</span><span class="pg-pfile__count"> · ${f.count}</span></button>`
      + `<ul class="pg-prules" id="${list}" role="list"${open ? '' : ' hidden'}>${rules}</ul></li>`;
  }).join('');
  // Painted again only when it changes, the focus kept on its row.
  if (html !== paintedProblems) {
    const focused = document.activeElement?.closest?.('[data-problems] [data-key]')?.dataset.key;
    problems.innerHTML = paintedProblems = html;
    if (focused) problems.querySelector(`[data-key="${CSS.escape(focused)}"]`)?.focus();
  }
  // The warnings of a contract as its conversion wrote it are what lucidc and Clarinet find in the
  // original (step 17l): said so above them, with the page that explains each.
  const lints = lintsOnOriginal().length;
  const head = $('[data-problems-head]');
  head.hidden = !lints;
  head.innerHTML = lints ? `${esc(counted(lints, 'lint'))} on the original · <a href="../docs/warnings/" ${NEW_TAB}>Warnings and lints${NEW_TAB_SAID}</a>` : '';
  head.title = lints ? `${counted(lints, 'lint')} on the original, whose code the conversion keeps as it was` : '';
  const count = $('[data-problems-count]');
  count.textContent = all.length ? String(all.length) : '';
  count.dataset.severity = all.length ? ['error', 'warning', 'info'][Math.min(...all.map(rank))] : '';
  $('[data-problems-empty]').hidden = all.length > 0;
}
// A group folded or unfolded, kept so for the next builds.
function fold(button, open = button.getAttribute('aria-expanded') !== 'true') {
  button.setAttribute('aria-expanded', String(open));
  $(`#${button.getAttribute('aria-controls')}`).hidden = !open;
  if (open) folded.delete(button.dataset.fold);
  else folded.add(button.dataset.fold);
}
problems.addEventListener('click', e => {
  if (offerFetch(e)) return;
  const toggle = e.target.closest('[data-fold]');
  if (toggle) { fold(toggle); return; }
  const b = e.target.closest('[data-problem]');
  if (b) selectRange(problemsOf()[Number(b.dataset.problem)]);
});
// The arrows as in a tree: up and down between the rows shown, Home and End; right unfolds a group
// or enters it, left folds it or goes up to the group that holds the row.
problems.addEventListener('keydown', e => {
  const row = e.target.closest('[data-key]');
  if (!row || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
  const rows = [...problems.querySelectorAll('[data-key]')].filter(r => !r.closest('ul[hidden]'));
  const at = rows.indexOf(row);
  // `true` or `false` for a group, null for a place; the group that holds the row.
  const open = row.getAttribute('aria-expanded');
  const holder = (open ? row.closest('[data-group]').parentElement : row).closest('[data-group]');
  let next = null;
  if (e.key === 'ArrowDown') next = rows[at + 1];
  else if (e.key === 'ArrowUp') next = rows[at - 1];
  else if (e.key === 'Home') next = rows[0];
  else if (e.key === 'End') next = rows.at(-1);
  else if (e.key === 'ArrowRight' && open === 'false') fold(row, true);
  else if (e.key === 'ArrowRight' && open === 'true') next = rows[at + 1];
  else if (e.key === 'ArrowLeft' && open === 'true') fold(row, false);
  else if (e.key === 'ArrowLeft') next = holder?.querySelector('[data-fold]');
  else if (e.key !== 'ArrowRight') return;
  e.preventDefault();
  next?.focus();
});
// The two tabs under the Clarity (step 17k): the run, and the problems, which leave the editor
// the height of the page; the arrows move between them.
const bottomTabs = $('[data-bottom-tabs]');
function showBottom(which, focus = false) {
  for (const tab of bottomTabs.querySelectorAll('[data-bottom]')) {
    const on = tab.dataset.bottom === which;
    tab.setAttribute('aria-selected', String(on));
    tab.tabIndex = on ? 0 : -1;
    $(`#${tab.getAttribute('aria-controls')}`).hidden = !on;
    if (on && focus) tab.focus();
  }
  for (const el of root.querySelectorAll('[data-run-only]')) el.classList.toggle('pg-off', which !== 'run');
}
bottomTabs.addEventListener('click', e => {
  const tab = e.target.closest('[data-bottom]');
  if (tab) showBottom(tab.dataset.bottom);
});
bottomTabs.addEventListener('keydown', e => {
  if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
  e.preventDefault();
  showBottom(bottomTabs.querySelector('[aria-selected="false"]').dataset.bottom, true);
});

// ---------------------------------------------------------------- Clarinet
function invalidate() {
  if (state.verdict) state.verdict = null;
  state.simnet = null;
  if (state.checkStatus === 'ready') setState('clarinet', 'pending', 'Not validated: the project changed');
}
let validationTimer;
function scheduleValidation() {
  clearTimeout(validationTimer);
  setState('clarinet', 'pending', 'Validating…');
  paintRun();
  validationTimer = setTimeout(validate, 250);
}
// Clarinet's check and the SDK load by themselves once the page is ready and has compiled, when the
// browser is idle, the check first; the editor and the compiler work meanwhile. A visitor who asked
// to save data loads them by a button.
function startClarinet() {
  if (state.checkStatus === 'save-data') {
    setState('clarinet', 'none', 'Not validated: Clarinet not loaded');
    paintRun();
    return;
  }
  setState('clarinet', 'pending', 'Loading Clarinet…');
  const idle = window.requestIdleCallback ?? (f => setTimeout(f, 200));
  idle(() => loadClarinet(), { timeout: 2000 });
}
// The check, then the project validated while the SDK downloads.
async function loadClarinet() {
  const loading = state.checkStatus !== 'ready';
  await loadCheck();
  if (state.checkStatus !== 'ready') return;
  const sdk = loadSdk();
  if (!loading) return sdk;
  if (state.out?.contracts.length || readManifest(textOf('lucid.json'))?.deny_warnings === true) await validate();
  else { setState('clarinet', 'none', 'Not validated: nothing compiled'); paintRun(); }
  await sdk;
}
// Clarinet's check: its bindings, then its WebAssembly module; then, while the SDK downloads, the
// session that each check starts from, prepared once (`prepare`, wasm/clarinet/clarinet.mjs): the
// SIP traits deployed and the epoch moved to 4.1, which deploys the boot contracts of every epoch
// on the way, some 190 ms in Chrome. It was most of the first validation; counted now in "Loading
// Clarinet…", "Validated by Clarinet in" gives the time of the check itself, the first as the next.
async function loadCheck() {
  if (state.checkStatus === 'loading' || state.checkStatus === 'ready') return;
  state.checkStatus = 'loading';
  state.checkError = null;
  setState('clarinet', 'pending', 'Loading Clarinet…');
  paintRun();
  const started = performance.now();
  try {
    const glue = await import('../generated/clarinet.js');
    await glue.default({ module_or_path: checkUrl });
    state.check = glue.check;
    state.timings.checkLoad = performance.now() - started;
  } catch (e) {
    state.check = null;
    state.checkStatus = 'failed';
    state.checkError = String(e?.message ?? e);
    setState('clarinet', 'none', 'Not validated: Clarinet could not be loaded');
    paintRun();
    return;
  }
  loadSdk();
  const preparing = performance.now();
  try {
    prepare(state.check, { traits: data.traits, lints: state.lints });
    state.timings.prepare = performance.now() - preparing;
  } catch { /* the first validation prepares it */ }
  state.checkStatus = 'ready';
}
// The SDK, for the run panel: the contracts that Clarinet accepted are deployed in its simnet,
// which tracks the cost of each call (`SDKOptions(trackCosts)`, which `initSimnet` does not set).
// Loaded once at a time: the promise of the load under way, or a new one after a failure.
let sdkLoad = null;
function loadSdk() {
  if (state.sdkStatus !== 'loading' && state.sdkStatus !== 'ready') sdkLoad = sdkLoaded();
  return sdkLoad;
}
async function sdkLoaded() {
  state.sdkStatus = 'loading';
  state.sdkError = null;
  paintRun();
  const started = performance.now();
  // Its WebAssembly module, asked for with its scripts rather than once they have run: it downloads
  // while the check prepares its session (loadCheck), and the run panel comes some 200 ms sooner at
  // 20 Mbit/s.
  const module = fetch(sdkUrl);
  module.catch(() => { /* given to init, which says why */ });
  try {
    const [sdk, wasm, transactions] = await Promise.all([import('@stacks/clarinet-sdk-browser'), import('@stacks/clarinet-sdk-wasm-browser'), import('@stacks/transactions')]);
    // The SDK's WebAssembly module, loaded once.
    await sdk.init({ module_or_path: module });
    const simnet = () => new Proxy(new sdk.SDK(sdk.defaultVfs, new wasm.SDKOptions(true, false)), sdk.getSessionProxy());
    state.sdk = { simnet, Cl: transactions.Cl };
    state.timings.sdkLoad = performance.now() - started;
  } catch (e) {
    state.sdk = null;
    state.sdkStatus = 'failed';
    state.sdkError = String(e?.message ?? e);
    paintRun();
    return;
  }
  state.sdkStatus = 'ready';
  const v = state.verdict;
  if (v?.generation === state.generation && !v.refused && state.out.contracts.length && !state.simnet) await deploy();
  paintRun();
}
// Clarinet checks the project as `lucidc build` checks it, and lucidc places what it found; once
// Clarinet accepts the contracts, the SDK deploys them for the run panel.
async function validate() {
  clearTimeout(validationTimer);
  const generation = state.generation;
  setState('clarinet', 'pending', 'Validating…');
  const started = performance.now();
  let checked;
  try {
    checked = checkProject({ lucidc, check: state.check, files: Object.fromEntries(texts()), traits: data.traits, lints: state.lints, built: state.out });
  } catch (e) {
    if (generation !== state.generation) return;
    state.verdict = { generation, refused: true, failure: String(e?.message ?? e) };
    setState('clarinet', 'none', 'Not validated: Clarinet failed on this project');
    paintRun();
    return;
  }
  const took = performance.now() - started;
  if (generation !== state.generation) return; // the project changed meanwhile
  if (!checked) {
    setState('clarinet', 'none', 'Not validated: nothing compiled');
    paintRun();
    return;
  }
  state.out = checked.built;
  state.plan = checked.plan;
  state.simnet = null;
  state.timings.validate = took;
  state.timings.firstValidated ??= performance.now();
  const contracts = checked.plan.deployments.filter(e => e.lucid).length;
  (state.timings.validations ??= []).push({ took, accepted: !checked.refused, contracts });
  state.verdict = { generation, refused: checked.refused, took };
  const errors = checked.built.diagnostics.filter(d => d.origin === 'clarinet' && d.severity === 'error').length;
  // The warnings of the visitor's code, and the lints on the original of a contract as its
  // conversion wrote it (step 17l).
  const original = checked.built.diagnostics.filter(d => d.severity === 'warning' && asConverted(fileOf(d))).length;
  const warnings = checked.built.diagnostics.filter(d => d.severity === 'warning').length - original;
  if (checked.refused) setState('clarinet', 'error', `Refused by Clarinet: ${counted(errors, 'error')}`);
  else setState('clarinet', 'ok', `Validated by Clarinet in ${ms(took)}${warnings ? `, ${counted(warnings, 'warning')}` : ''}${original ? `, ${counted(original, 'lint')} on the original` : ''}`);
  paintBuild();
  paintStatus();
  if (!checked.refused && checked.built.contracts.length && state.sdkStatus === 'ready') await deploy();
  paintRun();
}
// The plan that Clarinet accepted, deployed in a simnet of the SDK, for the calls of the run panel:
// the SIP traits in the epoch the session starts in (2.05), then the dependencies and the
// contracts, each in its epoch (wasm/clarinet/clarinet.mjs, `deployments`). Each issuer holds the
// deployer's balance, as in Clarinet's check, where a dependency may pay at deployment.
async function deploy() {
  const { generation } = state.verdict;
  const plan = state.plan;
  const started = performance.now();
  const simnet = state.sdk.simnet();
  await simnet.initEmptySession({ enabled: false, api_url: '', initial_height: null });
  simnet.deployer = DEPLOYER;
  simnet.setLocalAccounts(ACCOUNTS.map(([, a]) => a));
  for (const a of new Set([...ACCOUNTS.map(([, a]) => a), ...plan.deployments.map(d => d.issuer)])) simnet.mintSTX(a, BALANCE);
  const failures = [];
  const refusal = e => String(e?.message ?? e).replace(/^Contract deployment runtime error: /, '');
  for (const t of plan.traits) {
    const [issuer, name] = t.id.split('.');
    try { simnet.deployContract(name, t.source, { clarityVersion: t.version }, issuer); }
    catch (e) { failures.push({ contract: t.id, message: refusal(e) }); }
  }
  let epoch = '2.05';
  const rank = e => EPOCHS.indexOf(e);
  for (const d of plan.deployments) {
    if (rank(d.epoch) > rank(epoch)) simnet.setEpoch(epoch = d.epoch);
    try { simnet.deployContract(d.name, d.source, { clarityVersion: d.version }, d.issuer); }
    catch (e) { failures.push({ contract: d.issuer === DEPLOYER ? d.name : d.id, message: refusal(e) }); }
  }
  if (generation !== state.generation || state.verdict?.generation !== generation) return;
  state.timings.deploy = performance.now() - started;
  state.verdict.failures = failures;
  state.simnet = failures.length ? null : simnet;
  // The calls made on the contracts deployed before, which *Replay* makes again.
  if (state.steps.length) state.offer = state.steps;
  state.steps = [];
  state.log = [];
}

// ---------------------------------------------------------------- the run panel
// The run panel (v0.16, step 16c) calls any function of the contracts deployed, in Lucid: a field
// per parameter, its literal compiled by the compiler as a constant of its type (`100` for a
// uint), the results and the events written as Lucid writes them, the names as the source does.
// The switch Lucid · Clarity writes all of it in Clarity instead, as Clarinet's console reads,
// and is kept in this browser. The compiler gives the functions, their names in both languages
// and their types (`functions` of `build`), converts and writes each value (`value`); the page
// keeps what was typed, in the language it was typed in. A call is sent by an account of the
// devnet, or by an address that deploys a contract of the project (`senders`). Each call says what
// it cost, and what it changed in the balances of the accounts; an `err` that the catalogue of the
// contract holds, by the name of its constant and the summary of its doc (`errors` of `build`, step
// 21e). *Advance* mines empty blocks; after a change of the project, *Replay* makes the calls made
// so far again, on the contracts deployed anew; *Reset chain* deploys them anew with nothing to
// replay.
const LANGUAGE = 'lucid-playground:run-language';
const switcher = $('[data-lang-switch]');
state.lang = (() => {
  try { return localStorage.getItem(LANGUAGE) === 'clarity' ? 'clarity' : 'lucid'; } catch { return 'lucid'; }
})();
// `steps`: the calls and advances made on the simnet of the panel, `log` what each gave; `offer`,
// those made before the project changed, which *Replay* makes again.
Object.assign(state, { steps: [], log: [], offer: null });
const said = pair => pair?.[state.lang] ?? '';
const convert = input => lucidc.value({ deployer: DEPLOYER, ...input });
const nameOf = address => ACCOUNTS.find(([, a]) => a === address)?.[0];
// The senders of a call: the accounts, then each other address that deploys a contract of the
// plan, by its address shortened, `SP3K8…KBR9`, which the simnet funds (`deploy`): a contract at
// the id of a deployed one has that address as `tx-sender` at its deployment, and a function that
// only its deployer may call is called from it.
const senders = () => [...ACCOUNTS, ...[...new Set((state.plan?.deployments ?? []).map(d => d.issuer))].filter(a => !nameOf(a)).map(a => [shortAddress(a), a])];
const senderName = address => nameOf(address) ?? senders().find(([, a]) => a === address)?.[0] ?? address;
// A principal as the panel names it: an account by its name, a contract as each language writes it.
const holder = principal => nameOf(principal) ?? said(convert({ value: { type: principal.includes('.') ? 'contract' : 'address', value: principal } }));
function paintSwitch() {
  for (const b of switcher.querySelectorAll('[data-lang]')) b.setAttribute('aria-pressed', String(b.dataset.lang === state.lang));
}
paintSwitch();
switcher.addEventListener('click', e => {
  const b = e.target.closest('[data-lang]');
  if (!b || b.dataset.lang === state.lang) return;
  state.lang = b.dataset.lang;
  try { localStorage.setItem(LANGUAGE, state.lang); } catch { /* the choice for this page only */ }
  paintSwitch();
  paintRun();
});

// What the panel calls: the contracts of the project, by their name, then its Clarity
// dependencies, a deployed contract by its id; each with its id in the simnet and its functions,
// and a contract with the catalogue of its errors (step 21e).
function runnable() {
  const dependencies = state.out.dependencies ?? [];
  // A contract written in Lucid named by an id is deployed there (v0.17, step 17j).
  return [...state.out.contracts.map(c => ({ value: c.name, id: c.name.includes('.') ? c.name : `${DEPLOYER}.${c.name}`, functions: c.functions, errors: c.errors ?? [] })),
    ...(state.plan?.deployments ?? []).filter(d => !d.lucid).map(d => {
      const value = d.issuer === DEPLOYER ? d.name : d.id;
      return { value, id: d.id, functions: dependencies.find(x => x.name === value)?.functions ?? [] };
    })];
}
// The contract of the panel: the one chosen, or the contract or the dependency in the editor (a
// contract fetched is shown there), or the first; and its function.
// The function shown of each contract is kept, so that a conversion, which deploys the contract
// again, keeps it while the contract still has it (step 17k).
function chosen() {
  const contracts = runnable();
  const entry = lists().get(state.active);
  const target = contracts.find(c => c.value === state.run?.contract)
    ?? contracts.find(c => entry && c.value === entry.name) ?? contracts[0];
  const wanted = state.run?.contract === target?.value && state.run?.fn ? state.run.fn : state.run?.shown?.[target?.value];
  const fn = target?.functions.find(f => f.clarity === wanted) ?? target?.functions[0];
  if (target && fn) {
    state.run ??= {};
    (state.run.shown ??= {})[target.value] = fn.clarity;
  }
  return { contracts, target, fn };
}
// What the fields of a function hold, as the visitor typed them (`{lang, text}`), by contract and
// function; a value to start from where nothing was typed: wallet_1 for a principal, a contract of
// the project for a trait, the compiler's sample otherwise.
const typedKey = (target, fn) => `${target.value}.${fn.clarity}`;
function typedArgs(target, fn) {
  state.run ??= {};
  const args = (state.run.args ??= {})[typedKey(target, fn)] ??= [];
  fn.args.forEach((arg, i) => {
    if (args[i]) return;
    const abi = arg.type.abi;
    if (abi === 'principal') args[i] = { lang: 'clarity', text: `'${ACCOUNTS[1][1]}` };
    else if (abi === 'trait_reference' && state.out.contracts.length) args[i] = { lang: 'clarity', text: `'${runnable()[0].id}` };
    else args[i] = { lang: 'lucid', text: convert({ sample: abi }).lucid ?? '' };
  });
  return args;
}
// A field's text in the language of the panel: converted from the language it was typed in when it
// can be, as typed otherwise.
function shown(arg, typed) {
  if (typed.lang === state.lang) return typed.text;
  const out = convert({ [typed.lang]: typed.text, type: arg.type.abi });
  return out.error ? typed.text : out[state.lang];
}
// A value typed, read against the type of its parameter: the compiler's reading, then the SDK's,
// which refuses an address whose checksum is wrong.
function readArg(arg, typed) {
  const out = convert({ [typed.lang]: typed.text, type: arg.type.abi });
  if (out.error) return out;
  try { state.sdk.Cl.serialize(out.value); } catch (e) { return { error: `not a principal of Stacks: ${String(e?.message ?? e)}` }; }
  return out;
}
const widget = abi => (abi === 'bool' ? 'bool' : abi === 'principal' || abi === 'trait_reference' ? 'principal' : 'text');

function callHtml() {
  const { contracts, target, fn } = chosen();
  const typed = fn ? typedArgs(target, fn) : [];
  const fnName = f => (state.lang === 'lucid' ? f.name : f.clarity);
  const access = f => (f.access === 'public' ? 'public' : state.lang === 'lucid' ? 'readonly' : 'read-only');
  const principals = [...ACCOUNTS.map(([name, address]) => [`'${address}`, name]),
    ...contracts.map(c => {
      const out = convert({ value: { type: 'contract', value: c.id } });
      return [said(out), `contract ${c.value}`];
    })];
  const field = (arg, i) => {
    const id = `pg-arg-${i}`;
    const text = shown(arg, typed[i]);
    const kind = widget(arg.type.abi);
    const label = `<label class="pg-arg__label" for="${id}"><span class="pg-arg__name">${esc(state.lang === 'lucid' ? arg.name : arg.clarity)}</span> <code class="pg-arg__type">${esc(said(arg.type))}</code></label>`;
    const input = kind === 'bool'
      ? `<input type="checkbox" class="pg-arg__check" id="${id}" data-arg="${i}"${text === 'true' ? ' checked' : ''} aria-describedby="${id}-error">`
      : `<input class="pg-input-arg" id="${id}" data-arg="${i}" value="${esc(text)}" spellcheck="false" autocapitalize="off" autocomplete="off"${kind === 'principal' ? ' list="pg-principals"' : ''} aria-describedby="${id}-note ${id}-error">`;
    const who = kind === 'principal' ? nameOf(text.replace(/^'/, '')) ?? '' : '';
    return `<div class="pg-arg">${label}<div class="pg-arg__field">${input}${kind === 'principal' ? `<span class="pg-arg__who" id="${id}-note">${esc(who)}</span>` : ''}</div><p class="pg-arg__error" id="${id}-error" role="alert" hidden></p></div>`;
  };
  return `<form class="pg-call" id="pg-call" data-call novalidate>
      <div class="pg-call__pick">
        ${contracts.length > 1 ? `<label class="pg-field"><span>Contract</span><select data-contract title="${esc(target.id)}">${contracts.map(c => `<option value="${esc(c.value)}"${c === target ? ' selected' : ''}>${esc(contracts.filter(o => short(o.value) === short(c.value)).length > 1 ? c.value : short(c.value))}</option>`).join('')}</select></label>` : ''}
        <label class="pg-field"><span>Function of ${esc(short(target.value))}</span><select data-fn${fn ? '' : ' disabled'}>${target.functions.map(f => `<option value="${esc(f.clarity)}"${f === fn ? ' selected' : ''}>${esc(fnName(f))} · ${access(f)}</option>`).join('') || '<option>none</option>'}</select></label>
        <label class="pg-field"><span>Sender</span><select data-sender>${senders().map(([n, a]) => `<option value="${a}"${(state.run?.sender ?? DEPLOYER) === a ? ' selected' : ''}>${esc(n)}</option>`).join('')}</select></label>
      </div>
      ${fn ? `<p class="pg-call__returns">Returns <code>${esc(said(fn.result))}</code></p>` : '<p class="pg-call__returns">No public or read-only function.</p>'}
      ${fn?.args.length ? `<div class="pg-args">${fn.args.map(field).join('')}</div>` : ''}
      <datalist id="pg-principals">${principals.map(([value, label]) => `<option value="${esc(value)}">${esc(label)}</option>`).join('')}</datalist>
    </form>`;
}
// *Call*, beside the heights of the chain and *Advance N blocks*.
function goHtml() {
  const { fn } = chosen();
  const name = fn && (state.lang === 'lucid' ? fn.name : fn.clarity);
  return `<button class="pg-btn pg-btn--primary" type="submit" form="pg-call" data-go${fn ? '' : ' disabled'}>Call${fn ? ` <code>${esc(name)}</code>` : ''}</button>
    <form class="pg-chain" data-advance novalidate>${chainHtml()}</form>`;
}
// The heights of the chain, and *Advance N blocks*.
function chainHtml() {
  const s = state.simnet;
  return `<span class="pg-chain__height" data-height>Block <b>${s.stacksBlockHeight.toLocaleString('en')}</b> · Bitcoin block ${s.burnBlockHeight.toLocaleString('en')}</span>
    <span class="pg-chain__advance"><button class="pg-btn pg-btn--small" type="submit">Advance</button>
    <label><input class="pg-input-arg pg-chain__count" type="number" min="1" max="1000" step="1" value="${state.run?.blocks ?? 1}" data-blocks aria-describedby="pg-blocks-error"> blocks</label></span>
    <p class="pg-arg__error" id="pg-blocks-error" role="alert" hidden></p>`;
}
// The accounts and the balances of the simnet: STX in micro-STX, and each token.
function holdings() {
  const out = new Map();
  for (const [asset, owners] of state.simnet.getAssetsMap()) {
    for (const [owner, amount] of owners) out.set(`${asset} ${owner}`, { asset, owner, amount: BigInt(amount) });
  }
  return out;
}
// An asset as the panel names it: `STX` in micro-STX, a token by its name in each language
// (`.contract.token` in the simnet).
function assetName(asset) {
  if (asset === 'STX') return 'µSTX';
  return said(convert({ name: asset.slice(asset.lastIndexOf('.') + 1) }));
}
function accountsHtml() {
  const held = [...holdings().values()];
  const assets = [...new Set(held.map(h => h.asset))].sort((a, b) => (a === 'STX' ? -1 : b === 'STX' ? 1 : a < b ? -1 : 1));
  const owners = [...ACCOUNTS.map(([, a]) => a), ...new Set(held.map(h => h.owner).filter(o => !nameOf(o)))];
  const amount = (owner, asset) => held.find(h => h.owner === owner && h.asset === asset)?.amount ?? 0n;
  return `<table class="pg-accounts__table"><thead><tr><th scope="col">Account</th>${assets.map(a => `<th scope="col">${esc(assetName(a))}</th>`).join('')}</tr></thead>
    <tbody>${owners.map(o => `<tr><th scope="row"><span class="pg-accounts__name">${esc(holder(o))}</span>${nameOf(o) ? ` <code class="pg-accounts__address">${esc(o)}</code>` : ''}</th>${assets.map(a => `<td>${amount(o, a).toLocaleString('en')}</td>`).join('')}</tr>`).join('')}</tbody></table>`;
}
function changes(before, after) {
  const out = [];
  for (const key of new Set([...before.keys(), ...after.keys()])) {
    const was = before.get(key), now = after.get(key);
    const delta = (now?.amount ?? 0n) - (was?.amount ?? 0n);
    if (delta) out.push({ asset: (now ?? was).asset, owner: (now ?? was).owner, delta });
  }
  return out;
}
function replayHtml() {
  const offer = state.offer;
  if (!offer?.length) return '';
  const calls = offer.filter(s => s.kind === 'call').length, advances = offer.length - calls;
  const what = [calls && counted(calls, 'call'), advances && counted(advances, 'advance')].filter(Boolean).join(' and ');
  return `<p>Deployed again after a change.</p>
    <button type="button" class="pg-btn pg-btn--small" data-replay>Replay ${what}</button>`;
}
const cost = c => c && `runtime ${c.total.runtime.toLocaleString('en')} · ${counted(c.total.readCount, 'read')}, ${c.total.readLength.toLocaleString('en')} B · ${counted(c.total.writeCount, 'write')}, ${c.total.writeLength.toLocaleString('en')} B`;
const costTitle = c => c && `Of the limits of a block: runtime ${c.total.runtime.toLocaleString('en')} of ${c.limit.runtime.toLocaleString('en')}, reads ${c.total.readCount} of ${c.limit.readCount.toLocaleString('en')} (${c.total.readLength.toLocaleString('en')} of ${c.limit.readLength.toLocaleString('en')} bytes), writes ${c.total.writeCount} of ${c.limit.writeCount.toLocaleString('en')} (${c.total.writeLength.toLocaleString('en')} of ${c.limit.writeLength.toLocaleString('en')} bytes)`;
function logEntry(e) {
  if (e.kind === 'advance') {
    return `<li class="pg-log__advance"><span>Advanced ${counted(e.blocks, 'block')}: block ${e.height.toLocaleString('en')}, Bitcoin block ${e.burn.toLocaleString('en')}</span></li>`;
  }
  const change = c => `<li>${esc(holder(c.owner))} <b>${c.delta > 0n ? '+' : '−'}${(c.delta < 0n ? -c.delta : c.delta).toLocaleString('en')}</b> ${esc(assetName(c.asset))}</li>`;
  return `<li class="${e.ok ? 'is-ok' : 'is-error'}">
    <code class="pg-log__call">${esc(said(e.call))}</code>
    <span class="pg-log__by" title="${esc(e.contract)}">${e.ok ? '' : '<span class="pg-sr">Error, </span>'}${esc(short(e.contract))}, by ${esc(e.by)}${e.took !== undefined ? ` · ${ms(e.took)}` : ''}</span>
    <p class="pg-log__out"><code class="pg-log__result">${esc(e.result ? said(e.result) : e.error)}</code>${(e.named ?? []).map(namedHtml).join('')}</p>
    ${e.costs ? `<span class="pg-log__cost" title="${esc(costTitle(e.costs))}">${esc(cost(e.costs))}</span>` : ''}
    ${e.events?.length ? `<ul class="pg-events" aria-label="Events">${e.events.map(ev => `<li><code>${esc(said(ev))}</code></li>`).join('')}</ul>` : ''}
    ${e.changes?.length ? `<ul class="pg-changes" aria-label="Balances changed">${e.changes.map(change).join('')}</ul>` : ''}</li>`;
}
function paintLog() {
  runBox.querySelector('[data-log]').innerHTML = state.log.map(logEntry).reverse().join('');
  const bar = runBox.querySelector('[data-replay-bar]');
  bar.innerHTML = replayHtml();
  bar.hidden = !bar.innerHTML;
  runBox.querySelector('[data-height]').outerHTML = chainHtml().match(/^<span[^]*?<\/span>/)[0];
  resetChainButton.disabled = !state.steps.length;
  const accounts = runBox.querySelector('[data-accounts-table]');
  accounts.innerHTML = accountsHtml();
}

function paintRun() {
  // *Reset chain*, in the head of the panel, while a simnet is there.
  resetChainButton.hidden = true;
  // The table of the accounts stays as the visitor left it, open or closed.
  const accounts = runBox.querySelector('[data-accounts]');
  if (accounts) state.run = { ...state.run, accounts: accounts.open };
  const v = state.verdict?.generation === state.generation ? state.verdict : null;
  const check = `Clarinet's check (${esc(runBox.dataset.checkGzip)})`;
  const sdk = `its SDK (${esc(runBox.dataset.sdkGzip)})`;
  if (state.checkStatus !== 'ready') {
    runBox.innerHTML = {
      'save-data': `<p>Your browser asks to save data: Clarinet does not load by itself.</p>
        <button type="button" class="pg-btn pg-btn--primary" data-load>Load Clarinet (${esc(runBox.dataset.clarinetGzip)})</button>`,
      failed: `<p class="pg-warn">Clarinet could not be loaded: ${esc(state.checkError ?? '')}.</p>
        <button type="button" class="pg-btn" data-load>Retry</button>`,
    }[state.checkStatus] ?? `<p class="pg-loading">Loading ${check}, then ${sdk}…</p>`;
    return;
  }
  if (!v) {
    runBox.innerHTML = `<p>${state.out?.contracts.length ? 'Validating…' : 'Nothing to run: lucidc refused the project.'}</p>`;
    return;
  }
  if (v.refused) {
    runBox.innerHTML = v.failure ? `<p class="pg-warn">Clarinet's check failed on this project: ${esc(v.failure)}</p>`
      : '<p>Clarinet refused the project: see <button type="button" class="pg-link" data-show-problems>Problems</button>.</p>';
    return;
  }
  if (!state.out.contracts.length) {
    runBox.innerHTML = '<p>Nothing to run: lucidc refused the project.</p>';
    return;
  }
  if (state.sdkStatus !== 'ready') {
    runBox.innerHTML = state.sdkStatus === 'failed'
      ? `<p class="pg-warn">The SDK that runs the project could not be loaded: ${esc(state.sdkError ?? '')}.</p>
        <button type="button" class="pg-btn" data-load>Retry</button>`
      : `<p class="pg-loading">Loading ${sdk}, which runs the project…</p>`;
    return;
  }
  if (!state.simnet) {
    runBox.innerHTML = v.failures?.length ? `<p class="pg-warn">The SDK could not deploy ${esc(v.failures[0].contract)}: ${esc(v.failures[0].message)}</p>`
      : '<p>Deploying…</p>';
    return;
  }
  const focused = document.activeElement?.closest?.('[data-run]') ? document.activeElement.dataset : null;
  runBox.innerHTML = `<div class="pg-replay" data-replay-bar hidden></div>
    ${callHtml()}
    <div class="pg-go">${goHtml()}</div>
    <details class="pg-accounts"${state.run?.accounts ? ' open' : ''} data-accounts><summary>Accounts and balances</summary><div class="pg-accounts__scroll" data-accounts-table></div></details>
    <ol class="pg-log" data-log aria-label="Calls, the last first"></ol>
    <p class="pg-sr" aria-live="polite" data-said></p>`;
  resetChainButton.hidden = false;
  paintLog();
  // A change of the panel keeps the control that had the focus.
  const again = focused && Object.entries(focused).find(([k]) => ['contract', 'fn', 'sender', 'arg', 'blocks', 'replay', 'go'].includes(k));
  if (again) runBox.querySelector(`[data-${again[0]}${again[1] ? `="${CSS.escape(again[1])}"` : ''}]`)?.focus();
}
runBox.addEventListener('click', e => {
  if (e.target.closest('[data-load]')) loadClarinet();
  if (e.target.closest('[data-replay]')) replay();
  if (e.target.closest('[data-show-problems]')) showBottom('problems', true);
});
resetChainButton.addEventListener('click', () => resetChain());
runBox.addEventListener('change', e => {
  const t = e.target;
  if (t.matches('[data-contract]')) { state.run = { ...state.run, contract: t.value, fn: null }; paintRun(); }
  if (t.matches('[data-fn]')) { state.run = { ...state.run, contract: chosen().target.value, fn: t.value }; paintRun(); }
  if (t.matches('[data-sender]')) state.run = { ...state.run, sender: t.value };
  if (t.matches('[data-arg][type="checkbox"]')) keepArg(t, t.checked ? 'true' : 'false');
});
runBox.addEventListener('input', e => {
  const t = e.target;
  if (t.matches('[data-arg]:not([type="checkbox"])')) keepArg(t, t.value);
  if (t.matches('[data-blocks]')) state.run = { ...state.run, blocks: t.value };
});
// What a field holds, as typed, in the language of the panel; its refusal cleared.
function keepArg(input, text) {
  const { target, fn } = chosen();
  typedArgs(target, fn)[Number(input.dataset.arg)] = { lang: state.lang, text };
  fieldError(input, null);
  const who = runBox.querySelector(`#${input.id}-note`);
  if (who) who.textContent = nameOf(text.trim().replace(/^'/, '')) ?? '';
}
// A refusal under its field.
function fieldError(input, problem) {
  const error = runBox.querySelector(`#${input.id}-error`);
  if (!problem) {
    input.removeAttribute('aria-invalid');
    if (error) error.hidden = true;
    return;
  }
  input.setAttribute('aria-invalid', 'true');
  error.textContent = problem;
  error.hidden = false;
}
runBox.addEventListener('submit', e => {
  e.preventDefault();
  if (e.target.matches('[data-advance]')) {
    const field = e.target.querySelector('[data-blocks]');
    const blocks = Number(field.value);
    if (!Number.isInteger(blocks) || blocks < 1 || blocks > 1000) { fieldError(field, 'A number of blocks from 1 to 1,000.'); field.focus(); return; }
    fieldError(field, null);
    state.offer = null;
    perform({ kind: 'advance', blocks });
    return;
  }
  const { target, fn } = chosen();
  if (!fn) return;
  const typed = typedArgs(target, fn);
  const form = e.target;
  let first = null;
  fn.args.forEach((arg, i) => {
    const out = readArg(arg, typed[i]);
    const input = form.querySelector(`[data-arg="${i}"]`);
    fieldError(input, out.error);
    if (out.error && !first) first = { input, at: out.at };
  });
  // The first field refused has the focus, the range refused selected, or its text.
  if (first) {
    const { input, at } = first;
    input.focus();
    if (input.type !== 'checkbox') {
      const [from, to] = at ? at.map(c => charToUnit(input.value, c + 1)) : [0, input.value.length];
      input.setSelectionRange(from, to);
    }
    return;
  }
  state.offer = null;
  const sender = form.querySelector('[data-sender]').value;
  state.run = { ...state.run, contract: target.value, fn: fn.clarity, sender };
  perform({ kind: 'call', contract: target.value, fn: fn.clarity, args: typed.map(t => ({ ...t })), sender });
});
// A step made on the simnet, and what it gave, logged; the heights and the balances shown again.
function perform(step) {
  const simnet = state.simnet;
  let entry;
  if (step.kind === 'advance') {
    simnet.mineEmptyBlocks(step.blocks);
    entry = { kind: 'advance', blocks: step.blocks, height: simnet.stacksBlockHeight, burn: simnet.burnBlockHeight };
  } else entry = called(step);
  state.steps.push(step);
  state.log.push(entry);
  paintLog();
  const result = entry.kind === 'advance' ? `Advanced ${counted(entry.blocks, 'block')}`
    : `${said(entry.call)}: ${[entry.result ? said(entry.result) : entry.error, ...(entry.named ?? []).map(namedSaid)].join(', ')}`;
  runBox.querySelector('[data-said]').textContent = result;
  // The panel is short: what the call gave comes into view.
  runBox.querySelector('[data-log] > li')?.scrollIntoView({ block: 'nearest' });
  return entry;
}
// A call of the simnet, its arguments read again against the function as the project now has it.
function called(step) {
  const simnet = state.simnet;
  const target = runnable().find(c => c.value === step.contract);
  const fn = target?.functions.find(f => f.clarity === step.fn);
  const entry = { kind: 'call', contract: step.contract, by: senderName(step.sender), ok: false };
  if (!fn) {
    entry.call = { lucid: step.fn, clarity: step.fn };
    entry.error = `${step.contract} has no public or read-only function ${step.fn} now.`;
    return entry;
  }
  const values = fn.args.map((arg, i) => (step.args[i] ? readArg(arg, step.args[i]) : { error: 'no value' }));
  entry.call = {
    lucid: `${fn.name}(${values.map((v, i) => v.lucid ?? step.args[i]?.text ?? '').join(', ')})`,
    clarity: `(${[fn.clarity, ...values.map((v, i) => v.clarity ?? step.args[i]?.text ?? '')].join(' ')})`,
  };
  const wrong = values.findIndex(v => v.error);
  if (wrong >= 0 || step.args.length !== fn.args.length) {
    entry.error = wrong >= 0 ? `${fn.args[wrong].name}: ${values[wrong].error}` : `${fn.name} takes ${counted(fn.args.length, 'argument')} now.`;
    return entry;
  }
  const before = holdings();
  try {
    const started = performance.now();
    const args = values.map(v => v.value);
    const r = fn.access === 'public' ? simnet.callPublicFn(target.id, fn.clarity, args, step.sender) : simnet.callReadOnlyFn(target.id, fn.clarity, args, step.sender);
    entry.took = performance.now() - started;
    entry.ok = r.result?.type !== 'err';
    entry.result = convert({ value: r.result, type: fn.result.abi });
    if (!entry.ok) entry.named = namedErrors(target, entry.result.clarity);
    entry.events = (r.events ?? []).map(ev => {
      const out = convert({ event: ev });
      if (out.lucid) return out;
      const text = `${ev.event} ${JSON.stringify(Object.fromEntries(Object.entries(ev.data).filter(([k]) => k !== 'raw_value')), (_, v) => (typeof v === 'bigint' ? v.toString() : v))}`;
      return { lucid: text, clarity: text };
    });
    entry.costs = r.costs;
  } catch (e) {
    entry.error = String(e?.message ?? e);
  }
  entry.changes = changes(before, holdings());
  return entry;
}
// The error constants of the contract called whose value is the `err` that a call returned, as
// its catalogue gives them (step 21e): each by its name in both languages, an error code as
// `err(C)`, with the summary of its doc. Its Clarity and the catalogue's, compared as one line;
// an error of another contract or of a native operation names none.
const oneLine = text => String(text ?? '').replace(/\s+/g, ' ').trim();
function namedErrors(target, clarity) {
  return (target.errors ?? []).filter(e => oneLine(e.value.clarity) === oneLine(clarity)).map(e => ({
    name: e.code ? { lucid: `err(${e.name})`, clarity: `(err ${e.clarity})` } : { lucid: e.name, clarity: e.clarity },
    summary: e.summary,
  }));
}
// An error named beside the result of a call, and as a screen reader is told it.
const namedHtml = n => `<span class="pg-log__named"><span class="pg-log__dot"> · </span><code>${esc(said(n.name))}</code>${n.summary ? ` — ${inline(n.summary)}` : ''}</span>`;
const namedSaid = n => `${said(n.name)}${n.summary ? `: ${bare(n.summary)}` : ''}`;
// The calls made before the project changed, made again on the contracts deployed anew.
function replay() {
  const steps = state.offer ?? [];
  state.offer = null;
  for (const step of steps) perform(step);
  runBox.querySelector('[data-go]')?.focus();
}
// *Reset chain*, in the head of the panel beside the switch, as a console's *Clear*: a new
// simnet, the project deployed in it again as after a change, with the balances of the devnet; the
// calls and the advances made are forgotten, and none is offered to replay. Replay offers, after
// the next change, the calls made since. It waits for a call or an advance, and the focus goes to
// *Call* once it is done.
async function resetChain({ focus = true } = {}) {
  if (!state.simnet || state.verdict?.generation !== state.generation) return;
  resetChainButton.disabled = true;
  Object.assign(state, { steps: [], offer: null });
  await deploy();
  paintRun();
  if (!state.simnet) return;
  runBox.querySelector('[data-said]').textContent = `Chain reset: the project deployed again in a new simnet, at block ${state.simnet.stacksBlockHeight}.`;
  if (focus) runBox.querySelector('[data-go]:not(:disabled), [data-blocks]')?.focus();
}

// ---------------------------------------------------------------- projects, link, reset, download
// `project`: the visitor's project that the files are, `{id, name}`, or none for an example. Each
// project keeps the calls and the advances of its run panel for the life of the page, offered to
// replay when it opens again (step 17l, D2). `keep`: the files of the page before, whose caret and
// scroll stay where their text is the same (a change adopted from another tab, D6).
const runs = new Map();
function open(example, { changes = null, active = null, origin = 'example', project = null, converted = null, keep = null } = {}) {
  closeForms();
  cancelConvert();
  state.refusal = null;
  const place = project?.id ?? example.key;
  if (place !== state.place) {
    if (state.place !== undefined) runs.set(state.place, { steps: state.steps.length ? state.steps : state.offer ?? [], run: state.run });
    const kept = runs.get(place);
    Object.assign(state, { steps: kept?.steps ?? [], log: [], offer: null, run: kept?.run ?? null });
  }
  state.place = place;
  state.example = example;
  state.project = project;
  state.origin = origin;
  state.converted = { ...converted };
  state.notes = null;
  // What the page said of the last one: its message, its link, a write refused (step 17k).
  Object.assign(state, { message: null, link: null, unsaved: null });
  state.tab = null;
  state.shown = [];
  const files = { ...example.files };
  for (const [path, text] of Object.entries(changes ?? {})) {
    if (text === null) delete files[path];
    else files[path] = text;
  }
  const at = path => (keep?.get(path)?.text === files[path] ? keep.get(path) : { start: 0, end: 0, scroll: 0, left: 0 });
  state.files = new Map(Object.entries(files).map(([path, text]) => [path, { ...at(path), text }]));
  if (!state.files.size) state.files.set('lucid.json', { text: example.files['lucid.json'], start: 0, end: 0, scroll: 0, left: 0 });
  paintTitle();
  paintSelect();
  paintAbout();
  state.active = null;
  show([active, example.open, ...ordered(state.files.keys())].find(p => state.files.has(p)));
  invalidate();
  compile();
  paintStatus();
}
// The title of the page, the project's name or the example's (step 17l, D5).
// What the project is, under Files: its example's text; once *Convert all to Lucid* took the
// original out, the dependencies converted with it (steps 17m, 17n).
function paintAbout() {
  const example = state.example;
  const what = state.project?.convert?.deps ? example.what.replace('the original beside it', 'with its dependencies') : example.what;
  $('[data-about]').innerHTML = about({ ...example, what });
  $('[data-about]').title = what.replace(/`/g, '').replace(/\[([^\]]+)\]\([^)]+\)/g, '$1');
}
const paintTitle = () => { document.title = `${away ? 'From a Clarity contract' : state.project?.name ?? state.example.label} · Playground | Lucid`; };
// An example, its draft if it has one.
function openExample(example, active = null, keep = null) {
  const draft = readDraft(example);
  open(example, draft ? { changes: draft.edits, active: active ?? draft.active, origin: 'draft', converted: draft.converted, keep } : { active, keep });
}
// The page as the address asks: a project of this browser; a link that carries changes, or a
// project's, as a project, this browser's that holds them or a new one, unless they are the draft
// of its example; a project to start, as a new project; `#deployed=…`, the form of *From a Clarity
// contract…* on *Call it from Lucid*, over the first example; `#convert=…`, the project of this
// browser that this conversion made, as it made it, or the conversion again (step 17l); an example,
// its draft if it has one.
// `own`: the address is the one that the page wrote last (`ADDRESS`), whose example's draft is
// newer than it.
async function openAddress(own = false) {
  const link = await fromHash();
  if (link.project && openProject(link.project, link.active)) return;
  const first = data.examples.find(e => e.key === FIRST) ?? data.examples[0];
  if (link.convert) {
    const { id, deps, version } = link.convert;
    const mine = projects().find(p => p.convert?.id === id && Boolean(p.convert.deps) === deps && p.convert.hash === changesHash(p.edits));
    if (mine && openProject(mine.id, link.active)) return;
    // Its progress in the form of *From a Clarity contract…*, not over the first example (step 17m).
    openExample(first);
    openFromContract({ text: id, linked: true });
    convertContract({ id }, { form: true, deps, version });
    return;
  }
  if (link.asked !== undefined) {
    openExample(first);
    openFromContract({ text: link.asked, call: true });
    return;
  }
  const start = link.example.kind === 'start';
  if (link.changes || link.project || start) {
    const draft = !link.project && !start && readDraft(link.example);
    if (draft && (own || same(draft.edits, link.changes))) { open(link.example, { changes: draft.edits, active: link.active ?? draft.active, origin: 'draft', converted: draft.converted }); return; }
    if (link.project && !link.holds) {
      // A project of another browser whose changes were too long for its link.
      openExample(first);
      say(`The project of this link, ${link.name ?? 'without a name'}, is not in this browser, and its link holds no files.`, { tone: 'warn' });
      return;
    }
    const name = link.name ?? link.example.label;
    const changes = link.changes ?? {};
    const mine = projects().find(p => p.name === name && p.base === link.example.key && same(p.edits, changes));
    if (mine) openProject(mine.id, link.active ?? mine.active);
    else createProject(link.example, name, { changes, active: link.active });
    return;
  }
  openExample(link.example, link.active);
}
// *New project*: an empty project, made at once; *From a Clarity contract…*, its form in place of
// the project shown, which makes a project once it has converted or fetched the contract. A project
// opens as it is, whatever it started from: the form of *New project* opens on that command only
// (step 17k).
select.addEventListener('change', () => {
  const value = select.value;
  if (value === FROM_CONTRACT) { openFromContract(); return; }
  if (value.startsWith('project=')) openProject(value.slice('project='.length));
  else if (value.startsWith('new=')) {
    const start = data.news.find(n => n.key === value);
    createProject(data.examples.find(e => e.key === start.base), start.name);
  } else openExample(data.examples.find(e => e.key === value));
  writeHash(true);
});
resetButton.addEventListener('click', () => {
  const kept = snapshot();
  store(draftKey(state.example), null);
  open(state.example);
  say('Reset to the example.', { undo: kept });
  writeHash(true);
  statusBox.querySelector('[data-undo]')?.focus();
});
// *Save as project*: the example as it stands, its changes included, copied into a new project of
// the visitor, named after it; the example keeps its draft.
saveButton.addEventListener('click', () => {
  const example = state.example;
  createProject(example, example.label, { changes: edits(), active: state.active });
  say(`Saved as your project ${state.project.name}; the example keeps its draft.`);
  input.focus();
});
// *Rename* and *Delete* a project of the visitor; a deletion undone.
// The name of a project, in place of the select while it is written.
const projectPick = $('[data-project-pick]');
const projectError = $('[data-project-error]');
renameProjectButton.addEventListener('click', () => {
  projectForm.hidden = false;
  projectPick.hidden = true;
  renameProjectButton.hidden = deleteProjectButton.hidden = true;
  const field = projectForm.querySelector('input');
  field.value = state.project.name;
  field.removeAttribute('aria-invalid');
  projectError.textContent = '';
  field.focus();
  field.select();
});
function closeProjectForm(restore = false) {
  projectForm.hidden = true;
  projectPick.hidden = false;
  paintStatus();
  if (restore) renameProjectButton.focus();
}
projectForm.addEventListener('submit', e => {
  e.preventDefault();
  const field = projectForm.querySelector('input');
  const name = field.value.trim().replace(/\s+/g, ' ');
  const taken = projects().some(p => p.id !== state.project.id && p.name.toLowerCase() === name.toLowerCase());
  const problem = !name ? 'Give it a name.' : name.length > 60 ? 'A name of 60 characters at most.' : taken ? `Another project of yours is named ${name}.` : null;
  if (problem) {
    field.setAttribute('aria-invalid', 'true');
    projectError.textContent = problem;
    say(problem, { tone: 'error' });
    field.focus();
    return;
  }
  const was = state.project.name;
  state.project = { ...state.project, name };
  saveDraft();
  closeProjectForm();
  paintSelect();
  paintTitle();
  writeHash(true);
  if (name !== was) say(`Renamed the project ${was} to ${name}.`);
  renameProjectButton.focus();
});
projectForm.querySelector('[data-form-cancel]').addEventListener('click', () => closeProjectForm(true));
projectForm.addEventListener('keydown', e => {
  if (e.key === 'Escape') { e.preventDefault(); closeProjectForm(true); }
});
deleteProjectButton.addEventListener('click', () => {
  const { id, name } = state.project;
  const key = PROJECT + id;
  const raw = readStored(key);
  store(key, null);
  openExample(data.examples.find(e => e.key === FIRST) ?? data.examples[0]);
  say(`Deleted the project ${name}.`, { undo: { run: () => { store(key, raw); openProject(id); writeHash(true); } } });
  writeHash(true);
  statusBox.querySelector('[data-undo]')?.focus();
});
copyButton.addEventListener('click', async e => {
  const b = e.currentTarget;
  const link = await linkFor();
  if (!link.fits) { state.link = link; say(linkText(link), { tone: 'warn' }); paintLink(); return; }
  try { await navigator.clipboard.writeText(location.href.split('#')[0] + link.hash); b.textContent = 'Link copied'; } catch { b.textContent = 'Copy failed'; }
  setTimeout(() => paintLink(), 1600);
});
// The project as it stands in the page, laid out as `lucidc new` writes it, in a folder named
// after the example or the project, pinned to the compiler of this page: `lucidc build` there
// gives the Clarity of the page, or refuses another version of lucidc.
function archive() {
  // A project converted: in a folder named after its contract, as `lucidc import` names it.
  const contract = state.example.converted && readManifest(textOf('lucid.json'))?.contracts?.[0]?.name;
  const slug = state.project?.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');
  const folder = typeof contract === 'string' && /^[\w-]+$/.test(contract) ? contract : slug || state.example.slug;
  const files = texts();
  if (files.has('lucid.json')) {
    const pinned = lucidc.edit({ manifest: files.get('lucid.json'), set: [['lucidc'], data.version] });
    if (pinned.manifest) files.set('lucid.json', pinned.manifest);
  }
  const entries = [...ordered(files.keys()).map(path => [path, files.get(path)]), ...Object.entries(state.example.extras)];
  return { name: `${folder}.zip`, bytes: zip(entries.map(([path, text]) => [`${folder}/${path}`, text])) };
}
downloadButton.addEventListener('click', () => {
  const { name, bytes } = archive();
  const url = URL.createObjectURL(new Blob([bytes], { type: 'application/zip' }));
  const a = Object.assign(document.createElement('a'), { href: url, download: name });
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
});
addEventListener('hashchange', async () => {
  const link = await fromHash();
  if ((link.project ?? null) === (state.project?.id ?? null) && link.example === state.example && same(link.changes ?? {}, edits()) && link.asked === undefined) return;
  await openAddress();
  writeHash(true);
});
// Another tab of this browser changed what this one shows (step 17k): the project or the draft
// taken as it is stored there, so that neither tab writes over the other's change; a project
// deleted there leaves this tab too, with *Undo*. The list of the projects follows. A change that
// this tab could not store stays.
addEventListener('storage', e => {
  if (!state.ready || e.storageArea !== localStorage) return;
  if (e.key === null || e.key.startsWith(PROJECT)) paintSelect();
  if (e.key !== storedKey() || state.unsaved) return;
  const p = state.project;
  if (p && e.newValue === null) {
    openExample(data.examples.find(x => x.key === FIRST) ?? data.examples[0]);
    say(`The project ${p.name} was deleted in another tab.`, { tone: 'warn', undo: { run: () => { store(e.key, e.oldValue); openProject(p.id); writeHash(true); } } });
  } else {
    // The caret and the scroll kept in each file whose text is the same (D6).
    const keep = state.files;
    Object.assign(keep.get(state.active) ?? {}, { start: input.selectionStart, end: input.selectionEnd, scroll: scroller.scrollTop, left: scroller.scrollLeft });
    if (p) openProject(p.id, state.active, keep);
    else openExample(state.example, state.active, keep);
    say(p ? `The project ${state.project.name} changed in another tab.` : `Your draft of ${state.example.label} changed in another tab.`);
  }
  writeHash(true);
});

// ---------------------------------------------------------------- the tools of an agent
// The tools that the playground's page gives an agent that reads WebMCP (step 22i), beside those
// of every page (../webmcp/site.js): read the project open, write or delete one of its files, call
// a function on its simnet, and (step 22k) open a project as the select or a link opens one, import
// a deployed contract as *From a Clarity contract…* and *Add dependency* do, or (step 23c)
// deployed contracts into the project as *Convert all to Lucid* does, reset or advance the chain
// as the run panel does; as their definitions say (src/tools.json, host `playground`,
// written at the build from the compiler's). Each acts as the visitor's own action does, on the
// project shown when it runs, and the page shows it: the editor on the file written, the run panel
// on the call, and the message line, which names what the agent did, marked as its own, with Undo
// after a write or a delete (the snapshot of an action, as Reset and Delete keep), and *Back to*
// the project shown before after it opens another. A call waits for the simnet, and gives up if
// the visitor opens another project meanwhile. A refusal says what to do instead; the page reads
// nothing outside the project, and asks the network for nothing but the contracts that an import
// fetches from Hiro's API, as the visitor's own import does.
let markLoaded;
const loaded = new Promise(done => (markLoaded = done));
const DIAGNOSTICS = 50;
const quoted = paths => paths.map(p => `\`${p}\``).join(', ');
// The problems of the last build, Clarinet's once it has validated it: the errors, then the
// warnings, the first 50.
function reported() {
  const all = problemsOf().filter(d => d.severity !== 'info');
  const errors = all.filter(d => d.severity === 'error'), warnings = all.filter(d => d.severity !== 'error');
  const listed = [...errors, ...warnings];
  return { ok: state.out.contracts.length > 0 && !errors.length, errors: errors.length, warnings: warnings.length, diagnostics: listed.slice(0, DIAGNOSTICS), omitted: Math.max(0, listed.length - DIAGNOSTICS) };
}
// Why the page cannot act on a project now, or null.
function occupied() {
  if (away) return 'the playground shows its form From a Clarity contract…, not a project: ask the user to finish or cancel it, then call again';
  if (fetching || converting) return 'the playground is fetching or converting a contract: wait for it to end, then call again';
  return null;
}
// A function as Lucid declares it.
const declaration = f => `${f.access === 'public' ? 'public' : 'readonly'} fn ${f.name}(${f.args.map(a => `${a.name}: ${a.type.lucid}`).join(', ')}): ${f.result.lucid}`;
function clarinetSaid() {
  const v = state.verdict?.generation === state.generation ? state.verdict : null;
  if (v) return v.refused ? 'refused' : 'validated';
  if (!state.out.contracts.length) return 'none';
  return state.checkStatus === 'save-data' || state.checkStatus === 'failed' ? 'not loaded' : 'pending';
}
function agentRead() {
  const dependencies = (state.out.dependencies ?? []).map(d => ({ name: d.name, functions: d.functions.map(declaration) }));
  return {
    project: state.project?.name ?? state.example.label,
    open: state.active,
    files: Object.fromEntries(texts()),
    contracts: [...state.out.contracts.map(c => ({ name: c.name, file: c.file, functions: c.functions.map(declaration) })), ...dependencies],
    ...reported(),
    clarinet: clarinetSaid(),
  };
}
// The row of a file that the agent wrote, lit for a moment.
function lit(path) {
  const row = fileList.querySelector(`[data-path="${CSS.escape(path)}"]`);
  if (!row) return;
  row.classList.remove('pg-file--agent');
  void row.offsetWidth;
  row.classList.add('pg-file--agent');
  row.addEventListener('animationend', () => row.classList.remove('pg-file--agent'), { once: true });
}
function agentWrite({ path, text }) {
  if (!allowed(path)) return { error: `\`${path}\` is not a path that the playground takes: write it from the folder of lucid.json, without \`./\` or \`..\`, for a .luc, .clar, .json or .md, as \`src/Token.luc\`` };
  if (text === null) return agentDelete(path);
  if (typeof text !== 'string') return { error: '`text` is the whole text of the file, a string, or null to delete it' };
  if (readOnly(path, lists())) return { error: `\`${path}\` is a contract fetched by its id, read-only in the playground: write a contract of the project beside it` };
  const kept = snapshot();
  const file = state.files.get(path);
  const created = !file;
  if (created) state.files.set(path, { text, start: 0, end: 0, scroll: 0, left: 0 });
  else file.text = text;
  // The editor on the file as written; the caret where the visitor left it, within the text.
  show(path);
  changed();
  invalidate();
  compile();
  say(`An agent ${created ? 'created' : 'wrote'} ${path}.`, { undo: kept, agent: true });
  lit(path);
  return { path, created, ...reported() };
}
// A file deleted as *Delete* deletes it, with the entries of lucid.json that name it.
function agentDelete(path) {
  if (path === 'lucid.json') return { error: 'lucid.json is the project itself and cannot be deleted: write it instead, or open another project with lucid_playground_open' };
  if (!state.files.has(path)) return { error: `the project has no \`${path}\`: its files are ${quoted(ordered(state.files.keys()))}` };
  remove(path, { agent: true });
  return { path, created: false, deleted: true, ...reported() };
}
// The projects that the playground opens for an agent: a template of `lucidc new` and an example
// of one contract, by their slug, as the select lists them.
const startable = kind => data.examples.filter(e => e.kind === kind).map(e => e.slug);
function agentOpen({ template, example, files, file, name }) {
  const given = Object.entries({ template, example, files }).filter(([, v]) => v !== undefined).map(([k]) => k);
  if (given.length > 1) return { error: `give one of \`template\`, \`example\` and \`files\`, not ${quoted(given)}; none opens a new empty project` };
  if (file !== undefined && files === undefined) return { error: '`file` goes with `files`: it names the one that the editor opens first' };
  if (name !== undefined && (template !== undefined || example !== undefined)) return { error: '`name` names a new project, empty or of `files`: a template or an example opens as itself, as the select opens it' };
  if (name !== undefined && (typeof name !== 'string' || !name.trim() || name.trim().length > 60)) return { error: '`name` is the name of the new project, 1 to 60 characters' };
  const from = placeNow();
  if (template !== undefined || example !== undefined) {
    const kind = template !== undefined ? 'template' : 'example';
    const slug = template ?? example;
    const found = data.examples.find(e => e.kind === kind && e.slug === slug);
    if (!found) return { error: `the playground has no ${kind} \`${slug}\`: give one of ${quoted(startable(kind))}` };
    openExample(found);
    writeHash(true);
    say(`An agent opened ${found.label}${state.origin === 'draft' ? ', with your draft' : ''}.`, { agent: true, undo: backTo(from) });
    return agentRead();
  }
  const empty = data.examples.find(e => e.key === 'example=empty');
  const changes = {};
  if (files !== undefined) {
    if (!files || typeof files !== 'object' || Array.isArray(files)) return { error: '`files` is an object of texts by path: `{"lucid.json": "…", "src/Token.luc": "…"}`' };
    const paths = Object.keys(files);
    const wrong = paths.find(p => !allowed(p));
    if (wrong !== undefined) return { error: `\`${wrong}\` is not a path that the playground takes: write it from the folder of lucid.json, without \`./\` or \`..\`, for a .luc, .clar, .json or .md, as \`src/Token.luc\`` };
    const textless = paths.find(p => typeof files[p] !== 'string');
    if (textless !== undefined) return { error: `\`files\` gives no text for \`${textless}\`: each value is the text of its file` };
    if (!('lucid.json' in files)) return { error: '`files` has no lucid.json: add one that lists the contracts, as `{"contracts": [{"name": "token", "source": "src/Token.luc"}]}`' };
    if (file !== undefined && !paths.includes(file)) return { error: `\`file\` is one of the paths of \`files\`: ${quoted(paths)}` };
    Object.assign(changes, files);
    for (const p of Object.keys(empty.files)) if (!(p in files)) changes[p] = null;
  }
  const start = data.news.find(n => n.base === empty.key);
  createProject(empty, name?.trim().replace(/\s+/g, ' ') ?? start.name, { changes, active: file ?? null });
  say(`An agent opened a new project, ${state.project.name}.`, { agent: true, undo: backTo(from) });
  return agentRead();
}
// What an agent is told of an import that did not happen: the page's reason, and what to do next.
function agentFailure({ error, kind }) {
  const reason = error.replace(/ Wait a minute, then fetch again\.$/, '').replace(/\.$/, '');
  if (kind === 'busy') return `${reason}: wait a minute, then call lucid_playground_import again`;
  if (kind === 'offline') return `${reason}: ask the user whether the browser is online, then call again`;
  if (kind === 'slow' || kind === 'http') return `${reason}: call again in a moment`;
  if (/is not deployed/.test(reason)) return `${reason}: check the contract's address and name, and its network, SP or SM on mainnet, ST or SN on testnet`;
  if (/is known to the compiler/.test(reason)) return `${reason}; lucid_docs_search finds how, or \`mode: "convert"\` converts it to Lucid`;
  if (/is already a dependency/.test(reason)) return `${reason}: lucid_playground_read lists it among the contracts`;
  if (/where its Lucid cannot stand: convert it to a new project$/.test(reason)) return `${reason}, with \`mode: "convert"\``;
  if (/is a contract of lucid\.json already, written in Lucid$/.test(reason)) return `${reason}: lucid_playground_read gives its source`;
  return reason;
}
const NOT_AN_ID = id => `\`${id}\` is not the id of a deployed contract: give \`SP….name\` or \`SM….name\` on mainnet, \`ST….name\` or \`SN….name\` on testnet`;
// `into` (step 23c): the contracts of `ids` converted into the project open, at their ids, as
// *Convert all to Lucid* converts the dependencies, each once; one id or several, all or none.
async function agentImport({ id, ids, mode }, signal) {
  if (!['convert', 'call', 'dependency', 'into'].includes(mode)) return { error: '`mode` is `convert`, to convert `id` to Lucid in a new project, `call`, to call it from Lucid in a new project, `dependency`, to add it to the project open, or `into`, to convert `ids` to Lucid in the project open at their ids' };
  let given, run, stop;
  if (mode === 'into') {
    if (id !== undefined) return { error: '`mode: "into"` takes `ids`, a list, `["SP….name"]`, for one contract as for several; `id` goes with `convert`, `call` and `dependency`' };
    if (ids === undefined) return { error: '`mode: "into"` needs `ids`, the ids of the deployed contracts to convert into the project open, `["SP….name"]`' };
    if (!Array.isArray(ids) || !ids.length || ids.some(i => typeof i !== 'string')) return { error: '`ids` is a list of ids, `["SP….name"]`, each a deployed contract to convert into the project open' };
    const wrong = ids.find(i => !idOf(i));
    if (wrong !== undefined) return { error: NOT_AN_ID(wrong) };
    given = [...new Set(ids.map(idOf))];
    run = convertDependencies('', { ids: given });
    stop = () => (converting?.ids === given ? cancelConvert(true) : null);
  } else {
    if (ids !== undefined) return { error: `\`ids\` goes with \`mode: "into"\`; \`${mode}\` takes one \`id\`` };
    if (id === undefined) return { error: `\`mode: "${mode}"\` needs \`id\`, the id of a deployed contract: \`SP….name\` or \`SM….name\` on mainnet, \`ST….name\` or \`SN….name\` on testnet` };
    given = typeof id === 'string' ? idOf(id) : null;
    if (!given) return { error: NOT_AN_ID(id) };
    // The refusals of the module before the network, as the forms check them.
    if (mode !== 'convert') {
      const out = check(mode === 'call' ? 'deployed' : 'dependency', given);
      if (out.problem) return { error: agentFailure({ error: out.problem.replace(/^lucid\.json: /, '') }) };
    }
    run = mode === 'convert' ? convertContract({ id: given }, { agent: true }) : fetchDependency(null, mode === 'call' ? 'deployed' : 'dependency', given, { agent: true });
    stop = () => (fetching?.id === given ? cancelFetch(true) : converting?.target?.id === given ? cancelConvert(true) : null);
  }
  // The agent's cancel is the visitor's *Cancel*.
  signal?.addEventListener('abort', stop, { once: true });
  const outcome = await run;
  signal?.removeEventListener('abort', stop);
  if (signal?.aborted) throw signal.reason;
  if (outcome?.cancelled) return { error: mode === 'into' ? 'the conversion stopped, and nothing changed: the user cancelled it, or changed the project or opened another; ask them before converting again' : 'the import stopped, and nothing changed: the user cancelled it, or opened another project; ask them before importing it again' };
  if (outcome) return { error: agentFailure(outcome) };
  return { ...agentRead(), message: bare(state.message?.text ?? '') };
}
// *Make it mine* on the contracts given, all at once; a refusal in the module's words, what to do
// in the tool's. `made`, each copy, `already` when a contract of the project was the copy; `kept`,
// each original that stays at its id, for the contracts left at their ids that name it.
function agentOwn({ ids }) {
  if (!Array.isArray(ids) || !ids.length || ids.some(id => typeof id !== 'string')) return { error: '`ids` is a list of ids, `["SP….name"]`, as lucid.json names the contracts at an id' };
  const out = lucidc.own({ own: ids, files: Object.fromEntries(texts()) });
  if (out.diagnostics) {
    say(`An agent could not make ${distinct(listedWords(ids))} yours: ${ownRefusal(out)}.`, { tone: 'error', agent: true });
    return { error: ownRefusal(out, true) };
  }
  const message = applyOwn(out, { agent: true });
  return {
    ...agentRead(),
    made: out.contracts.map(({ id, name, source, already }) => ({ id, name, source, already })),
    kept: out.contracts.filter(c => c.kept_for.length).map(c => ({ id: c.id, named_by: c.kept_for })),
    notes: out.notes.map(({ file, line, principal, reason }) => ({ file, line, principal, reason })),
    message,
  };
}
// *Reset chain* or *Advance*, once the simnet of the project shown runs.
async function agentChain({ reset, advance }, signal) {
  if (reset !== undefined && reset !== true) return { error: '`reset` is true, to start the chain again; leave it out otherwise' };
  if (advance !== undefined && !(Number.isInteger(advance) && advance >= 1 && advance <= 1000)) return { error: '`advance` is a whole number of blocks from 1 to 1,000' };
  if ((reset === undefined) === (advance === undefined)) return { error: 'give `reset: true` or `advance: N`, one per call' };
  const waited = await simnetFor(signal);
  if (waited) return { error: waited };
  if (reset) {
    await resetChain({ focus: false });
    if (!state.simnet) return { error: unrunnable() ?? 'the chain did not start again: ask the user what the run panel says' };
    say('An agent reset the chain.', { agent: true });
  } else {
    state.offer = null;
    perform({ kind: 'advance', blocks: advance });
    say(`An agent advanced the chain by ${counted(advance, 'block')}, to block ${state.simnet.stacksBlockHeight.toLocaleString('en')}.`, { agent: true });
  }
  return { block: state.simnet.stacksBlockHeight, bitcoin_block: state.simnet.burnBlockHeight };
}
// Why the simnet cannot take a call, or null while it may still come.
function unrunnable() {
  if (!state.out.contracts.length) return 'lucidc refused the project, so nothing is deployed: fix the errors that lucid_playground_read gives';
  if (state.checkStatus === 'save-data') return "the user's browser asks to save data, so Clarinet, which runs the simnet, did not load: ask the user to press Load Clarinet in the run panel, then call again";
  if (state.checkStatus === 'failed' || state.sdkStatus === 'failed') return 'Clarinet could not be loaded in this page: ask the user to press Retry in the run panel, then call again';
  const v = state.verdict?.generation === state.generation ? state.verdict : null;
  if (v?.refused) return 'Clarinet refused the project, so nothing is deployed: its errors are in the diagnostics of lucid_playground_read';
  if (v?.failures?.length) return `the simnet could not deploy ${v.failures[0].contract}: ${v.failures[0].message}`;
  return null;
}
const running = () => Boolean(state.simnet) && state.verdict?.generation === state.generation;
// Until the simnet of the project shown runs: checked every 50 ms for a minute, the call cancelled
// by the agent, or given up when the visitor opens another project.
function simnetFor(signal) {
  const place = state.place;
  return new Promise((resolve, reject) => {
    const until = performance.now() + 60_000;
    const check = () => {
      if (signal?.aborted) return reject(signal.reason);
      if (state.place !== place) return resolve('the user opened another project while the call waited: read it with lucid_playground_read, then call again');
      const busy = occupied();
      if (busy) return resolve(busy);
      if (running()) return resolve(null);
      const refused = unrunnable();
      if (refused) return resolve(refused);
      if (performance.now() > until) return resolve('the simnet did not start within a minute: ask the user what the run panel says, then call again');
      setTimeout(check, 50);
    };
    check();
  });
}
// A principal as Lucid writes it: an account by its name.
const holderLucid = p => nameOf(p) ?? convert({ value: { type: p.includes('.') ? 'contract' : 'address', value: p } }).lucid;
const assetLucid = asset => (asset === 'STX' ? 'µSTX' : convert({ name: asset.slice(asset.lastIndexOf('.') + 1) }).lucid);
async function agentCall({ contract, function: name, arguments: args = [], sender = 'deployer' }, signal) {
  if (typeof contract !== 'string' || typeof name !== 'string') return { error: '`contract` and `function` are names, as lucid_playground_read gives them' };
  if (!Array.isArray(args) || args.some(a => typeof a !== 'string')) return { error: '`arguments` is a list of Lucid literals, one string per parameter, as `["100", "\'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM"]`' };
  if (typeof sender !== 'string') return { error: '`sender` is `deployer`, `wallet_1` to `wallet_8`, or an address' };
  const waited = await simnetFor(signal);
  if (waited) return { error: waited };
  const contracts = runnable();
  const target = contracts.find(c => c.value === contract) ?? contracts.find(c => short(c.value) === contract || c.id === contract);
  if (!target) return { error: `the project has no contract \`${contract}\` deployed: call one of ${quoted(contracts.map(c => short(c.value)))}` };
  const fn = target.functions.find(f => f.name === name) ?? target.functions.find(f => f.clarity === name);
  if (!fn) return { error: `${short(target.value)} has no public or read-only function \`${name}\`: call one of ${quoted(target.functions.map(f => f.name))}` };
  if (args.length !== fn.args.length) return { error: `\`${fn.name}\` takes ${counted(fn.args.length, 'argument')}${fn.args.length ? `, ${fn.args.map(a => `\`${a.name}: ${a.type.lucid}\``).join(', ')}` : ''}, as Lucid literals` };
  const typed = args.map(text => ({ lang: 'lucid', text }));
  for (const [i, arg] of fn.args.entries()) {
    const out = readArg(arg, typed[i]);
    if (out.error) return { error: `argument ${i + 1}, \`${arg.name}: ${arg.type.lucid}\`: ${out.error}` };
  }
  const from = senders().find(([n, a]) => n === sender || a === sender);
  if (!from) return { error: `\`${sender}\` is not a sender of the simnet: give one of ${quoted(senders().map(([n]) => n))}` };
  // The run panel on the call, its fields as the agent gave them.
  state.offer = null;
  state.run = { ...state.run, contract: target.value, fn: fn.clarity, sender: from[1] };
  (state.run.args ??= {})[typedKey(target, fn)] = typed.map(t => ({ ...t }));
  paintRun();
  const entry = perform({ kind: 'call', contract: target.value, fn: fn.clarity, args: typed.map(t => ({ ...t })), sender: from[1] });
  say(`An agent called ${fn.name} on ${short(target.value)}: ${entry.result ? short(entry.result.lucid) : 'aborted'}.`, { agent: true });
  const out = { call: entry.call.lucid, sender: senderName(from[1]), ok: entry.ok, block: state.simnet.stacksBlockHeight };
  if (entry.result) Object.assign(out, { result: entry.result.lucid, named: (entry.named ?? []).map(n => `${n.name.lucid}${n.summary ? `: ${bare(n.summary)}` : ''}`) });
  else out.aborted = entry.error;
  if (entry.events) out.events = entry.events.map(e => e.lucid);
  if (entry.costs) out.cost = cost(entry.costs);
  if (entry.changes) out.balances = entry.changes.map(c => `${holderLucid(c.owner)} ${c.delta > 0n ? '+' : '-'}${(c.delta < 0n ? -c.delta : c.delta).toString()} ${assetLucid(c.asset)}`);
  return out;
}
const AGENT_TOOLS = { lucid_playground_read: agentRead, lucid_playground_open: agentOpen, lucid_playground_import: agentImport, lucid_playground_own: agentOwn, lucid_playground_write_file: agentWrite, lucid_playground_call: agentCall, lucid_playground_chain: agentChain };
// The tools that act at once are refused while the form of *From a Clarity contract…* is open or a
// contract is fetched or converted; a call and the chain wait for the simnet, which says it.
const AT_ONCE = new Set(['lucid_playground_read', 'lucid_playground_open', 'lucid_playground_import', 'lucid_playground_own', 'lucid_playground_write_file']);
registerTools(playgroundTools.tools, async (name, input, signal) => {
  const ready = await Promise.race([loaded, new Promise((_, reject) => signal?.addEventListener('abort', () => reject(signal.reason), { once: true }))]);
  if (!ready) return { error: 'the compiler did not load in this page: ask the user to reload it' };
  const busy = AT_ONCE.has(name) ? occupied() : null;
  return busy ? { error: busy } : AGENT_TOOLS[name](input, signal);
}, playgroundTools.tools.map(t => t.name));

// ---------------------------------------------------------------- start
async function start() {
  const started = performance.now();
  try {
    const [d, module, render] = await Promise.all([
      fetch(dataUrl).then(r => r.json()),
      compiler(),
      import('./render.js'),
    ]);
    data = d;
    for (const e of data.examples) for (const part of ['files', 'extras']) e[part] = Object.fromEntries(Object.entries(e[part]).map(([path, i]) => [path, data.texts[i]]));
    lucidc = module;
    lines = render.highlighter(data);
  } catch (e) {
    setState('lucid', 'error', 'The compiler did not load in this browser');
    root.querySelector('[data-problems-empty]').textContent = String(e?.message ?? e);
    markLoaded(false);
    return;
  }
  state.timings.load = performance.now() - started;
  state.lints = lucidc.linter().lints;
  state.ready = true;
  input.readOnly = false;
  for (const button of root.querySelectorAll('[data-ready]')) button.disabled = false;
  root.classList.add('is-ready');
  state.checkStatus = state.sdkStatus = navigator.connection?.saveData ? 'save-data' : 'waiting';
  let own = false;
  try { own = sessionStorage.getItem(ADDRESS) === location.hash; } catch { /* none */ }
  await openAddress(own);
  writeHash(true);
  markLoaded(true);
  startClarinet();
}
start();
