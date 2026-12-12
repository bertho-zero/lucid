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
// On the playground: those tools and the four of its project, the module of the page shared with
// them. The project read; a file written, then created, shown in the editor and named on the
// message line as the agent's, undone by its Undo; a compile error given back; a function called
// once Clarinet has validated the project, the run panel showing the call, an `err` by its
// constant; the chain reset. No request leaves the site, and the page throws no error.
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

const browser = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : { channel: 'chrome' });
const outside = [], errors = [];
// A page in a context of its own, with WebMCP or without, each request of the site counted.
async function opened(path, { webmcp = true } = {}) {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  if (webmcp) await context.addInitScript(fake);
  const page = await context.newPage();
  const asked = [];
  page.on('request', r => (r.url().startsWith(origin) ? asked.push(new URL(r.url()).pathname) : outside.push(r.url())));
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
  assert.deepEqual(defined.tools.map(t => t.name), ['lucid_docs_search', 'lucid_docs_read', 'lucid_check', 'lucid_format', 'lucid_from_clarity', 'lucid_playground_link']);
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
  assert.match((await call(docs, 'lucid_from_clarity', { source: counter })).error, /needs `name`/);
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
    ['lucid_playground_read', true, true], ['lucid_playground_write_file', false, true], ['lucid_playground_call', false, true], ['lucid_playground_reset', false, false],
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
  assert.equal((await call(page, 'lucid_playground_write_file', { path: 'src/Token.luc', text: original })).ok, true);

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

  // The chain reset, as Reset chain does: the calls forgotten.
  const reset = await call(page, 'lucid_playground_reset', {});
  assert.ok(Number.isInteger(reset.block), JSON.stringify(reset));
  assert.equal(await page.locator('[data-run] [data-log] > li').count(), 0);
  assert.match(await page.locator('[data-run] [data-said]').textContent(), /^Chain reset/);
  assert.equal(await notice.textContent(), 'An agent reset the chain.');
  assert.equal((await call(page, 'lucid_playground_call', { contract: 'token', function: 'balance', arguments: ["'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5"] })).result, '0');
  await page.context().close();

  assert.deepEqual(errors, [], 'errors in the page');
  assert.deepEqual(outside, [], 'requests outside the site');
  console.log(`webmcp: ${defined.tools.length} tools on a page of the documentation, as the module defines them, nothing loaded to register them, the module and the documentation loaded once at the first call; a search, a section, a check with and without an error, a format and a conversion as the module gives them, refusals that say what to give; the playground's link of the files converted (${linked.length.toLocaleString('en')} characters) opened as a project with those files, a link past 8,000 characters refused; nothing registered in a frame nor without WebMCP · on the playground, ${defined.playground.length} more, the module shared: the project read, a file written, shown and named with Undo, undone, one created, a compile error given back, mint and balance called once Clarinet validated the project, an err by its constant, the chain reset`);
} finally {
  await browser.close();
  server.close();
}
