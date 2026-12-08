// The playground: the compiler for WebAssembly (wasm/build.sh, through wasm/lucidc.mjs) compiles
// the example on each change, its main file and the files it imports, each in a tab of the editor;
// Shiki colours them (./render.js, loaded beside the compiler). The
// Clarinet SDK for the Web validates the Clarity and runs it in a simnet: it loads in the
// background once the page has compiled, or by a button when the browser asks to save data. The
// page says what it has checked, and nothing more: "Compiled" is lucidc's verdict, "Validated by
// Clarinet" a deployment in the SDK's simnet.
import { load } from '../../../wasm/lucidc.mjs';
import dataUrl from '../generated/playground.json?url';
import wasmUrl from '../generated/lucidc.wasm?url';

const root = document.querySelector('[data-playground]');
const $ = sel => root.querySelector(sel);
const input = $('textarea');
const layer = $('.pg-layer');
const gutter = $('.pg-gutter');
const scroller = $('.pg-source .pg-scroll');
const select = $('#pg-example');
const srcTabs = $('[data-src-tabs]');
const outTabs = $('[data-out-tabs]');
const outCode = $('[data-out-code]');
const problems = $('[data-problems]');
const runBox = $('[data-run]');

// The accounts of the simnet: those of Clarinet's default devnet.
const DEPLOYER = 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM';
const WALLET = 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5';
const ACCOUNTS = [['deployer', DEPLOYER], ['wallet_1', WALLET]];

let data, lucidc, lines;
// `files`: the text, the selection and the scroll of each file of the example that the editor
// shows (the main file, then those it imports); `active`: the one in the editor.
const state = { example: null, files: new Map(), active: null, out: null, tab: 0, verdict: null, sdk: null, sdkStatus: 'idle', simnet: null, generation: 0, timings: {} };
window.__playground = state;

const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const ms = t => (t < 10 ? t.toFixed(1) : Math.round(t)) + ' ms';
function setState(which, kind, text) {
  const el = $(`[data-${which}]`);
  el.dataset.state = kind;
  el.querySelector('[data-text]').textContent = text;
}

