// The tools of an agent on the site, registered with WebMCP (step 22i), in a browser, on the built
// site (site/dist). A `document.modelContext` of the test is put in each page before its scripts:
// it keeps what the page registers, and calls a tool as a browser does, its result through JSON.
//
// On a page of the documentation: the tools of every page registered, with the definitions that
// the compiler for WebAssembly of the site gives (`tools()`), and nothing loaded to register them;
// the module and the documentation loaded at the first call that needs them, once each. The
// documentation searched and read, a contract checked, with and without a compile error, a source
// formatted, a Clarity contract converted, its files given to `lucid_playground_link`, whose link
// opens in the playground as a project with those files; the refusals of each, which say what to
// give. In a frame, the page registers nothing; without WebMCP, nothing, and no error.
//
// On the playground: those tools and the seven of its project, the module of the page shared with
// them. The project read; a file written, then created, shown in the editor and named on the
// message line as the agent's, undone by its Undo; a file deleted, undone; a compile error given
// back; a function called once Clarinet has validated the project, the run panel showing the call,
// an `err` by its constant; the chain advanced and reset. A template, then an empty project and a
// project of files given, opened as the select and a link open them, the project shown before kept
// and given back by *Back to*. A deployed contract imported from Hiro's API, answered by routes as
// in tests/playground.mjs: converted, called from Lucid, added as a dependency, with Undo; its
// progress said as the agent's, with Cancel; a 404, the network gone, a 429, a contract that the
// compiler knows and one already there refused with what to do. Deployed contracts converted into
// the project at their ids, as Convert all to Lucid converts them, with Undo, refused with what to
// give (step 23c). Contracts converted at their ids made yours, with Undo, refused with what to
// do. Each refusal says what to give.
// No request leaves the site but those to Hiro's API, which the routes answer, and the page throws
// no error.
//
// Usage: node tests/webmcp.mjs   (after npm run build; CHROME as for tests/playground.mjs)
import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { dirname, extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright-core';
import { load } from '../../wasm/lucidc.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(site, '..');
const dist = join(site, 'dist');
const BASE = '/lucid/';
assert.ok(existsSync(join(dist, 'playground', 'index.html')), 'site/dist has no playground: run npm run build first');
const read = path => readFileSync(join(repo, path), 'utf8');

// The built site under its base, as GitHub Pages serves it.
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.txt': 'text/plain; charset=utf-8', '.md': 'text/markdown; charset=utf-8' };
const server = createServer((req, res) => {
  const url = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  if (!url.startsWith(BASE)) { res.writeHead(404).end(); return; }
  let file = normalize(join(dist, url.slice(BASE.length)));
  if (!file.startsWith(dist)) { res.writeHead(403).end(); return; }
  if (existsSync(file) && statSync(file).isDirectory()) file = join(file, 'index.html');
  if (!existsSync(file)) { res.writeHead(404).end(); return; }
  res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream' }).end(readFileSync(file));
});
await new Promise(done => server.listen(0, '127.0.0.1', done));
const origin = `http://127.0.0.1:${server.address().port}`;

// The module that the site serves, and what it gives the pages to register: the same definitions.
const wasm = readdirSync(join(dist, '_astro')).find(f => /^lucidc\..*\.wasm$/.test(f));
assert.ok(wasm, 'site/dist has no lucidc.wasm');
const module = await load(readFileSync(join(dist, '_astro', wasm)));
const defined = module.tools();
const json = value => JSON.parse(JSON.stringify(value));
assert.deepEqual(json(JSON.parse(readFileSync(join(site, 'src', 'generated', 'webmcp-site.json'), 'utf8')).tools), defined.tools, 'the definitions of every page are not those of the module');
assert.deepEqual(json(JSON.parse(readFileSync(join(site, 'src', 'generated', 'webmcp-playground.json'), 'utf8')).tools), defined.playground, 'the definitions of the playground are not those of the module');

// The `document.modelContext` of the test, before the scripts of the page: what is registered, and
// a call, `execute` given its signal, its result through JSON as the browser gives it the agent.
function fake() {
  const tools = new Map();
  window.__webmcp = { registered: [], waited: 0 };
  Object.defineProperty(document, 'modelContext', {
    configurable: true,
    value: {
      registerTool(tool, options = {}) {
        if (tools.has(tool.name)) return Promise.reject(new DOMException(`${tool.name} is registered`, 'InvalidStateError'));
        tools.set(tool.name, tool);
        window.__webmcp.registered.push(JSON.parse(JSON.stringify({ ...tool, execute: undefined })));
        options.signal?.addEventListener('abort', () => tools.delete(tool.name));
        return Promise.resolve();
      },
      waitForToolsUntil() { window.__webmcp.waited++; },
    },
  });
  window.__call = async (name, input) => {
    const tool = tools.get(name);
    if (!tool) throw new Error(`no tool ${name}`);
    return JSON.parse(JSON.stringify(await tool.execute(input, { signal: new AbortController().signal })));
  };
}

// Hiro's API, answered by routes, never reached (as tests/playground.mjs): two contracts written for
// this test, served as if deployed at an address that nobody holds; a 404 for any other; the
// network gone or a 429 for the URLs that match.
const HIRO = /^https:\/\/api(\.testnet)?\.hiro\.so\//;
const ADDRESS = 'SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF';
const [FEED, ORACLE] = [`${ADDRESS}.price-feed`, `${ADDRESS}.price-oracle`];
const response = (ok, error) => ({ type: { response: { ok, error } } });
const deployedHere = {
  [FEED]: { height: 41, source: ';; A price feed, written for the tests of the site and served as if deployed.\n(define-data-var price uint u100)\n(define-read-only (get-price) (if (> (var-get price) u0) (ok (var-get price)) (err u1)))\n(define-public (set-price (new uint)) (begin (var-set price new) (ok true)))\n',
    functions: [{ name: 'get-price', access: 'read_only', args: [], outputs: response('uint128', 'uint128') }, { name: 'set-price', access: 'public', args: [{ name: 'new', type: 'uint128' }], outputs: response('bool', 'none') }], variables: [{ name: 'price', type: 'uint128', access: 'variable' }] },
  [ORACLE]: { height: 42, source: ';; Reads the feed of its deployer.\n(define-read-only (get-price) (contract-call? .price-feed get-price))\n',
    functions: [{ name: 'get-price', access: 'read_only', args: [], outputs: response('uint128', 'uint128') }], variables: [] },
};
const served = id => JSON.stringify({ functions: deployedHere[id].functions, variables: deployedHere[id].variables, maps: [], fungible_tokens: [], non_fungible_tokens: [], epoch: 'Epoch30', clarity_version: 'Clarity3' });
const toHiro = [];
let held = null, unplugged = null, limited = null;
const holding = pattern => { let release; held = { pattern, gate: new Promise(done => (release = done)) }; return release; };
async function hiro(route) {
  const url = route.request().url();
  toHiro.push(url);
  if (held?.pattern.test(url)) await held.gate;
  if (unplugged?.test(url)) return route.abort('internetdisconnected').catch(() => {});
  const headers = { 'access-control-allow-origin': '*', 'content-type': 'application/json' };
  if (limited?.test(url)) return route.fulfill({ status: 429, headers, body: '{"error":"too many requests"}' }).catch(() => {});
  const [, kind, address, name] = new URL(url).pathname.match(/^\/v2\/contracts\/(interface|source)\/([^/]+)\/([^/]+)$/) ?? [];
  const contract = new URL(url).host === 'api.hiro.so' && deployedHere[`${address}.${name}`];
  if (!contract) return route.fulfill({ status: 404, headers, body: '{"error":"no such contract"}' }).catch(() => {});
  const body = kind === 'interface' ? served(`${address}.${name}`) : JSON.stringify({ source: contract.source, publish_height: contract.height, proof: '' });
  return route.fulfill({ status: 200, headers, body }).catch(() => {});
}

const browser = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : { channel: 'chrome' });
const outside = [], errors = [];
// A page in a context of its own, with WebMCP or without, each request of the site counted; Hiro's
// API answered by the routes.
async function opened(path, { webmcp = true } = {}) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  if (webmcp) await context.addInitScript(fake);
  await context.route(HIRO, hiro);
  const page = await context.newPage();
  const asked = [];
  page.on('request', r => (r.url().startsWith(origin) ? asked.push(new URL(r.url()).pathname) : HIRO.test(r.url()) ? null : outside.push(r.url())));
  page.on('pageerror', e => errors.push(`${path}: ${e.message}`));
  await page.goto(`${origin}${BASE}${path}`);
  return { page, asked };
}
const call = (page, name, input) => page.evaluate(([name, input]) => window.__call(name, input), [name, input]);
const registeredOn = page => page.evaluate(() => window.__webmcp.registered);
const loads = (asked, pattern) => asked.filter(p => pattern.test(p)).length;
const MODULE = /\/_astro\/lucidc\.[^/]*\.wasm$/, DOCS = /\/docs-index\.json$/;

