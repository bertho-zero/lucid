// The playground in a browser, on the built site (site/dist): every example compiles to the Clarity
// of examples/clarity/, while the Clarinet SDK loads by itself; an error is underlined at its range
// and listed; a link with the source reopens it; the SDK validates the token with no click, runs a
// public and a read-only function, and refuses what only Clarinet refuses; a failed load says so
// and a retry loads it; under save-data, nothing loads until the button.
// Prints what it measured: the loads, a compilation, the validation, a call.
//
// Usage: node tests/playground.mjs   (after npm run build; CHROME: the browser to drive, by
// default the Chrome that Playwright finds as the channel "chrome")
import assert from 'node:assert/strict';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { dirname, extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { deflateRawSync } from 'node:zlib';
import { chromium } from 'playwright-core';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(site, '..');
const dist = join(site, 'dist');
const BASE = '/lucid/';
assert.ok(existsSync(join(dist, 'playground', 'index.html')), 'site/dist has no playground: run npm run build first');

// The built site under its base, as GitHub Pages serves it.
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.woff2': 'font/woff2', '.txt': 'text/plain; charset=utf-8', '.xml': 'application/xml' };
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

const browser = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : { channel: 'chrome' });
const outside = [];
const errors = [];
try {
  const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
  page.on('request', r => { if (!r.url().startsWith(origin)) outside.push(r.url()); });
  page.on('pageerror', e => errors.push(e.message));
  // The SDK's WebAssembly module is held back until the editor and the compiler have been used,
  // to show that they work while it loads.
  let release, asked = false;
  const gate = new Promise(done => (release = done));
  await page.route('**/clarinet_sdk_bg*.wasm', async route => { asked = true; await gate; await route.continue(); });
  const started = Date.now();
  await page.goto(`${origin}${BASE}playground/`);
  const lucid = page.locator('[data-lucid]');
  const clarinet = page.locator('[data-clarinet]');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor({ timeout: 30000 });
  const ready = Date.now() - started;
  // Nobody clicks: the SDK starts loading by itself once the page has compiled.
  await page.waitForFunction(() => window.__playground.sdkStatus === 'loading');
  assert.match(await clarinet.textContent(), /Loading Clarinet/);
  assert.equal(await page.locator('[data-run] button').count(), 0, 'a button in the run panel while Clarinet loads by itself');

  // 1–2. Every example: its Clarity is that of examples/clarity/, dependencies included.
  const slugs = await page.locator('#pg-example option').evaluateAll(os => os.map(o => o.value));
  for (const slug of slugs) {
    await page.selectOption('#pg-example', slug);
    await lucid.and(page.locator('[data-state="ok"]')).waitFor();
    const out = await page.evaluate(() => window.__playground.out);
    assert.ok(out.contracts.length, `${slug}: no contract`);
    for (const c of out.contracts) {
      assert.equal(c.clarity, readFileSync(join(repo, 'examples', 'clarity', `${c.name}.clar`), 'utf8'), `${slug}: the Clarity of ${c.name} differs from examples/clarity/`);
    }
    const shown = await page.locator('[data-out-code]').textContent();
    assert.equal(shown, out.contracts[0].clarity, `${slug}: the Clarity pane does not show the compiled Clarity`);
  }
  // The highlighting of each keystroke, on the largest example: Shiki on the whole source.
  await page.selectOption('#pg-example', 'collectible');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();
  await page.locator('textarea').focus();
  await page.keyboard.press('Control+End');
  const strokes = [];
  for (const ch of '// a comment typed') {
    await page.keyboard.type(ch);
    strokes.push(await page.evaluate(() => window.__playground.timings.highlight));
  }
  strokes.sort((a, b) => a - b);
  await page.selectOption('#pg-example', 'token');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();

  // 3. An error, at its range in the editor and in the list; the link keeps the source.
  const source = await page.locator('textarea').inputValue();
  const broken = source.replace('require(amount > 0, ZERO_AMOUNT);', 'require(amont > 0, ZERO_AMOUNT);');
  assert.notEqual(broken, source, 'the token example changed: update tests/playground.mjs');
  const line = broken.split('\n').findIndex(l => l.includes('amont')) + 1;
  const column = broken.split('\n')[line - 1].indexOf('amont') + 1;
  await page.locator('textarea').fill(broken);
  await lucid.and(page.locator('[data-state="error"]')).waitFor();
  const mark = page.locator('.pg-layer .pg-mark--error').first();
  assert.equal(await mark.textContent(), 'amont', 'the error is not underlined on `amont`');
  const markLine = await mark.evaluate(m => {
    const range = document.createRange();
    range.setStart(m.closest('.pg-layer'), 0);
    range.setEnd(m, 0);
    return range.toString().split('\n').length;
  });
  assert.equal(markLine, line, 'the underline is not on the line of the error');
  const problem = page.locator('[data-problems] li').first();
  assert.match(await problem.textContent(), new RegExp(`Token\\.luc:${line}:${column}`), 'the list does not give the place of the error');
  assert.match(await problem.textContent(), /amont/);
  await page.waitForFunction(() => location.hash.includes('files='));
  const link = page.url();
  const again = await (await browser.newContext()).newPage();
  await again.goto(link);
  await again.locator('[data-lucid][data-state="error"]').waitFor();
  assert.equal(await again.locator('textarea').inputValue(), broken, 'the link does not reopen the source');
  await again.context().close();

  // 3b. The files an example imports have their own tab: an error in one is listed with its
  // file, underlined in its tab and marked on it; the list switches to it; the link keeps every
  // edited file; a link of the first playground, with the main source only, still opens.
  await page.selectOption('#pg-example', 'collectible');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();
  const tabs = page.locator('[data-src-tabs] [role="tab"]');
  assert.deepEqual(await tabs.allTextContents(), ['Collectible.luc', 'types/Sale.luc']);
  const sale = readFileSync(join(repo, 'examples', 'types', 'Sale.luc'), 'utf8');
  await page.click('[data-src-tabs] [data-path="types/Sale.luc"]');
  assert.equal(await page.locator('[data-path="types/Sale.luc"]').getAttribute('aria-selected'), 'true');
  assert.equal(await page.locator('textarea').inputValue(), sale);
  const brokenSale = sale.replace('revision: uint,', 'revision uint,');
  assert.notEqual(brokenSale, sale, 'types/Sale.luc changed: update tests/playground.mjs');
  const saleLine = brokenSale.split('\n').findIndex(l => l.includes('revision uint,')) + 1;
  const saleColumn = brokenSale.split('\n')[saleLine - 1].indexOf('uint') + 1;
  await page.locator('textarea').fill(brokenSale);
  await lucid.and(page.locator('[data-state="error"]')).waitFor();
  const saleProblem = page.locator('[data-problems] li', { hasText: `types/Sale.luc:${saleLine}:${saleColumn}` });
  assert.equal(await saleProblem.count(), 1, 'the error of types/Sale.luc is not listed with its file');
  assert.equal(await page.locator('.pg-layer .pg-mark--error').first().textContent(), 'uint', 'the error is not underlined in its tab');
  assert.equal(await page.locator('[data-path="types/Sale.luc"] .pg-tab__mark').count(), 1, 'the tab of the file has no error mark');
  assert.equal(await page.locator('[data-path="Collectible.luc"] .pg-tab__mark').count(), 0);
  // The keyboard moves between the tabs.
  await page.locator('[data-path="types/Sale.luc"]').focus();
  await page.keyboard.press('ArrowLeft');
  assert.equal(await page.locator('[data-path="Collectible.luc"]').getAttribute('aria-selected'), 'true');
  const main = readFileSync(join(repo, 'examples', 'Collectible.luc'), 'utf8');
  assert.equal(await page.locator('textarea').inputValue(), main);
  // From the main file, the problem opens its file and selects its range.
  await saleProblem.locator('button').click();
  assert.equal(await page.locator('[data-path="types/Sale.luc"]').getAttribute('aria-selected'), 'true', 'the problem does not open its file');
  assert.equal(await page.locator('textarea').evaluate(t => t.value.slice(t.selectionStart, t.selectionEnd)), 'uint');
  // Both files edited, then the link.
  await page.click('[data-src-tabs] [data-path="Collectible.luc"]');
  const editedMain = main.replace(/\n$/, '\n// edited in the playground\n');
  await page.locator('textarea').fill(editedMain);
  await page.waitForFunction(() => location.hash.includes('files='));
  await page.waitForTimeout(400);
  const both = await (await browser.newContext()).newPage();
  await both.goto(page.url());
  await both.locator('[data-lucid][data-state="error"]').waitFor();
  assert.equal(await both.locator('textarea').inputValue(), editedMain, 'the link does not keep the main file');
  await both.click('[data-src-tabs] [data-path="types/Sale.luc"]');
  assert.equal(await both.locator('textarea').inputValue(), brokenSale, 'the link does not keep the imported file');
  await both.context().close();
  const old = await (await browser.newContext()).newPage();
  const tokenEdited = source.replace('require(amount > 0, ZERO_AMOUNT);', 'require(amount >= 1, ZERO_AMOUNT);');
  const b64url = buf => buf.toString('base64').replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  await old.goto(`${origin}${BASE}playground/#example=token&source=${b64url(deflateRawSync(Buffer.from(tokenEdited)))}`);
  await old.locator('[data-lucid][data-state="ok"]').waitFor();
  assert.equal(await old.locator('textarea').inputValue(), tokenEdited, 'an old link with the main source does not open');
  await old.context().close();
  await page.selectOption('#pg-example', 'token');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();

  // All of the above happened while the SDK was loading.
  assert.ok(asked, 'the SDK was not requested by itself');
  assert.equal(await page.evaluate(() => window.__playground.sdkStatus), 'loading');
  assert.match(await clarinet.textContent(), /Loading Clarinet/);

  // 4. Validation by the Clarinet SDK when it arrives, with no click, then calls.
  await page.click('[data-reset]');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();
  release();
  await clarinet.and(page.locator('[data-state="ok"]')).waitFor({ timeout: 120000 });
  assert.match(await clarinet.textContent(), /Validated by Clarinet/);
  const callWith = async (fn, args, sender = 'deployer') => {
    await page.selectOption('[data-fn]', fn);
    for (const [i, v] of args.entries()) await page.fill(`[data-arg="${i}"]`, v);
    await page.selectOption('[data-sender]', { label: sender });
    const before = await page.locator('[data-log] > li').count();
    await page.click('[data-call] button[type="submit"]');
    await page.locator('[data-log] > li').nth(before).waitFor();
    return page.locator('[data-log] > li').first();
  };
  const wallet = 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5';
  const minted = await callWith('mint', [`'${wallet}`, 'u100']);
  assert.equal(await minted.locator('.pg-log__result').textContent(), '(ok true)');
  assert.match(await minted.textContent(), /ft_mint_event/);
  const read = await callWith('balance', [`'${wallet}`]);
  assert.equal(await read.locator('.pg-log__result').textContent(), 'u100');
  const refused = await callWith('mint', [`'${wallet}`, 'u100'], 'wallet_1');
  assert.equal(await refused.locator('.pg-log__result').textContent(), '(err u100)');

  // What only Clarinet refuses (a function that calls itself) is validated again on the change,
  // and refused.
  const recursive = source.replace(/\n\}\s*$/, '\n\n    private fn count_down(n: uint): uint {\n        if n == 0 {\n            return 0;\n        }\n        return count_down(n - 1);\n    }\n}\n');
  await page.locator('textarea').fill(recursive);
  await clarinet.and(page.locator('[data-state="error"]')).waitFor({ timeout: 30000 });
  assert.equal(await lucid.getAttribute('data-state'), 'ok', 'lucidc should compile the recursive function');
  assert.match(await page.locator('[data-problems]').textContent(), /interdependent functions/);

  // 5. A load that fails says so, and a retry loads it.
  const failing = await (await browser.newContext()).newPage();
  let failures = 0;
  await failing.route('**/clarinet_sdk_bg*.wasm', route => (failures++ === 0 ? route.abort('internetdisconnected') : route.continue()));
  await failing.goto(`${origin}${BASE}playground/`);
  await failing.locator('[data-clarinet]', { hasText: 'Not validated: Clarinet could not be loaded' }).waitFor({ timeout: 60000 });
  assert.match(await failing.locator('[data-run]').textContent(), /could not be loaded/);
  await failing.click('[data-run] [data-load]');
  await failing.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await failing.context().close();

  // 6. A visitor who asks to save data loads nothing until the button.
  const saver = await (await browser.newContext()).newPage();
  await saver.addInitScript(() => Object.defineProperty(Navigator.prototype, 'connection', { configurable: true, get: () => ({ saveData: true }) }));
  const sdkRequests = [];
  saver.on('request', r => { if (/clarinet_sdk_bg/.test(r.url())) sdkRequests.push(r.url()); });
  await saver.goto(`${origin}${BASE}playground/`);
  await saver.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  await saver.waitForTimeout(3000);
  assert.deepEqual(sdkRequests, [], 'the SDK loaded although the browser asks to save data');
  assert.equal(await saver.evaluate(() => window.__playground.sdkStatus), 'save-data');
  const load = saver.locator('[data-run] [data-load]');
  assert.match(await load.textContent(), /^Load Clarinet \([\d.]+ MB\)$/);
  assert.match(await saver.locator('[data-run]').textContent(), /save data/);
  await load.click();
  await saver.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  assert.equal(sdkRequests.length, 1);
  const sdkLoad = await saver.evaluate(() => window.__playground.timings.sdkLoad);
  await saver.context().close();

  const timings = await page.evaluate(() => window.__playground.timings);
  assert.deepEqual(errors, [], 'errors in the page');
  assert.deepEqual(outside, [], 'requests outside the site');
  const t = v => `${Math.round(v)} ms`;
  console.log(`playground: ${slugs.length} examples compiled to the Clarity of examples/clarity/; an error underlined at Token.luc:${line}:${column} and reopened from its link; Collectible's types/Sale.luc in its tab, its error listed, marked, opened from the list, both files kept by the link, an old link opened; ` +
    `the SDK loaded by itself while they compiled, then the token validated with no click, mint, balance and a refused mint called, a recursion refused by Clarinet; a failed load retried; nothing loaded under save-data until the button · ready in ${t(ready)} (compiler and data ${t(timings.load)}), ` +
    `a compilation ${timings.compile.toFixed(1)} ms, a keystroke highlighted in ${strokes[strokes.length >> 1].toFixed(1)} ms (median, ${strokes.at(-1).toFixed(1)} at most, Collectible), the SDK loaded in ${t(sdkLoad)} (on the button, nothing held back), a validation ${t(timings.validations.find(v => v.accepted).took)} (deployment of the SIP traits and the token in a new simnet)`);
} finally {
  await browser.close();
  server.close();
}