// ---------------------------------------------------------------- the link: example and source
const b64 = bytes => btoa(String.fromCharCode(...bytes)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const unb64 = s => Uint8Array.from(atob(s.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
async function deflate(text) {
  const stream = new Blob([text]).stream().pipeThrough(new CompressionStream('deflate-raw'));
  return b64(new Uint8Array(await new Response(stream).arrayBuffer()));
}
async function inflate(code) {
  const stream = new Blob([unb64(code)]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
  return new Response(stream).text();
}
// The link keeps the example and every file of it that was edited, as JSON, compressed:
// `#example=collectible&files=…`. An unedited file is the repository's. A link of the first
// playground, `&source=…`, carries the main file only.
const editable = ex => [ex.file, ...ex.imports];
const textOf = path => state.files.get(path)?.text ?? data.files[path];
async function readHash() {
  const params = new URLSearchParams(location.hash.slice(1));
  const example = data.examples.find(e => e.slug === params.get('example')) ?? data.examples.find(e => e.slug === 'token') ?? data.examples[0];
  const texts = {};
  try {
    if (params.get('files')) {
      const given = JSON.parse(await inflate(params.get('files')));
      for (const path of editable(example)) if (typeof given[path] === 'string') texts[path] = given[path];
    } else if (params.get('source')) texts[example.file] = await inflate(params.get('source'));
  } catch { /* the example, as it is */ }
  return { example, texts };
}
async function hashFor() {
  const ex = state.example;
  const edited = editable(ex).filter(p => textOf(p) !== data.files[p]);
  return `#example=${ex.slug}` + (edited.length ? `&files=${await deflate(JSON.stringify(Object.fromEntries(edited.map(p => [p, textOf(p)]))))}` : '');
}
let hashTimer;
function writeHash() {
  clearTimeout(hashTimer);
  hashTimer = setTimeout(async () => {
    const hash = await hashFor();
    if (location.hash !== hash) history.replaceState(null, '', hash);
  }, 250);
}

// ---------------------------------------------------------------- the editor
function charToUnit(text, column) {
  // A column of lucidc counts characters; the editor counts UTF-16 code units.
  let units = 0, chars = 1;
  for (const ch of text) { if (chars >= column) break; units += ch.length; chars++; }
  return units + Math.max(0, column - chars);
}
function marksOf(diagnostics, file, source) {
  const rows = source.split('\n');
  const marks = [];
  for (const d of diagnostics) {
    if (!d.range || d.file !== file) continue;
    const kind = d.severity === 'error' ? 'error' : 'warning';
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
  const marks = state.out ? marksOf(state.out.diagnostics, state.active, source) : [];
  layer.innerHTML = lines(source, 'lucid', marks).join('\n') + '\n';
  const count = source.split('\n').length;
  if (Number(gutter.dataset.lines) !== count) {
    gutter.textContent = Array.from({ length: count }, (_, i) => i + 1).join('\n');
    gutter.dataset.lines = count;
  }
  state.timings.highlight = performance.now() - started;
}
function insert(text) {
  if (!document.execCommand('insertText', false, text)) input.setRangeText(text, input.selectionStart, input.selectionEnd, 'end');
}
let escaped = false;
input.addEventListener('keydown', e => {
  if (e.key === 'Escape') { escaped = true; return; }
  if (e.key === 'Tab' && !e.shiftKey && !escaped && !e.ctrlKey && !e.metaKey && !e.altKey) { e.preventDefault(); insert('    '); }
  else if (e.key === 'Enter' && !e.shiftKey && !e.ctrlKey && !e.metaKey && !e.altKey) {
    const before = input.value.slice(0, input.selectionStart);
    const line = before.slice(before.lastIndexOf('\n') + 1);
    const indent = line.match(/^ */)[0] + (/[{(\[]\s*$/.test(line) ? '    ' : '');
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
  const before = input.value.slice(0, input.selectionEnd);
  const row = before.split('\n').length - 1;
  const y = top + row * lineHeight;
  if (y < scroller.scrollTop) scroller.scrollTop = y - 4;
  else if (y + lineHeight > scroller.scrollTop + scroller.clientHeight) scroller.scrollTop = y + lineHeight - scroller.clientHeight + 8;
}
let compileTimer;
input.addEventListener('input', () => {
  state.files.get(state.active).text = input.value;
  paintSource();
  revealCaret();
  writeHash();
  invalidate();
  clearTimeout(compileTimer);
  compileTimer = setTimeout(compile, 120);
});
input.addEventListener('keyup', revealCaret);
input.addEventListener('click', revealCaret);
function selectRange(d) {
  if (!d.range || !state.files.has(d.file)) return;
  if (d.file !== state.active) show(d.file);
  const rows = input.value.split('\n');
  const offset = (line, column) => rows.slice(0, line - 1).reduce((n, r) => n + r.length + 1, 0) + charToUnit(rows[line - 1] ?? '', column);
  input.focus();
  input.setSelectionRange(offset(d.range.start.line, d.range.start.column), offset(d.range.end.line, d.range.end.column));
  revealCaret();
}

// The tabs of the files: a tablist, its tabs reached with the arrow keys, Home and End. A file
// with an error has a mark.
function renderTabs() {
  const failing = new Set((state.out?.diagnostics ?? []).filter(d => d.severity === 'error').map(d => d.file));
  srcTabs.innerHTML = editable(state.example).map((path, i) => {
    const on = path === state.active;
    return `<button type="button" role="tab" class="pg-tab" id="pg-file-${i}" aria-controls="pg-source-panel" aria-selected="${on}" tabindex="${on ? 0 : -1}" data-path="${esc(path)}">${esc(path)}${failing.has(path) ? '<span class="pg-tab__mark" aria-hidden="true"></span><span class="pg-sr">, with errors</span>' : ''}</button>`;
  }).join('');
  $('#pg-source-panel').setAttribute('aria-labelledby', srcTabs.querySelector('[aria-selected="true"]').id);
}
// Shows a file in the editor, with its own selection and scroll.
function show(path) {
  const leaving = state.files.get(state.active);
  if (leaving) Object.assign(leaving, { start: input.selectionStart, end: input.selectionEnd, scroll: scroller.scrollTop, left: scroller.scrollLeft });
  state.active = path;
  const file = state.files.get(path);
  input.value = file.text;
  input.setAttribute('aria-label', `Lucid source, ${path}`);
  input.setSelectionRange(file.start, file.end);
  paintSource();
  scroller.scrollTop = file.scroll;
  scroller.scrollLeft = file.left;
  renderTabs();
}
srcTabs.addEventListener('click', e => {
  const tab = e.target.closest('[data-path]');
  if (tab && tab.dataset.path !== state.active) show(tab.dataset.path);
});
srcTabs.addEventListener('keydown', e => {
  const tabs = [...srcTabs.querySelectorAll('[role="tab"]')];
  const at = tabs.indexOf(document.activeElement);
  if (at < 0) return;
  const to = { ArrowRight: (at + 1) % tabs.length, ArrowLeft: (at - 1 + tabs.length) % tabs.length, Home: 0, End: tabs.length - 1 }[e.key];
  if (to === undefined) return;
  e.preventDefault();
  show(tabs[to].dataset.path);
  srcTabs.querySelector(`[data-path="${CSS.escape(tabs[to].dataset.path)}"]`).focus();
});

// ---------------------------------------------------------------- compiling
function compile() {
  const ex = state.example;
  const started = performance.now();
  const files = { ...data.files };
  for (const [path, f] of state.files) files[path] = f.text;
  const out = lucidc.compile({ file: ex.file, source: files[ex.file], files, dependencies: ex.dependencies, contract_name: ex.contract });
  const took = performance.now() - started;
  state.out = out;
  state.timings.compile = took;
  state.generation++;
  const errors = out.diagnostics.filter(d => d.severity === 'error');
  if (out.contracts.length) setState('lucid', 'ok', `Compiled in ${ms(took)}`);
  else setState('lucid', 'error', `Not compiled: ${errors.length} error${errors.length === 1 ? '' : 's'}`);
  if (state.tab >= out.contracts.length) state.tab = 0;
  paintSource();
  renderTabs();
  paintOutput();
  paintProblems();
  if (state.sdkStatus === 'ready' && out.contracts.length) scheduleValidation();
  else {
    if (state.sdkStatus === 'ready') setState('clarinet', 'none', 'Not validated: nothing compiled');
    paintRun();
  }
}
function paintOutput() {
  const contracts = state.out.contracts;
  outTabs.innerHTML = contracts.map((c, i) => `<button type="button" role="tab" class="pg-tab" aria-selected="${i === state.tab}" data-tab="${i}">${esc(c.name)}.clar</button>`).join('')
    || '<span class="pg-tab" aria-selected="true">Clarity</span>';
  const c = contracts[state.tab];
  outCode.innerHTML = c ? lines(c.clarity.replace(/\n$/, ''), 'clarity').join('\n') + '\n'
    : '<span class="pg-empty">No Clarity: lucidc refused the program. Its errors are under Problems.</span>';
  root.classList.toggle('is-refused', !c);
}
outTabs.addEventListener('click', e => {
  const tab = e.target.closest('[data-tab]');
  if (!tab) return;
  state.tab = Number(tab.dataset.tab);
  paintOutput();
});
function paintProblems() {
  const own = state.out.diagnostics;
  const clarinet = state.verdict?.generation === state.generation ? state.verdict.errors : [];
  const items = [
    ...own.map((d, i) => `<li><button type="button" data-problem="${i}"${d.range && state.files.has(d.file) ? '' : ' disabled'}>
      <span class="pg-sev pg-sev--${d.severity}">${d.severity}${d.name ? ` <code>${esc(d.name)}</code>` : ''}</span>
      <span class="pg-msg">${esc(d.message)}</span>
      <span class="pg-at">${esc(d.file ?? '')}${d.range ? `:${d.range.start.line}:${d.range.start.column}` : ''} · ${esc(d.origin)}</span></button></li>`),
    ...clarinet.map(e => `<li><div class="pg-clarinet-error"><span class="pg-sev pg-sev--error">error</span>
      <span class="pg-msg">${esc(e.message)}</span><span class="pg-at">${esc(e.contract)}.clar · Clarinet</span></div></li>`),
  ];
  problems.innerHTML = items.join('');
  $('[data-problems-count]').textContent = items.length ? `(${items.length})` : '';
  $('[data-problems-empty]').hidden = items.length > 0;
}
problems.addEventListener('click', e => {
  const b = e.target.closest('[data-problem]');
  if (b) selectRange(state.out.diagnostics[Number(b.dataset.problem)]);
});

// ---------------------------------------------------------------- Clarinet
function invalidate() {
  if (state.verdict) state.verdict = null;
  if (state.sdkStatus === 'ready') setState('clarinet', 'pending', 'Not validated: the source changed');
}
let validationTimer;
function scheduleValidation() {
  clearTimeout(validationTimer);
  setState('clarinet', 'pending', 'Validating…');
  validationTimer = setTimeout(validate, 250);
}
// The SDK loads by itself once the page is ready and has compiled, when the browser is idle; the
// editor and the compiler work meanwhile. A visitor who asked to save data loads it by a button.
function startSdk() {
  if (state.sdkStatus === 'save-data') {
    setState('clarinet', 'none', 'Not validated: Clarinet not loaded');
    paintRun();
    return;
  }
  setState('clarinet', 'pending', 'Loading Clarinet…');
  const idle = window.requestIdleCallback ?? (f => setTimeout(f, 200));
  idle(() => loadSdk(), { timeout: 2000 });
}
async function loadSdk() {
  if (state.sdkStatus === 'loading' || state.sdkStatus === 'ready') return;
  state.sdkStatus = 'loading';
  state.sdkError = null;
  setState('clarinet', 'pending', 'Loading Clarinet…');
  paintRun();
  const started = performance.now();
  try {
    const [sdk, transactions] = await Promise.all([import('@stacks/clarinet-sdk-browser'), import('@stacks/transactions')]);
    // The first simnet loads the SDK's WebAssembly module.
    await sdk.initSimnet();
    state.sdk = { initSimnet: sdk.initSimnet, Cl: transactions.Cl };
    state.timings.sdkLoad = performance.now() - started;
  } catch (e) {
    state.sdk = null;
    state.sdkStatus = 'failed';
    state.sdkError = String(e?.message ?? e);
    setState('clarinet', 'none', 'Not validated: Clarinet could not be loaded');
    paintRun();
    return;
  }
  state.sdkStatus = 'ready';
  if (state.out?.contracts.length) await validate();
  else { setState('clarinet', 'none', 'Not validated: nothing compiled'); paintRun(); }
}
// The order of deployment: each contract after those it names (`.name`).
function deploymentOrder(contracts) {
  const names = new Set(contracts.map(c => c.name));
  const done = [], seen = new Set();
  const visit = c => {
    if (seen.has(c.name)) return;
    seen.add(c.name);
    for (const [, name] of c.clarity.matchAll(/(?<![\w'])\.([a-zA-Z][\w-]*)/g)) {
      const dep = contracts.find(d => d.name === name);
      if (dep && names.has(name)) visit(dep);
    }
    done.push(c);
  };
  contracts.forEach(visit);
  return done;
}
async function validate() {
  const generation = state.generation;
  const contracts = state.out.contracts;
  if (!contracts.length) return;
  setState('clarinet', 'pending', 'Validating…');
  const started = performance.now();
  const simnet = await state.sdk.initSimnet();
  await simnet.initEmptySession({ enabled: false, api_url: '', initial_height: null });
  simnet.deployer = DEPLOYER;
  simnet.setLocalAccounts(ACCOUNTS.map(([, a]) => a));
  for (const [, a] of ACCOUNTS) simnet.mintSTX(a, 100_000_000_000_000n);
  const errors = [];
  // The SIP traits, at their mainnet address, in the epoch the session starts in (2.05).
  for (const t of data.traits) {
    const [issuer, name] = t.id.split('.');
    try { simnet.deployContract(name, t.source, { clarityVersion: t.version }, issuer); }
    catch (e) { errors.push({ contract: t.id, message: String(e?.message ?? e) }); }
  }
  simnet.setEpoch('4.1');
  for (const c of deploymentOrder(contracts)) {
    try { simnet.deployContract(c.name, c.clarity, { clarityVersion: 7 }, DEPLOYER); }
    catch (e) { errors.push({ contract: c.name, message: String(e?.message ?? e).replace(/^Contract deployment runtime error: /, '') }); }
  }
  const took = performance.now() - started;
  if (generation !== state.generation) return; // the source changed meanwhile
  state.timings.validate = took;
  (state.timings.validations ??= []).push({ took, accepted: !errors.length });
  state.simnet = errors.length ? null : simnet;
  state.verdict = { generation, errors, took, calls: [] };
  if (errors.length) setState('clarinet', 'error', `Refused by Clarinet: ${errors.length} error${errors.length === 1 ? '' : 's'}`);
  else setState('clarinet', 'ok', `Validated by Clarinet in ${ms(took)}`);
  paintProblems();
  paintRun();
}

// The type of a parameter as Clarity writes it, and a value to start from.
function typeText(t) {
  if (typeof t === 'string') return { int128: 'int', uint128: 'uint', bool: 'bool', principal: 'principal', trait_reference: 'trait', none: 'none' }[t] ?? t;
  if (t.buffer) return `(buff ${t.buffer.length})`;
  if (t['string-ascii']) return `(string-ascii ${t['string-ascii'].length})`;
  if (t['string-utf8']) return `(string-utf8 ${t['string-utf8'].length})`;
  if (t.optional) return `(optional ${typeText(t.optional)})`;
  if (t.response) return `(response ${typeText(t.response.ok)} ${typeText(t.response.error)})`;
  if (t.list) return `(list ${t.list.length} ${typeText(t.list.type)})`;
  if (t.tuple) return `{${t.tuple.map(f => `${f.name}: ${typeText(f.type)}`).join(', ')}}`;
  return JSON.stringify(t);
}
function sample(t) {
  if (t === 'uint128') return 'u100';
  if (t === 'int128') return '1';
  if (t === 'bool') return 'true';
  if (t === 'principal') return `'${WALLET}`;
  if (t?.optional) return 'none';
  return '';
}
function paintRun() {
  const v = state.verdict?.generation === state.generation ? state.verdict : null;
  const what = `the Clarinet SDK for the Web ${esc(runBox.dataset.sdkVersion)} (${esc(runBox.dataset.sdkSize)})`;
  if (state.sdkStatus !== 'ready') {
    runBox.innerHTML = {
      'save-data': `<p>Clarinet validates the Clarity and runs it in a simnet, in this page, with ${what}. Your browser asks to save data, so it does not load by itself.</p>
        <button type="button" class="pg-btn pg-btn--primary" data-load>Load Clarinet (${esc(runBox.dataset.sdkGzip)})</button>`,
      failed: `<p class="pg-warn">Clarinet could not be loaded: ${esc(state.sdkError ?? '')}. The Clarity above is compiled, not validated.</p>
        <button type="button" class="pg-btn" data-load>Retry</button>`,
    }[state.sdkStatus] ?? `<p class="pg-loading">Loading Clarinet: ${what}. The editor and the compiler work meanwhile; the contract is validated as soon as it arrives.</p>`;
    return;
  }
  if (!v || !state.simnet) {
    runBox.innerHTML = v ? '<p>Clarinet refused the contract: its errors are under Problems. Nothing runs until it accepts it.</p>'
      : `<p>${state.out?.contracts.length ? 'Validating…' : 'Nothing to run: lucidc refused the program.'}</p>`;
    return;
  }
  const id = `${DEPLOYER}.${state.example.contract}`;
  const iface = state.simnet.getContractsInterfaces().get(id);
  const fns = (iface?.functions ?? []).filter(f => f.access === 'public' || f.access === 'read_only');
  const fnSel = state.run?.fn && fns.find(f => f.name === state.run.fn) ? state.run.fn : fns[0]?.name;
  const fn = fns.find(f => f.name === fnSel);
  runBox.innerHTML = `<form class="pg-call" data-call>
      <label class="pg-field"><span>Function of ${esc(state.example.contract)}</span><select data-fn>${fns.map(f => `<option value="${esc(f.name)}"${f.name === fnSel ? ' selected' : ''}>${esc(f.name)} · ${f.access === 'public' ? 'public' : 'read-only'}</option>`).join('')}</select></label>
      ${(fn?.args ?? []).map((a, i) => `<label class="pg-field"><span>${esc(a.name)} <small>${esc(typeText(a.type))}</small></span><input class="pg-input-arg" data-arg="${i}" value="${esc(state.run?.args?.[fn.name]?.[i] ?? sample(a.type))}" spellcheck="false" autocomplete="off"></label>`).join('')}
      <label class="pg-field"><span>Sender</span><select data-sender>${ACCOUNTS.map(([n, a]) => `<option value="${a}"${(state.run?.sender ?? DEPLOYER) === a ? ' selected' : ''}>${n}</option>`).join('')}</select></label>
      <button class="pg-btn pg-btn--primary" type="submit"${fn ? '' : ' disabled'}>Call</button>
    </form>
    <ol class="pg-log" data-log>${v.calls.map(logEntry).join('')}</ol>`;
}
function logEntry(c) {
  return `<li class="${c.ok ? 'is-ok' : 'is-error'}"><code class="pg-log__call">${esc(c.call)}</code>
    <span class="pg-log__by">by ${esc(c.by)}${c.took !== undefined ? ` · ${ms(c.took)}` : ''}</span>
    <code class="pg-log__result">${esc(c.result)}</code>
    ${c.events?.length ? `<ul class="pg-events">${c.events.map(e => `<li><code>${esc(e)}</code></li>`).join('')}</ul>` : ''}</li>`;
}
runBox.addEventListener('click', e => {
  if (e.target.closest('[data-load]')) loadSdk();
});
runBox.addEventListener('change', e => {
  if (e.target.matches('[data-fn]')) { state.run = { ...state.run, fn: e.target.value }; paintRun(); }
  if (e.target.matches('[data-sender]')) state.run = { ...state.run, sender: e.target.value };
});
runBox.addEventListener('submit', e => {
  e.preventDefault();
  const form = e.target;
  const fnName = form.querySelector('[data-fn]').value;
  const sender = form.querySelector('[data-sender]').value;
  const values = [...form.querySelectorAll('[data-arg]')].map(i => i.value.trim());
  state.run = { ...state.run, fn: fnName, sender, args: { ...state.run?.args, [fnName]: values } };
  call(fnName, values, sender);
});
function call(fnName, values, sender) {
  const { Cl } = state.sdk;
  const simnet = state.simnet;
  const id = `${DEPLOYER}.${state.example.contract}`;
  const fn = simnet.getContractsInterfaces().get(id).functions.find(f => f.name === fnName);
  const by = ACCOUNTS.find(([, a]) => a === sender)?.[0] ?? sender;
  const text = `(${fnName}${values.map(v => ' ' + v).join('')})`;
  const entry = { call: text, by };
  try {
    const args = values.map(v => Cl.parse(v.replace(/^\.(?=[a-zA-Z])/, `'${DEPLOYER}.`)));
    const started = performance.now();
    const r = fn.access === 'public' ? simnet.callPublicFn(id, fnName, args, sender) : simnet.callReadOnlyFn(id, fnName, args, sender);
    entry.took = performance.now() - started;
    entry.ok = !(r.result?.type === 'err');
    entry.result = Cl.prettyPrint(r.result);
    entry.events = (r.events ?? []).map(ev => `${ev.event} ${Object.entries(ev.data).filter(([k]) => k !== 'raw_value').map(([k, val]) => `${k}: ${typeof val === 'object' && val?.type ? Cl.prettyPrint(val) : String(val)}`).join(', ')}`);
  } catch (e) {
    entry.ok = false;
    entry.result = String(e?.message ?? e);
  }
  state.verdict.calls.unshift(entry);
  const log = runBox.querySelector('[data-log]');
  if (log) log.insertAdjacentHTML('afterbegin', logEntry(entry));
}

// ---------------------------------------------------------------- examples, link, reset
async function open({ example, texts = {} }) {
  state.example = example;
  state.tab = 0;
  state.run = null;
  select.value = example.slug;
  state.files = new Map(editable(example).map(p => [p, { text: texts[p] ?? data.files[p], start: 0, end: 0, scroll: 0, left: 0 }]));
  state.active = null;
  show(example.file);
  invalidate();
  compile();
}
select.addEventListener('change', () => {
  open({ example: data.examples.find(e => e.slug === select.value) });
  writeHash();
});
$('[data-reset]').addEventListener('click', () => {
  open({ example: state.example });
  writeHash();
});
$('[data-copy-link]').addEventListener('click', async e => {
  const b = e.currentTarget;
  const url = location.href.split('#')[0] + await hashFor();
  try { await navigator.clipboard.writeText(url); b.textContent = 'Link copied'; } catch { b.textContent = 'Copy failed'; }
  setTimeout(() => (b.textContent = 'Copy link'), 1600);
});
addEventListener('hashchange', async () => {
  const wanted = await readHash();
  const same = wanted.example === state.example && editable(wanted.example).every(p => (wanted.texts[p] ?? data.files[p]) === textOf(p));
  if (!same) open(wanted);
});

// ---------------------------------------------------------------- start
async function start() {
  const started = performance.now();
  try {
    const [d, module, render] = await Promise.all([
      fetch(dataUrl).then(r => r.json()),
      fetch(wasmUrl).then(r => r.arrayBuffer()).then(load),
      import('./render.js'),
    ]);
    data = d;
    lucidc = module;
    lines = render.highlighter(data);
  } catch (e) {
    setState('lucid', 'error', 'The compiler did not load in this browser');
    root.querySelector('[data-problems-empty]').textContent = String(e?.message ?? e);
    return;
  }
  state.timings.load = performance.now() - started;
  input.readOnly = false;
  root.classList.add('is-ready');
  state.sdkStatus = navigator.connection?.saveData ? 'save-data' : 'waiting';
  await open(await readHash());
  startSdk();
}
start();