try {
  // 1. A page of the documentation: the tools of every page, as the module defines them, and nothing
  // loaded to register them.
  const { page: docs, asked } = await opened('docs/storage/');
  await docs.waitForFunction(n => window.__webmcp.registered.length === n, defined.tools.length);
  assert.deepEqual(await registeredOn(docs), json(defined.tools), 'a page registers other definitions than the module gives');
  assert.ok(await docs.evaluate(() => window.__webmcp.waited) >= 1, 'the page does not say when its tools are ready');
  assert.deepEqual(defined.tools.map(t => t.name), ['lucid_docs_search', 'lucid_docs_read', 'lucid_check', 'lucid_format', 'lucid_from_clarity', 'lucid_new', 'lucid_playground_link']);
  for (const t of defined.tools) {
    assert.deepEqual(Object.keys(t.annotations).sort(), ['readOnlyHint', 'untrustedContentHint'], t.name);
    assert.equal(t.outputSchema.anyOf[1].required[0], 'error', `${t.name}: its output schema has no refusal`);
  }
  assert.equal(defined.tools.find(t => t.name === 'lucid_from_clarity').annotations.untrustedContentHint, true);
  await docs.waitForLoadState('load');
  assert.equal(loads(asked, MODULE) + loads(asked, DOCS), 0, 'the page loads the module or the documentation before a call');

  // 2. The documentation, then the compiler: the module and docs-index.json loaded once each.
  const searched = await call(docs, 'lucid_docs_search', { query: 'map insert', limit: 3 });
  assert.equal(searched.type, 'docs-search');
  assert.ok(searched.results.length > 0 && searched.results[0].id.startsWith('storage#'), `a search for map insert gives ${JSON.stringify(searched.results.map(r => r.id))}`);
  const section = await call(docs, 'lucid_docs_read', { id: 'storage#maps' });
  assert.equal(section.type, 'docs-read');
  assert.match(section.markdown, /^## Maps/m);
  assert.deepEqual([loads(asked, MODULE), loads(asked, DOCS)], [1, 1], 'the module and the documentation are not loaded once each');
  const coin = read('examples/Token.luc');
  const good = await call(docs, 'lucid_check', { files: { 'Token.luc': coin } });
  assert.deepEqual([good.ok, good.errors, good.clarinet], [true, 0, false], JSON.stringify(good).slice(0, 300));
  const bad = await call(docs, 'lucid_check', { files: { 'Token.luc': coin.replace('return ok(true);', 'return okk(true);') } });
  assert.equal(bad.ok, false);
  assert.equal(bad.errors, 1);
  assert.match(bad.diagnostics[0].message, /okk/);
  assert.equal(bad.diagnostics[0].file, 'Token.luc');
  assert.match((await call(docs, 'lucid_check', { dir: '.' })).error, /takes no `dir`: its arguments are `clarity`, `file`, `files`/);
  const formatted = await call(docs, 'lucid_format', { source: coin.replace(/\n {4}/g, '\n'), file: 'src/Token.luc' });
  assert.deepEqual([formatted.ok, formatted.changed, formatted.formatted], [true, true, coin]);
  const counter = '(define-data-var n uint u0)\n(define-public (bump) (begin (var-set n (+ (var-get n) u1)) (ok (var-get n))))\n';
  const converted = await call(docs, 'lucid_from_clarity', { source: counter, name: 'counter', clarity_version: 2 });
  assert.equal(converted.ok, true);
  assert.deepEqual(Object.keys(converted.files).sort(), ['.gitignore', 'lucid.json', 'src/Counter.luc']);
  assert.deepEqual(converted, json(module.call({ name: 'lucid_from_clarity', arguments: { source: counter, name: 'counter', clarity_version: 2 } }).result), 'the page converts otherwise than the module');
  assert.match((await call(docs, 'lucid_from_clarity', { source: counter })).error, /`name` is the contract's deployment name/);
  // A deployed contract: the playground's own tool fetches it, where the user sees it.
  assert.match((await call(docs, 'lucid_from_clarity', { id: FEED })).error, /this page does not fetch deployed contracts: on the playground's page, lucid_playground_import converts one by its id/);
  // The files of a template of `lucidc new`, as the module gives them.
  const made = await call(docs, 'lucid_new', { name: 'vault', template: 'nft' });
  assert.deepEqual(made, json(module.call({ name: 'lucid_new', arguments: { name: 'vault', template: 'nft' } }).result));
  assert.deepEqual(Object.keys(made.files).sort(), ['.gitignore', 'README.md', 'lucid.json', 'src/Collectible.luc', 'src/types/Sale.luc']);
  assert.match((await call(docs, 'lucid_new', { name: 'vault', template: 'erc20' })).error, /unknown template `erc20`: token, nft, marketplace, dao/);
  assert.deepEqual(toHiro, [], 'a page of the documentation asks Hiro\'s API');
  assert.equal(loads(asked, MODULE), 1, 'the module is loaded more than once');

  // 3. The playground's link, from the files converted: opened, a project with those files.
  const files = { 'lucid.json': converted.files['lucid.json'], 'src/Counter.luc': converted.files['src/Counter.luc'] };
  const linked = await call(docs, 'lucid_playground_link', { files, file: 'src/Counter.luc' });
  assert.ok(linked.url.startsWith(`${origin}${BASE}playground/#example=empty&edits=`), linked.url);
  assert.equal(linked.length, linked.url.length - linked.url.indexOf('#'));
  assert.match((await call(docs, 'lucid_playground_link', { files: { 'src/Counter.luc': files['src/Counter.luc'] } })).error, /no lucid\.json: add one that lists the contracts/);
  assert.match((await call(docs, 'lucid_playground_link', { files: { ...files, '../x.luc': '' } })).error, /`\.\.\/x\.luc` is not a path that the playground takes/);
  assert.match((await call(docs, 'lucid_playground_link', { files, file: 'src/Main.luc' })).error, /`file` is one of the paths of `files`/);
  assert.match((await call(docs, 'lucid_playground_link', { files, open: 'x' })).error, /takes no `open`: its arguments are `file`, `files`/);
  let noise = '', seed = 7;
  while (noise.length < 12000) { seed = (seed * 1103515245 + 12345) % 2 ** 31; noise += String.fromCharCode(33 + (seed % 90)); }
  assert.match((await call(docs, 'lucid_playground_link', { files: { ...files, 'notes.md': noise } })).error, /^the link would be [\d,]+ characters, more than 8,000/);
  const { page: playground } = await opened(linked.url.slice(origin.length + BASE.length));
  await playground.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  const shown = await playground.evaluate(() => Object.fromEntries([...window.__playground.files].map(([p, f]) => [p, f.text])));
  assert.deepEqual(shown, files, 'the playground does not show the files of the link');
  assert.equal(await playground.evaluate(() => window.__playground.active), 'src/Counter.luc');
  await playground.context().close();

  // 4. In a frame, the page registers nothing; without WebMCP, nothing, and no error.
  await docs.evaluate(base => new Promise(done => {
    const frame = Object.assign(document.createElement('iframe'), { src: `${base}docs/tour/` });
    frame.addEventListener('load', done, { once: true });
    document.body.append(frame);
  }), BASE);
  const framed = docs.frames().find(f => f.url().endsWith('/docs/tour/'));
  await framed.waitForFunction(() => document.readyState === 'complete');
  assert.deepEqual(await framed.evaluate(() => window.__webmcp.registered), [], 'a page in a frame registers its tools');
  await docs.context().close();
  const { page: plain } = await opened('docs/storage/', { webmcp: false });
  await plain.waitForLoadState('load');
  await plain.context().close();

  // 5. The playground: the tools of every page and those of its project, the module shared.
  const { page, asked: pageAsked } = await opened('playground/#example=token');
  await page.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  await page.waitForFunction(n => window.__webmcp.registered.length === n, defined.tools.length + defined.playground.length);
  const registered = await registeredOn(page);
  assert.deepEqual(registered.map(t => t.name).sort(), [...defined.tools, ...defined.playground].map(t => t.name).sort());
  for (const t of defined.playground) assert.deepEqual(registered.find(r => r.name === t.name), json(t), `${t.name}: other definitions than the module's`);
  assert.deepEqual(defined.playground.map(t => [t.name, t.annotations.readOnlyHint, t.annotations.untrustedContentHint]), [
    ['lucid_playground_read', true, true], ['lucid_playground_open', false, true], ['lucid_playground_import', false, true], ['lucid_playground_own', false, true],
    ['lucid_playground_write_file', false, true], ['lucid_playground_call', false, true], ['lucid_playground_chain', false, false],
  ]);
  assert.equal((await call(page, 'lucid_check', { files: { 'Token.luc': coin } })).ok, true);
  assert.equal(loads(pageAsked, MODULE), 1, 'the tools load a module of their own on the playground');

  // The project read.
  const project = await call(page, 'lucid_playground_read', {});
  assert.deepEqual([project.project, project.open, Object.keys(project.files)], ['Token', 'src/Token.luc', ['lucid.json', 'src/Token.luc']]);
  assert.equal(project.files['src/Token.luc'], await page.locator('.pg-input').inputValue());
  assert.deepEqual(project.contracts[0].functions, ['public fn mint(to: principal, amount: uint): Result<bool, uint>', 'readonly fn count(who: principal): uint', 'readonly fn balance(who: principal): uint']);
  assert.deepEqual([project.ok, project.errors], [true, 0]);
  assert.match((await call(page, 'lucid_playground_read', { all: true })).error, /`lucid_playground_read` takes no `all`/);

  // A file written: the editor on it, the agent's action named with Undo, which takes it back.
  const original = project.files['src/Token.luc'];
  const edited = original.replace('const ZERO_AMOUNT = err(101);', 'const ZERO_AMOUNT = err(101);\n    const LIMIT: uint = 1000;');
  const wrote = await call(page, 'lucid_playground_write_file', { path: 'src/Token.luc', text: edited });
  assert.deepEqual([wrote.path, wrote.created, wrote.ok], ['src/Token.luc', false, true], JSON.stringify(wrote).slice(0, 400));
  assert.equal(await page.locator('.pg-input').inputValue(), edited);
  const notice = page.locator('[data-status] .pg-status__text--agent');
  assert.equal(await notice.textContent(), 'An agent wrote src/Token.luc.');
  assert.equal(await page.locator('[data-status]').getAttribute('role'), 'status');
  assert.equal(await page.locator('[data-status] .pg-status__agent').count(), 1);
  await page.click('[data-status] [data-undo]');
  await page.waitForFunction(text => document.querySelector('.pg-input').value === text, original);
  assert.equal(await page.locator('[data-status] .pg-status__text--agent').count(), 0, 'the notice stays after Undo');
  const created = await call(page, 'lucid_playground_write_file', { path: 'src/Notes.md', text: '# Notes\n' });
  assert.equal(created.created, true);
  assert.equal(await page.evaluate(() => window.__playground.active), 'src/Notes.md');
  assert.equal(await notice.textContent(), 'An agent created src/Notes.md.');
  await page.locator('[data-files] [data-path="src/Notes.md"]').waitFor();
  const broken = await call(page, 'lucid_playground_write_file', { path: 'src/Token.luc', text: original.replace('return ok(true);', 'return okk(true);') });
  assert.deepEqual([broken.ok, broken.errors, broken.diagnostics[0].file], [false, 1, 'src/Token.luc']);
  assert.match((await call(page, 'lucid_playground_call', { contract: 'token', function: 'mint', arguments: [] })).error, /lucidc refused the project/);
  assert.match((await call(page, 'lucid_playground_write_file', { path: '/etc/x.luc', text: '' })).error, /is not a path that the playground takes/);
  assert.match((await call(page, 'lucid_playground_write_file', { path: 'src/X.luc' })).error, /needs `text`/);
  assert.match((await call(page, 'lucid_playground_write_file', { path: 'src/X.luc', text: 3 })).error, /a string, or null to delete it/);
  assert.equal((await call(page, 'lucid_playground_write_file', { path: 'src/Token.luc', text: original })).ok, true);
  // A file deleted, as Delete deletes it, named as the agent's with Undo; lucid.json and a file
  // that the project lacks refused.
  const deleted = await call(page, 'lucid_playground_write_file', { path: 'src/Notes.md', text: null });
  assert.deepEqual([deleted.path, deleted.created, deleted.deleted, deleted.ok], ['src/Notes.md', false, true, true], JSON.stringify(deleted).slice(0, 300));
  assert.equal(await notice.textContent(), 'An agent deleted src/Notes.md.');
  assert.equal(await page.locator('[data-files] [data-path="src/Notes.md"]').count(), 0);
  assert.equal(await page.locator('[data-status] [data-undo]').textContent(), 'Undo');
  await page.click('[data-status] [data-undo]');
  await page.locator('[data-files] [data-path="src/Notes.md"]').waitFor();
  assert.equal((await call(page, 'lucid_playground_read', {})).files['src/Notes.md'], '# Notes\n');
  assert.match((await call(page, 'lucid_playground_write_file', { path: 'lucid.json', text: null })).error, /lucid\.json is the project itself and cannot be deleted/);
  assert.match((await call(page, 'lucid_playground_write_file', { path: 'src/Nothing.luc', text: null })).error, /the project has no `src\/Nothing\.luc`: its files are `lucid\.json`, /);

  // A call on the simnet, as the run panel makes it, once Clarinet has validated the project.
  const minted = await call(page, 'lucid_playground_call', { contract: 'token', function: 'mint', arguments: ["'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5", '100'] });
  assert.deepEqual([minted.call, minted.sender, minted.ok, minted.result], ["mint('ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5, 100)", 'deployer', true, 'ok(true)'], JSON.stringify(minted));
  assert.ok(minted.balances.includes('wallet_1 +100 token'), JSON.stringify(minted.balances));
  assert.match(minted.cost, /^runtime /);
  assert.equal(await page.locator('[data-run] [data-log] > li').first().locator('.pg-log__call').textContent(), "mint('ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5, 100)");
  assert.equal(await page.locator('[data-run] [data-fn]').inputValue(), 'mint');
  assert.equal(await notice.textContent(), 'An agent called mint on token: ok(true).');
  const refused = await call(page, 'lucid_playground_call', { contract: 'token', function: 'mint', arguments: ["'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5", '5'], sender: 'wallet_1' });
  assert.deepEqual([refused.ok, refused.result, refused.named], [false, 'err(100)', ['OWNER_ONLY']], JSON.stringify(refused));
  assert.equal(await notice.textContent(), 'An agent called mint on token: err(100).');
  const balance = await call(page, 'lucid_playground_call', { contract: 'token', function: 'balance', arguments: ["'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5"] });
  assert.equal(balance.result, '100');
  assert.match((await call(page, 'lucid_playground_call', { contract: 'token', function: 'burn' })).error, /no public or read-only function `burn`: call one of `mint`, `count`, `balance`/);
  assert.match((await call(page, 'lucid_playground_call', { contract: 'token', function: 'balance', arguments: ['100'] })).error, /^argument 1, `who: principal`: /);
  assert.match((await call(page, 'lucid_playground_call', { contract: 'token', function: 'balance', arguments: [] })).error, /`balance` takes 1 argument, `who: principal`/);
  assert.match((await call(page, 'lucid_playground_call', { contract: 'vault', function: 'balance' })).error, /no contract `vault` deployed: call one of `token`/);
  assert.match((await call(page, 'lucid_playground_call', { contract: 'token', function: 'count', arguments: ["'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5"], sender: 'alice' })).error, /`alice` is not a sender of the simnet/);

  // The chain advanced, as Advance does, then reset, as Reset chain does: the calls forgotten.
  const height = await page.evaluate(() => window.__playground.simnet.stacksBlockHeight);
  const advanced = await call(page, 'lucid_playground_chain', { advance: 3 });
  assert.equal(advanced.block, height + 3, JSON.stringify(advanced));
  assert.ok(Number.isInteger(advanced.bitcoin_block));
  assert.match(await page.locator('[data-run] [data-log] > li').first().textContent(), /^Advanced 3 blocks: block /);
  assert.equal(await notice.textContent(), `An agent advanced the chain by 3 blocks, to block ${height + 3}.`);
  assert.match((await call(page, 'lucid_playground_chain', {})).error, /give `reset: true` or `advance: N`, one per call/);
  assert.match((await call(page, 'lucid_playground_chain', { reset: true, advance: 1 })).error, /one per call/);
  assert.match((await call(page, 'lucid_playground_chain', { advance: 0 })).error, /from 1 to 1,000/);
  assert.match((await call(page, 'lucid_playground_chain', { reset: false })).error, /`reset` is true/);
  const reset = await call(page, 'lucid_playground_chain', { reset: true });
  assert.ok(Number.isInteger(reset.block) && Number.isInteger(reset.bitcoin_block), JSON.stringify(reset));
  assert.equal(await page.locator('[data-run] [data-log] > li').count(), 0);
  assert.match(await page.locator('[data-run] [data-said]').textContent(), /^Chain reset/);
  assert.equal(await notice.textContent(), 'An agent reset the chain.');
  assert.equal((await call(page, 'lucid_playground_call', { contract: 'token', function: 'balance', arguments: ["'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5"] })).result, '0');

  // 6. A project opened as the select opens it: a template, the example shown before kept as its
  // draft and given back by Back to; then a new empty project, and one of the files given, among the
  // visitor's projects. The refusals say what to give.
  const draft = await call(page, 'lucid_playground_read', {});
  const nft = await call(page, 'lucid_playground_open', { template: 'nft' });
  assert.deepEqual([nft.project, nft.open, Object.keys(nft.files).sort()], ['Collectible — NFT', 'src/Collectible.luc', ['lucid.json', 'src/Collectible.luc', 'src/types/Sale.luc']], JSON.stringify(nft).slice(0, 300));
  await page.waitForFunction(() => location.hash === '#template=nft');
  assert.equal(await notice.textContent(), 'An agent opened Collectible — NFT.');
  assert.equal(await page.locator('[data-status] [data-undo]').textContent(), 'Back to Token');
  await page.click('[data-status] [data-undo]');
  await page.waitForFunction(() => window.__playground.example.key === 'example=token');
  assert.deepEqual((await call(page, 'lucid_playground_read', {})).files, draft.files, 'the draft of the example shown before is not kept');
  const fallback = await call(page, 'lucid_playground_open', { example: 'fallback' });
  assert.equal(fallback.open, 'src/Fallback.luc');
  const empty = await call(page, 'lucid_playground_open', {});
  assert.deepEqual([empty.project, Object.keys(empty.files)], ['Empty project', ['lucid.json', 'src/Main.luc']]);
  assert.equal(await notice.textContent(), 'An agent opened a new project, Empty project.');
  assert.equal(await page.locator('[data-status] [data-undo]').textContent(), 'Back to Fallback');
  const vaultFiles = { 'lucid.json': '{\n  "contracts": [\n    { "name": "vault", "source": "src/Vault.luc" }\n  ]\n}\n', 'src/Vault.luc': 'contract Vault {\n    readonly fn one(): uint {\n        return 1;\n    }\n}\n', 'NOTES.md': '# Vault\n' };
  const vault = await call(page, 'lucid_playground_open', { files: vaultFiles, file: 'src/Vault.luc', name: 'Vault' });
  assert.deepEqual([vault.project, vault.open, vault.files, vault.ok], ['Vault', 'src/Vault.luc', vaultFiles, true], JSON.stringify(vault).slice(0, 400));
  assert.deepEqual(vault.contracts.map(c => c.name), ['vault']);
  assert.deepEqual(await page.locator('#pg-example optgroup[label="Your projects"] option').allTextContents(), ['Empty project', 'Vault']);
  for (const [input, said] of [
    [{ template: 'nft', example: 'token' }, /give one of `template`, `example` and `files`, not `template`, `example`/],
    [{ template: 'erc20' }, /the playground has no template `erc20`: give one of `token`, `nft`, `marketplace`, `dao`/],
    [{ example: 'token', name: 'Mine' }, /`name` names a new project, empty or of `files`/],
    [{ file: 'src/A.luc' }, /`file` goes with `files`/],
    [{ files: { 'src/A.luc': '' } }, /`files` has no lucid\.json/],
    [{ files: { 'lucid.json': '{}', '../A.luc': '' } }, /`\.\.\/A\.luc` is not a path that the playground takes/],
    [{ files: { 'lucid.json': '{}' }, file: 'src/A.luc' }, /`file` is one of the paths of `files`: `lucid\.json`/],
    [{ name: ' ' }, /`name` is the name of the new project, 1 to 60 characters/],
    [{ open: 'x' }, /`lucid_playground_open` takes no `open`/],
  ]) assert.match((await call(page, 'lucid_playground_open', input)).error, said, JSON.stringify(input));

  // 7. A deployed contract imported from Hiro's API, answered by the routes: refused before the
  // network, refused by it, then converted, called from Lucid and added, each as its form does.
  const importing = input => call(page, 'lucid_playground_import', input);
  for (const [input, said] of [
    [{ id: 'nothing', mode: 'convert' }, /`nothing` is not the id of a deployed contract: give `SP….name`/],
    [{ id: FEED, mode: 'copy' }, /`mode` is `convert`, to convert `id` to Lucid in a new project, `call`, .*, or `into`, to convert `ids` to Lucid in the project open at their ids$/],
    [{ mode: 'convert' }, /^`mode: "convert"` needs `id`, the id of a deployed contract/],
    [{ id: FEED }, /needs `mode`/],
    [{ id: 'SP000000000000000000002Q6VF78.pox-4', mode: 'dependency' }, /is known to the compiler, and Clarinet provides it: a source imports it with no dependency; lucid_docs_search finds how, or `mode: "convert"` converts it to Lucid/],
  ]) assert.match((await importing(input)).error, said, JSON.stringify(input));
  assert.deepEqual(toHiro, [], 'a refusal before the network asks Hiro\'s API');
  assert.match((await importing({ id: 'ST3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZPXDPX6Y.nowhere', mode: 'call' })).error, /is not deployed: https:\/\/api\.testnet\.hiro\.so does not have it: check the contract's address and name, and its network/);
  assert.equal(await page.locator('[data-status]').getAttribute('data-tone'), 'error');
  unplugged = /price-feed/;
  assert.match((await importing({ id: FEED, mode: 'dependency' })).error, /^api\.hiro\.so could not be reached: this browser is offline, or it refused the answer: ask the user whether the browser is online, then call again$/);
  unplugged = null;
  limited = /price-feed/;
  assert.match((await importing({ id: FEED, mode: 'convert' })).error, /too many requests \(HTTP 429\): wait a minute, then call lucid_playground_import again$/);
  limited = null;
  assert.equal((await call(page, 'lucid_playground_read', {})).project, 'Vault', 'a refused import left the project');
  // Its progress said as the agent's, the ring pulsing, with Cancel, which the agent is told of.
  let letGo = holding(/interface\/SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\/price-feed/);
  const cancelled = importing({ id: FEED, mode: 'dependency' });
  await page.waitForFunction(() => /^An agent is fetching price-feed…$/.test(document.querySelector('[data-status] .pg-status__text').textContent));
  assert.equal(await page.locator('[data-status] .pg-status__agent--busy').count(), 1);
  assert.equal(await page.locator('[data-status] .pg-status__text--agent').count(), 0, 'the line is lit before the import ends');
  assert.match((await call(page, 'lucid_playground_write_file', { path: 'NOTES.md', text: '' })).error, /fetching or converting a contract: wait for it to end/);
  await page.click('[data-status] [data-undo]');
  assert.match((await cancelled).error, /^the import stopped, and nothing changed: the user cancelled it/);
  letGo();
  held = null;
  // Added to the project open, with Undo.
  const added = await importing({ id: FEED, mode: 'dependency' });
  assert.ok(added.files[`deps/${FEED}.clar`] === deployedHere[FEED].source, JSON.stringify(Object.keys(added.files ?? {})));
  assert.match(added.files['lucid.json'], /"dependencies": \[/);
  assert.equal(added.message, `An agent added ${FEED}.`);
  assert.equal(await notice.textContent(), 'An agent added price-feed.');
  assert.equal(await page.locator('[data-status] [data-undo]').textContent(), 'Undo');
  assert.match((await importing({ id: FEED, mode: 'dependency' })).error, /is already a dependency; .*: lucid_playground_read lists it among the contracts/);
  await page.click('[data-status] [data-undo]');
  await page.waitForFunction(() => !window.__playground.files.has('lucid.json') || !/dependencies/.test(window.__playground.files.get('lucid.json').text));
  // Called from Lucid: a new project named after it, with the contracts that it names.
  const called = await importing({ id: ORACLE, mode: 'call' });
  assert.equal(called.project, 'price-oracle');
  assert.ok(called.files[`deps/${FEED}.clar`] && called.files[`deps/${ORACLE}.clar`], JSON.stringify(Object.keys(called.files)));
  assert.equal(called.message, `An agent fetched ${ORACLE} and 1 contract that it names, to call it from Lucid.`);
  assert.equal(await page.locator('[data-status] [data-undo]').textContent(), 'Back to Vault');
  // Made yours (step 22f): refused while the oracle is Clarity, with what to do; once the user
  // converts both at their ids, both made yours, with Undo; the feed alone, a copy, its original
  // kept for the oracle at its id, which names it; the feed again, the copy already.
  const owning = input => call(page, 'lucid_playground_own', input);
  for (const [input, said] of [
    [{ ids: [ORACLE] }, /^`SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\.price-oracle` is a Clarity dependency of lucid\.json: convert it into the project first, which the user does with Convert to Lucid, In this project, on its file, then make it yours$/],
    [{ ids: [`${FEED}s`] }, /^`SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\.price-feeds` is not a contract of lucid\.json: lucid_playground_own makes yours a contract that the project holds in Lucid at its id; the user's Convert to Lucid, In this project, on its file converts a dependency there$/],
    [{ ids: [] }, /^`ids` is a list of ids/],
    [{}, /needs `ids`/],
    [{ ids: [FEED], all: true }, /`lucid_playground_own` takes no `all`/],
  ]) assert.match((await owning(input)).error, said, JSON.stringify(input));
  assert.equal(await notice.textContent(), 'An agent could not make price-feeds yours: price-feeds is not a contract of lucid.json: Make it mine makes yours a contract that the project holds in Lucid at its id; Convert to Lucid, In this project, on its file converts a dependency there.');
  // Converted into the project open at their ids (step 23c), as Convert all to Lucid converts
  // them: refused before the network with what to give; then the feed and the oracle, the oracle,
  // which uses the feed, converted first, as the agent's with Undo, which gives the project back;
  // the files those that Convert all to Lucid writes, below.
  const calledFiles = (await call(page, 'lucid_playground_read', {})).files;
  const fetchedBefore = toHiro.length;
  for (const [input, said] of [
    [{ mode: 'into', id: FEED }, /^`mode: "into"` takes `ids`, a list, `\["SP….name"\]`, for one contract as for several; `id` goes with `convert`, `call` and `dependency`$/],
    [{ mode: 'into' }, /^`mode: "into"` needs `ids`, the ids of the deployed contracts to convert into the project open/],
    [{ mode: 'call', ids: [FEED] }, /^`ids` goes with `mode: "into"`; `call` takes one `id`$/],
    [{ mode: 'into', ids: [] }, /^`ids` is a list of ids/],
    [{ mode: 'into', ids: [FEED, 'nothing'] }, /^`nothing` is not the id of a deployed contract/],
    [{ mode: 'into', ids: [FEED, 'SP000000000000000000002Q6VF78.pox-4'] }, /^`SP000000000000000000002Q6VF78\.pox-4` is deployed by Clarinet at its id, where its Lucid cannot stand: convert it to a new project, with `mode: "convert"`$/],
  ]) assert.match((await importing(input)).error, said, JSON.stringify(input));
  assert.equal(toHiro.length, fetchedBefore, 'a refusal before the network asks Hiro\'s API');
  assert.deepEqual((await call(page, 'lucid_playground_read', {})).files, calledFiles, 'a refused conversion changed the project');
  const into = await importing({ mode: 'into', ids: [FEED, ORACLE, FEED] });
  assert.match(into.message ?? '', new RegExp(`^An agent converted ${ORACLE.replace('.', '\\.')} and ${FEED.replace('.', '\\.')} at their ids: \\d+ definitions, same interfaces$`), JSON.stringify(into).slice(0, 400));
  assert.ok(['PriceFeed', 'PriceOracle'].every(n => Object.entries(into.files).some(([path, text]) => path.endsWith(`/${n}.luc`) && text.startsWith(`// Imported from ${ADDRESS}.`))), JSON.stringify(Object.keys(into.files)));
  assert.ok(!into.files[`deps/${FEED}.clar`] && !into.files[`deps/${ORACLE}.clar`], JSON.stringify(Object.keys(into.files)));
  assert.match(await notice.textContent(), /^An agent converted price-oracle and price-feed at their ids: \d+ definitions, same interfaces/);
  assert.equal(await page.locator('[data-status] [data-undo]').textContent(), 'Undo');
  await page.click('[data-status] [data-undo]');
  assert.deepEqual((await call(page, 'lucid_playground_read', {})).files, calledFiles, 'Undo does not give the project back');
  await page.click('[data-files] [data-convert-all]');
  await page.waitForFunction(() => /^(Converted|Not converted)/.test(document.querySelector('[data-status]').textContent), null, { timeout: 60000 });
  const atIds = (await call(page, 'lucid_playground_read', {})).files;
  assert.deepEqual(into.files, atIds, 'the agent\'s conversion is not that of Convert all to Lucid');
  const owned = await owning({ ids: [FEED, ORACLE] });
  assert.deepEqual(owned.made, [{ id: FEED, name: 'price-feed', source: 'src/PriceFeed.luc', already: false }, { id: ORACLE, name: 'price-oracle', source: 'src/PriceOracle.luc', already: false }]);
  assert.deepEqual([owned.kept, owned.notes], [[], []]);
  assert.equal(owned.message, 'An agent made price-feed and price-oracle yours.');
  assert.ok(owned.files['src/PriceFeed.luc'] && !owned.files['deps/PriceFeed.luc'] && /"name": "price-feed"/.test(owned.files['lucid.json']), JSON.stringify(Object.keys(owned.files)));
  assert.equal(await page.locator('[data-status] .pg-status__text--agent').count(), 1);
  await page.click('[data-status] [data-undo]');
  assert.deepEqual((await call(page, 'lucid_playground_read', {})).files, atIds, 'Undo does not give the project back');
  const feedOwned = await owning({ ids: [FEED] });
  assert.deepEqual([feedOwned.made, feedOwned.kept], [[{ id: FEED, name: 'price-feed', source: 'src/PriceFeed.luc', already: false }], [{ id: FEED, named_by: [ORACLE] }]]);
  assert.equal(feedOwned.message, `An agent made price-feed yours; the original stays at its id, named by ${ORACLE}.`);
  assert.equal(await notice.textContent(), 'An agent made price-feed yours; the original stays at its id, named by price-oracle.');
  assert.ok(feedOwned.files['src/PriceFeed.luc'] && feedOwned.files['deps/PriceFeed.luc'], JSON.stringify(Object.keys(feedOwned.files)));
  const again = await owning({ ids: [FEED] });
  assert.deepEqual([again.made, again.kept], [[{ id: FEED, name: 'price-feed', source: 'src/PriceFeed.luc', already: true }], [{ id: FEED, named_by: [ORACLE] }]]);
  assert.equal(again.message, `An agent made price-feed yours: src/PriceFeed.luc is its copy already; the original stays at its id, named by ${ORACLE}.`);
  // Converted to Lucid: a new project, the original beside it, the same interface.
  const convertedFeed = await importing({ id: FEED, mode: 'convert' });
  assert.equal(convertedFeed.project, 'price-feed');
  assert.match(convertedFeed.files['src/PriceFeed.luc'], /^\/\/ Imported from SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\.price-feed\.\n/);
  assert.equal(convertedFeed.files[`deps/${FEED}.clar`], deployedHere[FEED].source);
  assert.match(convertedFeed.message, /^An agent converted SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\.price-feed: \d+ definitions, same interface/);
  assert.equal(await page.locator('[data-status] [data-undo]').textContent(), 'Back to price-oracle');
  assert.equal(await page.locator('[data-status] .pg-status__text--agent').count(), 1);
  assert.ok(toHiro.every(u => HIRO.test(u)) && toHiro.length > 0);
  await page.context().close();

  assert.deepEqual(errors, [], 'errors in the page');
  assert.deepEqual(outside, [], 'requests outside the site and Hiro\'s API');
  console.log(`webmcp: ${defined.tools.length} tools on a page of the documentation, as the module defines them, nothing loaded to register them, the module and the documentation loaded once at the first call; a search, a section, a check with and without an error, a format and a conversion as the module gives them, refusals that say what to give; the playground's link of the files converted (${linked.length.toLocaleString('en')} characters) opened as a project with those files, a link past 8,000 characters refused; nothing registered in a frame nor without WebMCP · on the playground, ${defined.playground.length} more, the module shared: the project read, a file written, shown and named with Undo, undone, one created, one deleted and undone, a compile error given back, mint and balance called once Clarinet validated the project, an err by its constant, the chain advanced and reset; a template, an example, an empty project and one of files given opened, the project before given back by Back to; a deployed contract added, called and converted through routes (${toHiro.length} requests to Hiro's API answered), cancelled, refused by a 404, the network, a 429 and the compiler, each refusal saying what to do; two converted into the project at their ids as Convert all to Lucid converts them, with Undo, and refused with what to give; two contracts at their ids made yours, with Undo, refused while Clarity and when not in the project, one alone, its original kept, then the copy already`);
} finally {
  await browser.close();
  server.close();
}
