// The playground in a browser, on the built site (site/dist): a project built in the page as
// `lucidc build` builds it (v0.16, step 16b-2). Every example, the templates of `lucidc new`
// included, named in two groups, opens with its files, its manifest without `deny_warnings`, and
// builds to the Clarity of examples/clarity/, while Clarinet's check loads by itself; an error is
// underlined at its range and listed with its file, in a contract, in a module and in lucid.json;
// a warning is listed and the build goes on, unless lucid.json denies warnings; New contract adds
// its entry to lucid.json, a contract written by hand is offered to it, a file is renamed and
// deleted with the manifest, a test file in the `tests` of its contract; links open in both directions, those of the playground before v0.16
// included; past 8,000 characters the link gives way to the download, whose .zip is the project
// of the page laid out as `lucidc new` writes it, pinned, and built by `lucidc build` to the
// page's Clarity; a draft is kept, the manifest that it holds included, and a link that carries
// other changes opens as a project of the visitor; Clarinet's check validates every contract of a project and the SDK runs
// a call on one of them, and what only Clarinet refuses is refused; a failed load of either says
// so and a retry loads it; under save-data, nothing loads until the button. Clarinet's lints and
// errors (v0.16, step 16f) stand in Problems at their Lucid line, with the origin clarinet, counted
// in the list of files: a lint, silenced by `@allow`, an error in a `clarity` block, and two
// contracts refused at once. A dependency is fetched as `lucidc deps add`
// fetches it (v0.16, step 16b-3), from Hiro's API replaced by routes that serve two small
// contracts written for this test, as if deployed: added with the contract that it calls, built,
// validated and called; fetched from its error when the manifest names it; refused, missing,
// unreachable, rate limited or cancelled, the project left as it was; one that pays from its
// deployer at deployment, validated and called, its deployer funded (v0.18). The run panel (v0.16, step
// 16c): in Lucid by default, a contract written for this test called with an argument of each kind,
// its result written as Lucid writes it, then in Clarity, the switch kept after a reload; an
// argument refused at its field; an STX transfer by another sender, its cost and the balances that
// it changed; Advance N blocks; a call refused; the calls replayed after a change. Format (v0.16,
// step 16d): a contract formatted as `lucidc fmt` formats it, by the button and by Shift+Alt+F,
// undone, carried by the draft and a link; a formatted file left as it is, a syntax error refused
// as `lucidc fmt` refuses it, and no Format for lucid.json and a Clarity file. Clarinet's check
// prepares its session while it loads, and the first validation takes the time of the next ones;
// *Reset chain* gives a new simnet, and Replay the calls made since. New projects (v0.17, step
// 17j): an empty project, its link and its download; and From a Clarity contract…, one form, one
// field and two ways, Convert it to Lucid first: a deployed contract fetched into a project by
// Call it from Lucid, from the select, by a click and by the keyboard, or from a link
// `#deployed=…`, which asks nothing of Hiro's API until the reader fetches, and which is the
// address while the form is open, with the id in its field. Convert to Lucid to a
// new project (v0.17, steps 17g and 17j): a deployed contract fetched, then converted with no
// request more, the project that `lucidc import` writes, opened as a new project with the original
// beside it, validated, both called; its link, Back to the project converted from. Convert it to
// Lucid (step 17l): by its id, cancelled leaving nothing, then by Enter the same project, its
// interface the original's on its tab until a function is added, its dependency converted as
// `lucidc import --into` converts it, undone, its links `#convert=…` converting the same in another
// browser, once, another lucidc said; a link `#convert=…` of a contract that writes the address of
// its deployer, the lines that name it said and marked as `lucidc import` marks them (step 22d);
// a link `#convert=…` of a contract that a dependency calls
// back, its original kept, validated by Clarinet's check as `lucidc build` validates it, the
// dependencies deployed by their height, each after what it calls, then all converted at their
// ids, in deps/, the original's Lucid told apart from the visitor's by its id in the list, and a
// function of its owner called as the address that deploys it, a sender after the accounts; from Clarity pasted, Call it from Lucid unavailable and said
// so, its version asked, by the keyboard, its warnings lints on the original until it is edited,
// its download built by `lucidc build`, the version remembered, a .clar opened and dropped, a
// refusal under the field; a refusal at its line from the head of a file, the project untouched,
// the Clarity pane on a Clarity file. The visitor's projects (step 17j): Save as project, Rename,
// Delete and its Undo, a storage full said and the change kept, a link opened as a new project
// once; Convert in this project, as `lucidc import --into` converts it, a Clarity file under its
// name, undone, and a deployed dependency at its id, refused while an older dependency calls it,
// then called in the run panel at its id. The fixes of step 17k: the bar on two lines, the first
// one unwrapped at 1440 and 1024 px, its height that of an example with a message and a count of
// warnings; the message line replaced by each action, a refusal and a rename included, its tone
// from the outcome, the contracts by their names; Problems a tab beside the run; the dependencies
// under their heading, read-only, their interfaces out of the list; the Clarity pane on the
// contract converted, the function of the run panel kept; the form of From a Clarity contract…
// over the project shown, cancelled leaving nothing, a project made once fetched and named after
// the contract, and a project opening as it is, whatever it started from, its calls offered to
// replay (step 17l), and its name in the title of the page. The life of a project (step 17k): each
// kind, from an example to a project whose link is too long, and the contracts that Convert it to
// Lucid converts (step 17l), opened again by the select, after another, reloaded, by its link,
// through the history, by an unknown id, in another browser, with a storage full and in two tabs,
// as it was; a change reloaded at once; a caret kept in a file that another tab did not change; a
// deletion undone, in another tab too, and gone after a reload. Problems (step 17m): by file, then
// by rule and message, each place a row with its line of the file, which selects it; code for the
// backquotes, `?` to each section of Warnings, which the site has; folded by the keyboard; within
// 390 pixels. *New project*'s form in a view of its own, Cancel and Esc giving the project back as
// it was; the interface of an original kept in the project after Convert in this project and
// Convert all to Lucid, its mark gone with an edit that changes the interface. Convert all to Lucid
// (step 17n), on the heading Dependencies of any project and beside the select of a narrow screen:
// the project of Call it from Lucid converted as `lucidc import --into` converts each in turn,
// cancelled, cancelled by a change, undone, its count. Make it mine (step 22f), on the Lucid of a
// contract at an id: the files that `lucidc own` writes from the same files, a copy, its original
// kept for the contracts at their ids that name it or gone, one copy calling another and both
// originals gone, a contract of the project that is its copy already; the lines that still name
// the original's deployer counted on the message line, whole at 1,280 pixels and within 390,
// each a note at its line in the editor and in Problems, which selects it, moved by a line added
// above, gone with an edit of its line and with Undo; validated, called by their names, undone
// byte for byte; refused when the project does not compile and when its name is taken by a contract of
// another interface, the two told apart, with what to do. Hover and completion (v0.21, step 21c): the
// hover of a function, an error constant and the standard library, by the pointer and by Ctrl+K
// Ctrl+I, Ctrl+K the site's search outside the editor; a doc comment's HTML as text; the completion
// after `.` and by Ctrl+Space, its keys, its undo; the links to the documentation in a new tab; a
// problem reached centred in the editor; their times on Esbee. The problems in the hover (step
// 21e), first: over a warning's squiggle, its `?` opening its section of Warnings in a new tab;
// over an error on a literal, with the warning there; in a Clarity dependency; by Ctrl+K Ctrl+I;
// within 390 pixels. The error constant of an `err` that a call returns, by its name and its doc,
// in Lucid and in Clarity; nothing for an error that no constant holds. The home's agent and
// `lucidc mcp` (v0.22): the parts of each result that it shows, those of the server's answers to the
// same calls now. No request leaves the test.
// Prints what it measured: the loads, the first compilation, a keystroke, the validations, and the
// time from the navigation to the first validation.
//
// Usage: node tests/playground.mjs   (after npm run build; CHROME: the browser to drive, by
// default the Chrome that Playwright finds as the channel "chrome"; LUCIDC and CLARINET as for
// the build of the site)
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, extname, join, normalize, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { crc32, deflateRawSync } from 'node:zlib';
import { chromium } from 'playwright-core';
import { callTools, calls as exchangeCalls, EXCHANGE, excerpt, excerptText, sources as exchangeSources } from '../lib/exchange.mjs';
import { IMPORTED } from '../lib/imported.mjs';
import { LUCIDC } from '../lib/paths.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(site, '..');
const dist = join(site, 'dist');
const BASE = '/lucid/';
assert.ok(existsSync(join(dist, 'playground', 'index.html')), 'site/dist has no playground: run npm run build first');
const read = path => readFileSync(join(repo, path), 'utf8');
const clarityOf = name => read(`examples/clarity/${name}.clar`);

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
const playground = `${origin}${BASE}playground/`;
const b64url = buf => buf.toString('base64').replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const packed = value => b64url(deflateRawSync(Buffer.from(typeof value === 'string' ? value : JSON.stringify(value))));

// The entries of a .zip, each checked against its CRC-32: stored, as the page writes them.
function unzip(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const end = bytes.length - 22;
  assert.equal(view.getUint32(end, true), 0x06054b50, 'no end record at the end of the .zip');
  const count = view.getUint16(end + 10, true);
  let at = view.getUint32(end + 16, true);
  const entries = new Map();
  for (let i = 0; i < count; i++) {
    assert.equal(view.getUint32(at, true), 0x02014b50, 'not an entry of the central directory');
    const [method, crc, size, nameLength, local] = [view.getUint16(at + 10, true), view.getUint32(at + 16, true), view.getUint32(at + 20, true), view.getUint16(at + 28, true), view.getUint32(at + 42, true)];
    const name = new TextDecoder().decode(bytes.subarray(at + 46, at + 46 + nameLength));
    assert.equal(method, 0, `${name}: not stored`);
    assert.equal(view.getUint32(local, true), 0x04034b50, `${name}: no local header`);
    const start = local + 30 + view.getUint16(local + 26, true) + view.getUint16(local + 28, true);
    const data = bytes.subarray(start, start + size);
    assert.equal(crc32(data), crc, `${name}: its CRC-32 differs`);
    entries.set(name, new TextDecoder().decode(data));
    at += 46 + nameLength + view.getUint16(at + 30, true) + view.getUint16(at + 32, true);
  }
  return entries;
}

// The templates of `lucidc new` and the download, written in a temporary folder, removed at the end.
const scratch = mkdtempSync(join(tmpdir(), 'lucid-playground-test-'));
assert.ok(scratch.startsWith(join(tmpdir(), 'lucid-playground-test-')));
const browser = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : { channel: 'chrome' });
const outside = [];
const errors = [];
// Hiro's API, which the routes of section 15 answer: never reached.
const HIRO = /^https:\/\/api(\.testnet)?\.hiro\.so\//;
const watch = page => {
  page.on('request', r => { if (!r.url().startsWith(origin) && !HIRO.test(r.url())) outside.push(r.url()); });
  page.on('pageerror', e => errors.push(e.message));
  return page;
};
// A page in a context of its own (its own drafts), at `hash`, once the project is built.
const fresh = async (hash = '', state = 'ok') => {
  const page = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await page.goto(`${playground}${hash}`);
  await page.locator(`[data-lucid][data-state="${state}"]`).waitFor({ timeout: 30000 });
  return page;
};
const built = page => page.evaluate(() => window.__playground.out);
const filesOf = page => page.locator('[data-files] [data-path]').evaluateAll(rows => rows.map(r => r.dataset.path));
const textOf = page => page.locator('.pg-input').inputValue();
const open = (page, path) => page.click(`[data-files] [data-path="${path}"]`);
// The page waits for a change to be built: its generation moves.
const rebuilt = async (page, change) => {
  const before = await page.evaluate(() => window.__playground.generation);
  await change();
  await page.waitForFunction(g => window.__playground.generation > g, before);
};
// The reason of a note of `lucidc own` on a contract of the original's deployer (src/import/own.rs).
const CONTRACT_NOTE = "a contract of the original's deployer: a copy deployed from another address still names the one deployed there";
const lineOf = (text, part) => text.split('\n').findIndex(l => l.includes(part)) + 1;
const columnOf = (text, part) => text.split('\n')[lineOf(text, part) - 1].indexOf(part) + 1;
const marked = page => page.locator('.pg-layer .pg-mark--error').first();
// The problems listed (step 17m), one per place: its file, its line and column, its severity, its
// rule (a warning's name, or the stage of an error), its origin, its message as shown, and the line
// of the file there; a problem without a place, without them.
const problemsListed = page => page.locator('[data-problems]').evaluate(list => [...list.querySelectorAll('[data-rule]')].flatMap(rule => {
  const one = place => ({ file: rule.closest('[data-file]')?.dataset.file ?? null, severity: rule.dataset.severity, rule: rule.dataset.rule, origin: rule.dataset.origin, message: rule.querySelector('.pg-prule__msg').textContent, ...place });
  const places = [...rule.querySelectorAll('[data-problem]')];
  return places.length ? places.map(p => one({ at: p.querySelector('.pg-ploc__at').textContent, line: p.querySelector('.pg-ploc__line').textContent })) : [one({})];
}));
// The row of a place in Problems, by its file and its line and column.
const placeOf = (page, file, at) => page.locator(`[data-problems] [data-file="${file}"] [data-problem]`, { has: page.locator('.pg-ploc__at', { hasText: new RegExp(`^${at}$`) }) });
// The text underlined as an error, across the tokens that it spans.
const underlined = async page => (await page.locator('.pg-layer .pg-mark--error').allTextContents()).join('');
// The bar (step 17k): its first line, the project, its actions and the verdicts, on one line, none
// outside it; the message line under it, of a fixed height; their height.
const barOf = page => page.evaluate(() => {
  const row = document.querySelector('.pg-bar__row');
  const middles = [...row.children].filter(e => e.offsetParent).map(e => { const r = e.getBoundingClientRect(); return r.top + r.height / 2; });
  const cut = [...document.querySelectorAll('.pg-state [data-text]')].some(t => t.scrollWidth > t.clientWidth);
  const head = document.querySelector('.pg-run .pg-head');
  return { height: document.querySelector('.pg-bar').getBoundingClientRect().height, spread: Math.max(...middles) - Math.min(...middles), overflow: row.scrollWidth - row.clientWidth, status: document.querySelector('[data-status]').getBoundingClientRect().height, cut, runHead: head.scrollWidth - head.clientWidth };
});
// …and the verdicts whole, the head of the run within its panel.
const oneLine = (bar, what) => assert.ok(bar.spread < 4 && bar.overflow <= 0 && bar.status === 26 && !bar.cut && bar.runHead <= 0, `${what}: the bar wraps or overflows: ${JSON.stringify(bar)}`);

try {
  const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = watch(await context.newPage());
  // The WebAssembly module of Clarinet's check is held back until the editor and the compiler have
  // been used, to show that they work while it loads.
  let release, asked = false;
  const gate = new Promise(done => (release = done));
  await page.route('**/clarinet_bg*.wasm', async route => { asked = true; await gate; await route.continue(); });
  const started = Date.now();
  await page.goto(playground);
  const lucid = page.locator('[data-lucid]');
  const clarinet = page.locator('[data-clarinet]');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor({ timeout: 30000 });
  const ready = Date.now() - started;
  // Nobody clicks: Clarinet's check starts loading by itself once the page has compiled.
  await page.waitForFunction(() => window.__playground.checkStatus === 'loading');
  assert.match(await clarinet.textContent(), /Loading Clarinet/);
  assert.equal(await page.locator('[data-run] button').count(), 0, 'a button in the run panel while Clarinet loads by itself');

  // 1. Every example, in its group, named for what it holds: its files listed, the manifest
  // first; the Clarity of each contract that of examples/clarity/; a template as `lucidc new`
  // writes it, but for `deny_warnings`, which no example has; the Clarity pane on the contract in
  // the editor.
  // The bar on two lines, the second empty for an example as it is.
  const exampleBar = await barOf(page);
  oneLine(exampleBar, 'the first example at 1440');
  // The keys of the editor said (WCAG 2.1.2), and targets of 24 px at least (WCAG 2.5.8).
  assert.equal(await page.locator('.pg-input').getAttribute('aria-describedby'), 'pg-editor-hint');
  assert.equal(await page.locator('#pg-editor-hint').textContent(), 'Tab indents; Ctrl+Space completes; Esc, then Tab, leaves the editor; Ctrl+K, then Ctrl+I, describes what is at the caret');
  for (const box of await page.locator('[data-lang-switch] button').evaluateAll(bs => bs.map(b => b.getBoundingClientRect().height))) assert.ok(box >= 24, `a button of the switch is ${box} px high`);
  const groups = await page.locator('#pg-example optgroup').evaluateAll(gs => gs.map(g => [g.label, [...g.querySelectorAll('option')].map(o => [o.value, o.textContent])]));
  assert.deepEqual(groups, [
    ['New project', [['new=empty', 'Empty'], ['new=clarity', 'From a Clarity contract…']]],
    ['Example projects', [['template=token', 'Clarity Coin — SIP-010 token'], ['template=nft', 'Collectible — NFT'], ['template=marketplace', 'Marketplace — NFT sold for Clarity Coin'], ['template=dao', 'DAO — with its council']]],
    ['Example contracts', [['example=token', 'Token'], ['example=asset-reader', 'Asset Reader'], ['example=fallback', 'Fallback'], ['example=vault', 'Vault']]],
  ]);
  const keys = groups.flatMap(([, options]) => options.map(([key]) => key));
  assert.equal(await page.locator('#pg-example option').count(), keys.length, 'an example outside the groups');
  // The new projects are tried in sections 18 to 20.
  const starts = groups[0][1].map(([key]) => key);
  // On a narrow screen, the same select, within the screen, the longest name in it.
  const narrow = watch(await (await browser.newContext({ viewport: { width: 360, height: 780 } })).newPage());
  await narrow.goto(`${playground}#template=marketplace`);
  await narrow.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  const box = await narrow.locator('#pg-example').boundingBox();
  assert.ok(box.x >= 0 && box.x + box.width <= 360, `the select of the examples overflows a narrow screen: ${JSON.stringify(box)}`);
  assert.equal(await narrow.evaluate(() => document.documentElement.scrollWidth), 360, 'the playground scrolls sideways on a narrow screen');
  await narrow.context().close();
  const contractsBuilt = new Set();
  for (const key of keys.filter(k => !starts.includes(k))) {
    await rebuilt(page, () => page.selectOption('#pg-example', key));
    await lucid.and(page.locator('[data-state="ok"]')).waitFor();
    const out = await built(page);
    assert.ok(out.contracts.length, `${key}: no contract`);
    for (const c of out.contracts) {
      assert.equal(c.clarity, clarityOf(c.name), `${key}: the Clarity of ${c.name} differs from examples/clarity/`);
      contractsBuilt.add(c.name);
    }
    const files = await filesOf(page);
    assert.equal(files[0], 'lucid.json', `${key}: the manifest is not first`);
    const [kind, slug] = key.split('=');
    const opened = await page.evaluate(() => window.__playground.files.get('lucid.json').text);
    assert.ok(!('deny_warnings' in JSON.parse(opened)), `${key}: the manifest denies warnings`);
    if (kind === 'template') {
      execFileSync(LUCIDC, ['new', slug, '--template', slug], { cwd: scratch });
      const manifest = readFileSync(join(scratch, slug, 'lucid.json'), 'utf8');
      const allowing = manifest.replace('  "deny_warnings": true,\n', '');
      assert.notEqual(allowing, manifest, `${key}: lucidc new no longer writes deny_warnings as before: update tests/playground.mjs`);
      const sources = JSON.parse(manifest).contracts.map(c => c.source);
      for (const path of files) {
        const expected = path === 'lucid.json' ? allowing : readFileSync(join(scratch, slug, path), 'utf8');
        assert.equal(await page.evaluate(p => window.__playground.files.get(p).text, path), expected, `${key}: ${path} is not as lucidc new writes it`);
      }
      assert.ok(sources.every(s => files.includes(s)), `${key}: a contract of the template is missing`);
    }
    const active = await page.evaluate(() => window.__playground.active);
    const contract = out.contracts.find(c => c.file === active);
    assert.ok(contract, `${key}: the editor does not open a contract`);
    assert.equal(await page.locator('[data-out-code]').textContent(), contract.clarity, `${key}: the Clarity pane does not show the contract in the editor`);
    assert.equal(await page.locator('[data-out-tabs] [aria-selected="true"]').textContent(), `${contract.name}.clar`);
  }
  assert.equal(contractsBuilt.size, 10, 'the examples do not build the 10 contracts of examples/clarity/');
  assert.match(await page.locator('[data-about]').textContent(), /issues shares/);
  await page.selectOption('#pg-example', 'template=nft');
  assert.equal(await page.locator('[data-about]').textContent(), 'A SIP-009 NFT that its holder can list for sale, the template nft of lucidc new.');
  assert.deepEqual(await page.locator('[data-files] .pg-file__kind').allTextContents(), ['manifest', 'contract collectible', 'module']);

  // The highlighting of each keystroke, on the largest source: Shiki on the whole file.
  await page.locator('.pg-input').focus();
  await page.keyboard.press('Control+End');
  const strokes = [];
  for (const ch of '// a comment typed') {
    await page.keyboard.type(ch);
    strokes.push(await page.evaluate(() => window.__playground.timings.highlight));
  }
  strokes.sort((a, b) => a - b);
  await page.click('[data-reset]');
  await page.waitForFunction(() => window.__playground.origin === 'example');

  // 2. An error in a contract, at its range in the editor and in the list, with its file; the
  // link keeps it and opens it again in another browser, as a project there.
  await page.selectOption('#pg-example', 'example=token');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();
  const token = await textOf(page);
  const broken = token.replace('require(amount > 0, ZERO_AMOUNT);', 'require(amont > 0, ZERO_AMOUNT);');
  assert.notEqual(broken, token, 'the token example changed: update tests/playground.mjs');
  const line = lineOf(broken, 'amont'), column = columnOf(broken, 'amont');
  await page.locator('.pg-input').fill(broken);
  await lucid.and(page.locator('[data-state="error"]')).waitFor();
  assert.equal(await marked(page).textContent(), 'amont', 'the error is not underlined on `amont`');
  const markLine = await marked(page).evaluate(m => {
    const range = document.createRange();
    range.setStart(m.closest('.pg-layer'), 0);
    range.setEnd(m, 0);
    return range.toString().split('\n').length;
  });
  assert.equal(markLine, line, 'the underline is not on the line of the error');
  const [problem] = await problemsListed(page);
  assert.deepEqual([problem.file, problem.at, problem.line], ['src/Token.luc', `${line}:${column}`, 'require(amont > 0, ZERO_AMOUNT);'], 'the list does not give the place of the error');
  assert.match(await page.locator('[data-files] [data-path="src/Token.luc"]').textContent(), /1 error/);
  // A refused build keeps the last Clarity, greyed, and says so.
  assert.equal(await page.locator('[data-out-code]').textContent(), clarityOf('token'));
  assert.ok(await page.locator('[data-out-note]').isVisible(), 'a refused build does not say that the Clarity is the last one');
  await page.waitForFunction(() => location.hash.includes('edits='));
  const link = page.url();
  assert.match(link, /#example=token&edits=/);
  const again = await fresh(link.slice(playground.length), 'error');
  assert.equal(await textOf(again), broken, 'the link does not reopen the source');
  assert.equal(await again.evaluate(() => window.__playground.origin), 'project');
  await again.context().close();
  await page.click('[data-reset]');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();
  // A warning, an unused `let`, does not refuse the build: the Clarity is that of the source as it
  // is, and Problems lists the warning at its place. `"deny_warnings": true`, added to lucid.json
  // where `lucidc new` writes it, refuses the build on that warning.
  const unusedLet = token.replace('require(amount > 0, ZERO_AMOUNT);', 'let unused = 1;\n        require(amount > 0, ZERO_AMOUNT);');
  const warningAt = `${lineOf(unusedLet, 'let unused')}:${columnOf(unusedLet, 'unused')}`;
  const isWarning = p => p.severity === 'warning' && p.rule === 'unused-binding' && p.message.startsWith('unused is never read') && p.file === 'src/Token.luc' && p.at === warningAt && p.line === 'let unused = 1;';
  await rebuilt(page, () => page.locator('.pg-input').fill(unusedLet));
  assert.equal(await lucid.getAttribute('data-state'), 'ok', 'a warning refuses the build');
  const warned = (await built(page)).contracts;
  assert.equal(warned.length, 1);
  assert.match(warned[0].clarity, /\(let \(\(unused /, 'the Clarity is not that of the source with its warning');
  assert.equal(await page.locator('[data-out-code]').textContent(), warned[0].clarity, 'the Clarity pane does not show the build with a warning');
  assert.ok(await page.locator('[data-out-note]').isHidden(), 'the Clarity of a build with a warning is said to be the last one');
  const warnings = await problemsListed(page);
  assert.equal(warnings.length, 1, 'Problems does not list the warning alone');
  assert.ok(isWarning(warnings[0]), JSON.stringify(warnings[0]));
  assert.match(await page.locator('[data-files] [data-path="src/Token.luc"]').textContent(), /1 warning/);
  await open(page, 'lucid.json');
  const singleManifest = await textOf(page);
  const denying = singleManifest.replace('  "out_dir": "contracts",\n', '  "out_dir": "contracts",\n  "deny_warnings": true,\n');
  assert.notEqual(denying, singleManifest, 'the manifest of the token example changed: update tests/playground.mjs');
  await rebuilt(page, () => page.locator('.pg-input').fill(denying));
  assert.equal(await lucid.getAttribute('data-state'), 'error', 'deny_warnings does not refuse the build on a warning');
  assert.deepEqual((await built(page)).contracts, []);
  // The refusal, which has no file, first, whole; its code spans as code (step 17m).
  const refusal = await problemsListed(page);
  assert.equal(refusal.length, 2);
  assert.deepEqual([refusal[0].file, refusal[0].severity, refusal[0].at], [null, 'error', undefined]);
  assert.match(refusal[0].message, /^compilation refused: 1 warning with --deny-warnings; fix it, or silence an intended warning with @allow\(name\)$/);
  assert.ok(isWarning(refusal[1]), JSON.stringify(refusal[1]));
  assert.equal(await page.locator('[data-problems] .pg-prule--whole code').first().textContent(), '@allow(name)');
  assert.equal(await page.locator('[data-out-code]').textContent(), warned[0].clarity, 'a build refused by deny_warnings does not keep the last Clarity');
  assert.ok(await page.locator('[data-out-note]').isVisible(), 'a build refused by deny_warnings does not say that the Clarity is the last one');
  await page.click('[data-reset]');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();

  // 3. A module of a template: its error listed with its file, underlined in it, its row marked;
  // the list opens it from a problem and moves with the arrows.
  await page.selectOption('#pg-example', 'template=nft');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();
  const sale = read('examples/types/Sale.luc');
  await open(page, 'src/types/Sale.luc');
  assert.equal(await page.locator('[data-path="src/types/Sale.luc"]').getAttribute('aria-current'), 'true');
  assert.equal(await textOf(page), sale);
  const brokenSale = sale.replace('revision: uint,', 'revision uint,');
  assert.notEqual(brokenSale, sale, 'types/Sale.luc changed: update tests/playground.mjs');
  const saleLine = lineOf(brokenSale, 'revision uint,'), saleColumn = brokenSale.split('\n')[saleLine - 1].indexOf('uint') + 1;
  await page.locator('.pg-input').fill(brokenSale);
  await lucid.and(page.locator('[data-state="error"]')).waitFor();
  const saleProblem = placeOf(page, 'src/types/Sale.luc', `${saleLine}:${saleColumn}`);
  assert.equal(await saleProblem.count(), 1, 'the error of the module is not listed with its file');
  assert.equal(await marked(page).textContent(), 'uint', 'the error is not underlined in the module');
  assert.match(await page.locator('[data-path="src/types/Sale.luc"]').textContent(), /module · 1 error/);
  assert.doesNotMatch(await page.locator('[data-path="src/Collectible.luc"]').textContent(), /error/);
  await page.locator('[data-path="src/types/Sale.luc"]').focus();
  await page.keyboard.press('ArrowUp');
  assert.equal(await page.locator('[data-path="src/Collectible.luc"]').getAttribute('aria-current'), 'true');
  assert.equal(await textOf(page), read('examples/Collectible.luc'));
  assert.equal(await page.evaluate(() => document.activeElement.dataset.path), 'src/Collectible.luc', 'the focus does not follow the arrow');
  // Problems, a tab beside the run (step 17k): the arrows move between them.
  await page.click('[data-bottom="problems"]');
  assert.ok(await page.locator('[data-run]').isHidden(), 'the run panel shows beside Problems');
  await saleProblem.click();
  assert.equal(await page.locator('[data-path="src/types/Sale.luc"]').getAttribute('aria-current'), 'true', 'the problem does not open its file');
  assert.equal(await page.locator('.pg-input').evaluate(t => t.value.slice(t.selectionStart, t.selectionEnd)), 'uint');
  await page.focus('[data-bottom="problems"]');
  await page.keyboard.press('ArrowLeft');
  assert.equal(await page.evaluate(() => document.activeElement.dataset.bottom), 'run');
  assert.ok(await page.locator('[data-problems]').isHidden() && await page.locator('[data-run]').isVisible());
  await page.locator('.pg-input').fill(sale);
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();

  // 4. lucid.json: coloured as JSON; an unknown key, `deny_warnings` misspelt, underlined at
  // itself and listed; a Clarity dependency that the project lacks, at its source.
  await open(page, 'lucid.json');
  const manifest = await textOf(page);
  assert.ok(await page.locator('.pg-layer [style]').count() > 5, 'lucid.json is not coloured');
  assert.equal(await page.locator('.pg-input').getAttribute('aria-label'), 'Manifest, lucid.json');
  const misspelt = manifest.replace('  "out_dir": "contracts",\n', '  "out_dir": "contracts",\n  "deny_warning": true,\n');
  assert.notEqual(misspelt, manifest, 'the manifest of the template nft changed: update tests/playground.mjs');
  await page.locator('.pg-input').fill(misspelt);
  await lucid.and(page.locator('[data-state="error"]')).waitFor();
  assert.equal(await underlined(page), '"deny_warning"', 'the error of the manifest is not underlined at its key');
  const [unknown] = await problemsListed(page);
  assert.deepEqual([unknown.file, unknown.at, unknown.origin], ['lucid.json', `${lineOf(misspelt, 'deny_warning')}:3`, 'project']);
  assert.match(unknown.message, /^unknown field deny_warning/);
  assert.match(await page.locator('[data-path="lucid.json"]').textContent(), /manifest · 1 error/);
  const lacking = manifest.replace('\n  ]\n}', '\n  ],\n  "dependencies": [\n    { "name": "oracle", "source": "deps/oracle.clar" }\n  ]\n}');
  await rebuilt(page, () => page.locator('.pg-input').fill(lacking));
  assert.equal(await underlined(page), '"deps/oracle.clar"', 'a dependency that the project lacks is not underlined at its source');
  assert.match((await problemsListed(page))[0].message, /deps\/oracle\.clar: No such file or directory/);
  await page.locator('.pg-input').fill(manifest);
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();

  // 5. New contract: its source, and its entry at the end of `contracts`, in the manifest's layout.
  await page.click('[data-new-contract]');
  assert.equal(await page.evaluate(() => document.activeElement.id), 'pg-new-input', 'the form does not take the focus');
  await page.fill('#pg-new-input', 'vault');
  await page.click('[data-new] [type="submit"]');
  assert.equal(await page.getAttribute('#pg-new-input', 'aria-invalid'), 'true');
  assert.match(await page.locator('[data-new] [data-form-error]').textContent(), /PascalCase/);
  // A deployment name beyond 40 bytes, in the words of lucidc.
  await page.fill('#pg-new-input', 'ContractNameThatGoesWellBeyondFortyBytesLong');
  await page.click('[data-new] [type="submit"]');
  assert.match(await page.locator('[data-new] [data-form-error]').textContent(), /deploys as contract-name-that-goes-well-beyond-forty-bytes-long, an invalid deployment name: a contract name has at most 40 bytes, and this one has 52\. Shorten the name\./);
  await page.fill('#pg-new-input', 'Vault');
  assert.match(await page.locator('[data-new] [data-form-hint]').textContent(), /src\/Vault\.luc, added to lucid\.json as vault/);
  await rebuilt(page, () => page.press('#pg-new-input', 'Enter'));
  assert.equal(await page.evaluate(() => window.__playground.active), 'src/Vault.luc');
  assert.equal(await page.evaluate(() => document.activeElement.tagName), 'TEXTAREA', 'the editor does not take the focus');
  const withVault = manifest.replace('" }\n  ]', '" },\n    { "name": "vault", "source": "src/Vault.luc" }\n  ]');
  assert.notEqual(withVault, manifest);
  assert.equal(await page.evaluate(() => window.__playground.files.get('lucid.json').text), withVault, 'the entry is not added in the layout of the manifest');
  assert.deepEqual((await built(page)).contracts.map(c => c.name), ['collectible', 'vault']);
  assert.match(await page.locator('[data-path="src/Vault.luc"]').textContent(), /contract vault/);

  // 6. A contract written by hand in a new file: offered to lucid.json, never added by itself.
  await page.click('[data-new-file]');
  await page.fill('#pg-new-input', 'src/Safe.luc');
  await page.press('#pg-new-input', 'Enter');
  await rebuilt(page, () => page.locator('.pg-input').fill('contract Safe {\n    readonly fn answer(): uint {\n        return 42;\n    }\n}\n'));
  assert.match(await page.locator('[data-path="src/Safe.luc"]').textContent(), /contract, not in lucid\.json/);
  assert.match(await page.locator('[data-file-kind]').textContent(), /contract Safe, not in lucid\.json/);
  assert.deepEqual((await built(page)).contracts.map(c => c.name), ['collectible', 'vault'], 'a contract written by hand is built without its entry');
  assert.equal(await page.evaluate(() => window.__playground.files.get('lucid.json').text), withVault);
  await rebuilt(page, () => page.click('[data-add]'));
  assert.deepEqual((await built(page)).contracts.map(c => c.name), ['collectible', 'vault', 'safe']);
  assert.ok(await page.locator('[data-add]').isHidden());
  const withSafe = withVault.replace('Vault.luc" }\n', 'Vault.luc" },\n    { "name": "safe", "source": "src/Safe.luc" }\n');
  assert.equal(await page.evaluate(() => window.__playground.files.get('lucid.json').text), withSafe);

  // 7. Rename and delete, the manifest with them; a deletion undone; the same for a test file.
  await page.click('[data-rename-file]');
  assert.equal(await page.inputValue('#pg-rename-input'), 'src/Safe.luc');
  await page.fill('#pg-rename-input', 'src/Strongbox.luc');
  await rebuilt(page, () => page.press('#pg-rename-input', 'Enter'));
  assert.equal(await page.evaluate(() => window.__playground.files.get('lucid.json').text), withSafe.replace('src/Safe.luc', 'src/Strongbox.luc'));
  assert.deepEqual(await filesOf(page), ['lucid.json', 'src/Collectible.luc', 'src/Strongbox.luc', 'src/Vault.luc', 'src/types/Sale.luc']);
  assert.equal(await page.evaluate(() => document.activeElement.dataset.renameFile), '', 'the focus does not come back to Rename');
  await rebuilt(page, () => page.click('[data-delete-file]'));
  assert.equal(await page.evaluate(() => window.__playground.files.get('lucid.json').text), withVault);
  assert.ok(!(await filesOf(page)).includes('src/Strongbox.luc'));
  assert.match(await page.locator('[data-status]').textContent(), /Deleted src\/Strongbox\.luc/);
  await rebuilt(page, () => page.click('[data-status] [data-undo]'));
  assert.ok((await filesOf(page)).includes('src/Strongbox.luc'), 'the deletion is not undone');
  await rebuilt(page, () => page.click('[data-delete-file]'));
  await page.click('[data-files] [data-path="src/Vault.luc"]');
  await rebuilt(page, () => page.click('[data-delete-file]'));
  assert.equal(await page.evaluate(() => window.__playground.files.get('lucid.json').text), manifest, 'the manifest is not given back');
  // A test file, said the tests of its contract: its place in `tests` follows a rename, goes with
  // a deletion, `tests` with it as the only one, and comes back with Undo.
  const tested = await fresh('#template=token');
  const testedManifest = await tested.evaluate(() => window.__playground.files.get('lucid.json').text);
  const testRow = async path => (await tested.locator(`[data-files] [data-path="${path}"] .pg-file__kind`).textContent()).split(' · ')[0];
  assert.equal(await testRow('src/ClarityCoin.test.luc'), 'tests of clarity-coin', 'a test file is not said the tests of its contract');
  await open(tested, 'src/ClarityCoin.test.luc');
  assert.match(await tested.locator('[data-file-kind]').textContent(), /^tests of clarity-coin/);
  await tested.click('[data-rename-file]');
  await tested.fill('#pg-rename-input', 'src/Coin.test.luc');
  assert.equal(await tested.locator('[data-rename] [data-form-hint]').textContent(), 'Its entry in lucid.json changes with it.');
  await rebuilt(tested, () => tested.press('#pg-rename-input', 'Enter'));
  const renamedTests = testedManifest.replace('"tests": ["src/ClarityCoin.test.luc"]', '"tests": ["src/Coin.test.luc"]');
  assert.notEqual(renamedTests, testedManifest, 'the manifest of the template token changed: update tests/playground.mjs');
  assert.equal(await tested.evaluate(() => window.__playground.files.get('lucid.json').text), renamedTests, 'the test file is not renamed in lucid.json');
  assert.equal(await testRow('src/Coin.test.luc'), 'tests of clarity-coin');
  await rebuilt(tested, () => tested.click('[data-delete-file]'));
  assert.equal(await tested.evaluate(() => window.__playground.files.get('lucid.json').text), testedManifest.replace(', "tests": ["src/ClarityCoin.test.luc"]', ''), 'the test file is not removed from lucid.json');
  await rebuilt(tested, () => tested.click('[data-status] [data-undo]'));
  assert.equal(await tested.evaluate(() => window.__playground.files.get('lucid.json').text), renamedTests, 'the deletion of the test file is not undone in lucid.json');
  assert.equal(await testRow('src/Coin.test.luc'), 'tests of clarity-coin');
  await tested.context().close();

  // 8. Links, both ways: the new link of a project with a file added, edited and deleted; the
  // links of the playground before v0.16, with the files of an example, with its main source
  // only, and with an example alone.
  await page.click('[data-new-file]');
  await page.fill('#pg-new-input', 'src/lib/Notes.luc');
  await page.press('#pg-new-input', 'Enter');
  await page.locator('.pg-input').fill('const NOTE = 1;\n');
  await open(page, 'src/Collectible.luc');
  const editedCollectible = read('examples/Collectible.luc').replace(/\n$/, '\n// edited in the playground\n');
  await page.locator('.pg-input').fill(editedCollectible);
  await page.waitForFunction(() => location.hash.includes('edits='));
  await page.waitForFunction(() => !window.__playground.linkPending);
  const project = await fresh(page.url().slice(playground.length));
  assert.deepEqual(await filesOf(project), await filesOf(page), 'the link does not give the files of the project');
  assert.equal(await project.evaluate(() => window.__playground.files.get('src/lib/Notes.luc').text), 'const NOTE = 1;\n');
  assert.equal(await project.evaluate(() => window.__playground.files.get('src/Collectible.luc').text), editedCollectible);
  await project.context().close();
  const brokenOldSale = sale.replace('revision: uint,', 'revision uint,');
  const old = await fresh(`#example=collectible&files=${packed({ 'Collectible.luc': editedCollectible, 'types/Sale.luc': brokenOldSale })}`, 'error');
  assert.deepEqual(await old.evaluate(() => [window.__playground.example.key, window.__playground.project?.name]), ['template=nft', 'Collectible — NFT'], 'an old link of Collectible does not open as a project of the template nft');
  assert.equal(await old.evaluate(() => window.__playground.files.get('src/types/Sale.luc').text), brokenOldSale, 'an old link does not keep its module');
  assert.equal(await textOf(old), editedCollectible, 'an old link does not open its main file');
  await old.context().close();
  const tokenEdited = token.replace('require(amount > 0, ZERO_AMOUNT);', 'require(amount >= 1, ZERO_AMOUNT);');
  const first = await fresh(`#example=token&source=${packed(tokenEdited)}`);
  assert.equal(await textOf(first), tokenEdited, 'a link of the first playground does not open');
  await first.context().close();
  for (const hash of ['#example=council', '#template=dao&file=src/Council.luc']) {
    const council = await fresh(hash);
    assert.equal(await council.locator('#pg-example').inputValue(), 'template=dao', `${hash} does not open the template dao`);
    assert.equal(await council.evaluate(() => window.__playground.active), 'src/Council.luc', `${hash} does not open Council.luc`);
    await council.context().close();
  }
  // The button of an example's page opens it.
  const examplePage = readFileSync(join(dist, 'examples', 'council', 'index.html'), 'utf8');
  assert.match(examplePage, /href="\/lucid\/playground\/#template=dao&amp;file=src\/Council\.luc"/, 'the page of Council does not open it in the playground');

  // The home and Why Lucid say what `lucidc import` gives on mainnet with the figures of
  // docs/mainnet.md, read here on their own, each with its link to where it is measured; the calls
  // that differ are said for what they read, as docs/mainnet.md explains them, never led as a count
  // of failures; the conversion of Why Lucid is what `lucidc import` writes for the original of the
  // corpus. No page of the free set, the home, Why Lucid, the examples, the editors, the playground
  // and the licences, is wider than a screen of 390 pixels or a window of 1,280.
  const homePage = readFileSync(join(dist, 'index.html'), 'utf8');
  const whyPage = readFileSync(join(dist, 'why', 'index.html'), 'utf8');
  const mainnetDoc = read('docs/mainnet.md');
  const fromDoc = (re, what) => { const m = mainnetDoc.match(re); assert.ok(m, `docs/mainnet.md: ${what} not found`); return m.slice(1); };
  const shares = ['Imported, no `clarity` block', 'Imported, some definitions in `clarity` blocks', 'Refused: no exact form in Clarity 7', 'Not imported: a fault of `lucidc import`']
    .map(label => fromDoc(new RegExp(`^\\| ${label.replace(/[`.*+?()[\]\\]/g, '\\$&')} \\| (?:\\*\\*)?([\\d.]+) %`, 'm'), label)[0]);
  const [sampled] = fromDoc(/on a sample of ([\d,]+) families/, 'the sample');
  const [, allFamilies] = fromDoc(/Mainnet holds ([\d,]+) successful deployments in ([\d,]+) families/, 'the families of mainnet');
  const [sameContracts, deployedContracts] = fromDoc(/^\| Contracts the same on every call and every STX balance \| ([\d,]+) of ([\d,]+) \|$/m, 'the contracts the same');
  const [, contractsDiffer, codeHash, height] = fromDoc(/\*\*The ([\d,]+) calls that differ\*\* are in ([\d,]+) contracts: ([\d,]+) read their own code hash, which differs with the code; ([\d,]+) read the height of their deployment or of a block, which the two simnets do not share\. Their STX balances are the same\./, 'the calls that differ');
  const count = n => Number(n.replace(/,/g, ''));
  assert.equal(count(codeHash) + count(height), count(contractsDiffer), 'docs/mainnet.md: the contracts whose calls differ are not all those that read their code hash or a height, as the pages say');
  assert.equal(count(sameContracts) + count(contractsDiffer), count(deployedContracts), 'docs/mainnet.md: the contracts whose calls differ are not all the others, as the pages say');
  const behaves = '/lucid/docs/mainnet/#does-the-lucid-behave-as-the-original';
  const exceptWhere = 'except where it reads its own code hash or a block height, which no second deployment shares';
  for (const [name, html] of [['the home', homePage], ['Why Lucid', whyPage]]) {
    assert.ok(!html.includes(`${sameContracts} of ${deployedContracts}`) && !html.includes(`${sameContracts} of the ${deployedContracts}`), `${name}: the contracts that behave as their original are led by their count`);
    assert.ok(html.includes(exceptWhere) && html.includes(`href="${behaves}"`), `${name}: does not say what the calls that differ read, with its link`);
  }
  // The bar of the home: the shares of docs/mainnet.md, its sample, what the refused contracts use.
  const figure = homePage.match(/<figure class="lx-share">[\s\S]*?<\/figure>/)?.[0];
  assert.ok(figure, 'the home has no bar of the import of mainnet');
  assert.deepEqual([...figure.matchAll(/<strong>([\d.]+)&nbsp;%<\/strong>/g)].map(m => m[1]), shares, 'the shares of the bar are not those of docs/mainnet.md');
  assert.deepEqual([...figure.matchAll(/--share:([\d.]+)/g)].map(m => m[1]), shares.filter(s => Number(s) > 0), 'the bar is not drawn from the shares of docs/mainnet.md');
  assert.ok(figure.includes(`families of mainnet from a sample of ${sampled}`) && figure.includes(`the ${allFamilies} families`), 'the sample of the bar is not that of docs/mainnet.md');
  assert.match(figure, /<a href="\/lucid\/docs\/mainnet\/">/, 'the bar does not link to The mainnet, imported');
  const refusedReasons = mainnetDoc.split('\n## What is refused\n')[1].split('\n## ')[0];
  for (const used of ['at-block', 'get-block-info?']) {
    assert.ok(refusedReasons.includes(`| \`${used}\``), `docs/mainnet.md no longer refuses ${used}: the bar says it does`);
    assert.ok(figure.includes(`<code>${used}</code>`), `the bar does not say that the refused contracts use ${used}`);
  }
  assert.match(homePage, /<p class="lx-proof__line">[\s\S]*?<a class="lx-go" href="\/lucid\/docs\/verification\/">[\s\S]*?<a class="lx-go" href="\/lucid\/why\/">/, 'the home does not lead to How Lucid is verified and Why Lucid');
  // Why Lucid gives the share imported whole, with its link, and the claims of its evidence with theirs.
  assert.ok(whyPage.includes(`an estimated ${shares[0]} % of the contract families of mainnet import with no Clarity left (<a href="/lucid/docs/mainnet/">`), 'Why Lucid does not give the share of mainnet imported whole as docs/mainnet.md does, with its link');
  const [types] = read('docs/verification.md').match(/([\d,]+) types compared, of which [\d,]+ are identical and [\d,]+ are left to Clarinet[^.]*, with no mismatch\./).slice(1);
  assert.ok(whyPage.includes(`${types} types compared with the interface that Clarinet reports, with no mismatch`), 'Why Lucid does not give the types compared as docs/verification.md does');
  assert.equal([...(whyPage.match(/<ul class="lx-ledger">[\s\S]*?<\/ul>/)?.[0] ?? '').matchAll(/<li><h3>[^<]+<\/h3><p>[\s\S]*?<\/p><a href="\/lucid\/docs\/(?:verification|mainnet)\/#[a-z-]+">/g)].length, 4, 'a claim of the evidence of Why Lucid without its link');
  // Why Lucid exists: each defect it names is a warning of docs/warnings.md, linked to its section.
  const warningSections = [...read('docs/warnings.md').matchAll(/^### `([a-z-]+)`$/gm)].map(m => m[1]);
  const defectsNamed = [...(whyPage.match(/<ul class="lx-reason__defects">[\s\S]*?<\/ul>/)?.[0] ?? '').matchAll(/<a href="\/lucid\/docs\/warnings\/#([a-z-]+)"><code>warning\[([a-z-]+)\]<\/code><\/a>/g)];
  assert.equal(defectsNamed.length, 4, 'Why Lucid does not name its four defects, each with its warning');
  for (const [, anchor, warning] of defectsNamed) assert.ok(anchor === warning && warningSections.includes(warning), `Why Lucid names ${warning}, which docs/warnings.md does not document`);
  // The conversion: the original's function, and the Lucid that lucidc import writes for it.
  const importedDir = join(scratch, 'imported-why');
  execFileSync(LUCIDC, ['import', join(repo, IMPORTED.original), '--clarity-version', String(IMPORTED.clarityVersion), '--name', IMPORTED.name,
    '--interface', join(repo, IMPORTED.interface), ...Object.entries(IMPORTED.deps).flatMap(([n, f]) => ['--dep', `${n}=${join(repo, f)}`]), '--out', importedDir], { stdio: ['ignore', 'pipe', 'pipe'] });
  const [importedFile] = readdirSync(join(importedDir, 'src')).filter(f => f.endsWith('.luc'));
  const importedLucid = readFileSync(join(importedDir, 'src', importedFile), 'utf8').split('\n');
  const fnAt = importedLucid.findIndex(l => new RegExp(`^\\s*public fn ${IMPORTED.shown.replace(/-/g, '_')}\\(`).test(l));
  const fnEnd = importedLucid.findIndex((l, i) => i > fnAt && /^ {4}\}$/.test(l));
  const expectedLucid = importedLucid.slice(fnAt, fnEnd + 1).map(l => l.slice(4));
  const originalLines = read(IMPORTED.original).split('\n');
  const clarHead = `(define-public (${IMPORTED.shown}`;
  const clarAt = originalLines.findIndex(l => l.startsWith(clarHead) && /^(?:\s|\)|$)/.test(l.slice(clarHead.length)));
  const clarEnd = originalLines.findIndex((l, i) => i > clarAt && l === ')');
  const decode = h => h.replace(/<[^>]+>/g, '').replace(/&#x([0-9a-f]+);/gi, (_, x) => String.fromCodePoint(parseInt(x, 16))).replace(/&#(\d+);/g, (_, x) => String.fromCodePoint(+x))
    .replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&#39;|&apos;/g, "'").replace(/&amp;/g, '&');
  const paneLines = label => {
    const pane = whyPage.match(new RegExp(`<section class="lx-convert__pane" aria-label="${label}">[\\s\\S]*?</section>`))?.[0];
    assert.ok(pane, `Why Lucid: no pane « ${label} »`);
    return [...pane.matchAll(/<span class="line( is-note)?" data-ln="(\d+)">([\s\S]*?)<\/span>(?=<span class="line|<\/code>)/g)].map(m => ({ note: !!m[1], n: +m[2], text: decode(m[3]) }));
  };
  const lucidPane = paneLines('Lucid, as lucidc import writes it');
  assert.deepEqual(lucidPane.map(l => l.text.replace(/^ $/, '')), expectedLucid, 'the Lucid of Why Lucid is not what lucidc import writes');
  assert.deepEqual(lucidPane.map(l => l.n), expectedLucid.map((_, i) => fnAt + 1 + i), 'the Lucid of Why Lucid does not keep the line numbers of its file');
  assert.deepEqual(lucidPane.map(l => l.note), expectedLucid.map(l => l.trimStart().startsWith('// lucidc import: ')), 'the notes of lucidc import are not the lines marked');
  const convertCaption = whyPage.match(/<figure class="lx-convert">[\s\S]*?<figcaption>([\s\S]*?)<\/figcaption>/)?.[1] ?? '';
  assert.equal(convertCaption.includes('marked lines'), lucidPane.some(l => l.note), 'the caption of the conversion does not speak of marked lines exactly when some are');
  const clarityPane = paneLines(`Clarity ${IMPORTED.clarityVersion}, as written`);
  assert.deepEqual(clarityPane.map(l => [l.n, l.text]), originalLines.slice(clarAt, clarEnd + 1).map((l, i) => [clarAt + 1 + i, l || ' ']), 'the Clarity of Why Lucid is not the original');
  // The home's agent and lucidc mcp, after the editor and before the examples: what `lucidc mcp`
  // answers now to the same calls, in the parts that the page shows; the contract as written, the
  // warning underlined, and the lines of the fix; the address of the section linked on the site;
  // the command of docs/agents.md; the link to Agents. The editor's points leave the agent to it.
  const homeSections = [...homePage.matchAll(/<section class="([^"]+)" aria-label(?:ledby)?="([^"]+)"/g)].map(m => m[2]);
  assert.deepEqual(homeSections.slice(homeSections.indexOf('h-editor'), homeSections.indexOf('h-editor') + 3), ['h-editor', 'h-agents', 'h-examples'], 'the home does not show the agent between the editor and the examples');
  const agents = homePage.match(/<section class="lx-band lx-agents"[\s\S]*?<\/section>\n\n/)?.[0];
  assert.ok(agents, 'the home has no section of the agent');
  const [mcpSearch, mcpFirst, mcpSecond] = callTools(exchangeCalls());
  const shown = [...agents.matchAll(/<pre class="lx-xchg__json"><code>([\s\S]*?)<\/code><\/pre>/g)]
    .map(m => [...m[1].matchAll(/<span class="lx-xchg__j" style="--i:(\d+)">([\s\S]*?)<\/span>(?=<span class="lx-xchg__j"|$)/g)].map(l => ' '.repeat(+l[1]) + decode(l[2])).join('\n'));
  assert.deepEqual(shown, [excerptText(excerpt(mcpSearch, 'search')), excerptText(excerpt(mcpFirst, 'check')), excerptText(excerpt(mcpSecond, 'check'))], 'the results of the home are not what lucidc mcp answers');
  assert.ok(shown.every(r => !/"(?:range|rendered|suggestions|snippet)"/.test(r)) && shown[0].includes(`"id": "${EXCHANGE.expect.section}"`) && shown[1].includes(`"name": "${EXCHANGE.expect.warning}"`) && shown[1].includes(EXCHANGE.expect.fix), 'the results of the home are not the parts that they say');
  assert.ok(agents.includes(`<a class="j-u j-h" href="/lucid/docs/warnings/#${EXCHANGE.expect.warning}">&quot;https://bertho-zero.github.io/lucid/docs/warnings/#${EXCHANGE.expect.warning}&quot;</a>`), 'the address of the warning is not linked on the site');
  const codeLines = cls => [...agents.matchAll(new RegExp(`<span class="line${cls}" data-ln="(\\d+)">([\\s\\S]*?)</span>(?=<span class="line|</code>)`, 'g'))].map(m => [+m[1], decode(m[2])]);
  assert.deepEqual(codeLines(''), exchangeSources.written.replace(/\n$/, '').split('\n').map((l, i) => [i + 1, l || ' ']), 'the contract of the home is not the one checked');
  assert.deepEqual(codeLines(' is-added'), exchangeSources.added.map(a => [a.n, a.text]), 'the fix of the home is not the one checked');
  const { start } = mcpFirst.diagnostics[0].range;
  assert.match(agents, new RegExp(`data-ln="${start.line}">(?:(?!</span><span class="line).)*class="lx-squiggle"`), 'the warning is not underlined at its line');
  const addMcp = read('docs/agents.md').match(/```bash\n(npx add-mcp [^\n]+)\n```/)?.[1];
  assert.ok(addMcp && agents.includes(`data-copy="${addMcp.replace(/"/g, '&quot;')}"`), 'the home does not give the command of docs/agents.md');
  assert.match(agents, /<a class="lx-go" href="\/lucid\/docs\/agents\/">/, 'the section of the agent does not lead to Agents');
  assert.ok(!/<ul class="lx-checks">(?:(?!<\/ul>)[\s\S])*lucidc mcp/.test(homePage), 'the editor of the home still speaks of lucidc mcp');
  for (const width of [390, 1280]) {
    const sized = await browser.newContext({ viewport: { width, height: 844 } });
    for (const path of ['', 'why/', 'examples/', 'editors/', 'playground/', 'licences/']) {
      const sizedPage = watch(await sized.newPage());
      await sizedPage.goto(`${origin}${BASE}${path}`);
      await sizedPage.waitForLoadState('load');
      const wider = await sizedPage.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      assert.ok(wider <= 0, `/${path} is ${wider} pixels wider than a window of ${width}`);
    }
    await sized.close();
  }

  // 9. Past 8,000 characters, the link holds the example alone and the page offers the download:
  // the project of the page, in a .zip laid out as `lucidc new` writes it, pinned to the page's
  // compiler, which `lucidc build` builds to the Clarity of the page. The link too long is said
  // when it is asked for, by Copy link, not at rest (step 17l, D3).
  await open(page, 'src/lib/Notes.luc');
  let noise = '', seed = 7;
  for (let i = 0; i < 9000; i++) { seed = (seed * 1103515245 + 12345) % 2147483648; noise += String.fromCharCode(33 + (seed >> 16) % 90); }
  await page.locator('.pg-input').fill(`// ${noise}\nconst NOTE = 1;\n`);
  await page.waitForFunction(() => window.__playground.link?.fits === false);
  const length = await page.evaluate(() => window.__playground.link.length);
  assert.ok(length > 8000, 'the link is not past its limit');
  assert.equal(await page.evaluate(() => location.hash), '#template=nft', 'a link too long is written');
  assert.match(await page.locator('[data-link-note]').textContent(), /more than 8,000\. Download the project/);
  assert.equal(await page.locator('[data-status]').textContent(), 'Your draft, saved in this browser', 'a link too long is said at rest');
  await page.click('[data-copy-link]');
  await page.waitForFunction(() => /^Link too long/.test(document.querySelector('[data-status]').textContent));
  assert.match(await page.locator('[data-status]').textContent(), /^Link too long: [\d,]+ characters, more than 8,000\./, 'Copy link does not say that the link is too long');
  assert.equal(await page.locator('[data-status]').getAttribute('data-tone'), 'warn');
  const [download] = await Promise.all([page.waitForEvent('download'), page.click('[data-download]')]);
  assert.equal(download.suggestedFilename(), 'nft.zip');
  const zip = unzip(readFileSync(await download.path()));
  const version = JSON.parse(read('lucid.json')).lucidc;
  assert.deepEqual([...zip.keys()].sort(), ['nft/.gitignore', 'nft/AGENTS.md', 'nft/README.md', 'nft/lucid.json', 'nft/src/Collectible.luc', 'nft/src/lib/Notes.luc', 'nft/src/types/Sale.luc']);
  assert.equal(JSON.parse(zip.get('nft/lucid.json')).lucidc, version, 'the project is not pinned to the compiler of the page');
  assert.equal(zip.get('nft/lucid.json'), manifest, 'the manifest is not that of the page');
  assert.equal(zip.get('nft/README.md'), readFileSync(join(scratch, 'nft', 'README.md'), 'utf8'));
  assert.equal(zip.get('nft/.gitignore'), readFileSync(join(scratch, 'nft', '.gitignore'), 'utf8'));
  assert.equal(zip.get('nft/AGENTS.md'), readFileSync(join(scratch, 'nft', 'AGENTS.md'), 'utf8'));
  assert.equal(zip.get('nft/src/Collectible.luc'), editedCollectible);
  const unzipped = join(scratch, 'unzipped');
  for (const [path, text] of zip) {
    mkdirSync(dirname(join(unzipped, path)), { recursive: true });
    writeFileSync(join(unzipped, path), text);
  }
  execFileSync(LUCIDC, ['build'], { cwd: join(unzipped, 'nft'), stdio: ['ignore', 'pipe', 'pipe'] });
  const collectible = (await built(page)).contracts.find(c => c.name === 'collectible');
  assert.equal(readFileSync(join(unzipped, 'nft', 'contracts', 'collectible.clar'), 'utf8'), collectible.clarity, 'lucidc build does not give the Clarity of the page');
  // Unpinned, the download pins it again.
  await open(page, 'lucid.json');
  await page.locator('.pg-input').fill(manifest.replace(`  "lucidc": "${version}",\n`, ''));
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();
  const [unpinned] = await Promise.all([page.waitForEvent('download'), page.click('[data-download]')]);
  assert.equal(unzip(readFileSync(await unpinned.path())).get('nft/lucid.json'), manifest, 'the download does not pin the compiler again');
  await page.click('[data-reset]');
  await page.waitForFunction(() => window.__playground.origin === 'example');

  // 10. Drafts: kept for each example; a link that carries other changes opens as a new project of
  // the visitor, the draft untouched, and the same link again opens that project, no other; a link
  // that carries the draft's changes opens the draft; Reset forgets it, Undo brings it back. A draft
  // that holds the former manifest of its example, which denied warnings, keeps it.
  const drafts = await fresh('#example=fallback');
  const fallback = await textOf(drafts);
  const mine = fallback.replace(/\n$/, '\n// my draft\n');
  await drafts.locator('.pg-input').fill(mine);
  await drafts.waitForFunction(() => window.__playground.origin === 'draft');
  assert.match(await drafts.locator('[data-status]').textContent(), /Your draft, saved in this browser/);
  await drafts.goto(`${playground}#example=token`);
  await drafts.reload();
  await drafts.locator('[data-lucid][data-state="ok"]').waitFor();
  await drafts.selectOption('#pg-example', 'example=fallback');
  assert.equal(await textOf(drafts), mine, 'the draft is not kept');
  await drafts.waitForFunction(() => location.hash.includes('edits='));
  const draftLink = await drafts.evaluate(() => location.hash);
  const theirs = fallback.replace(/\n$/, '\n// their version\n');
  const theirLink = `#example=fallback&edits=${packed({ 'src/Fallback.luc': theirs })}`;
  const stored = () => drafts.evaluate(() => JSON.parse(localStorage.getItem('lucid-playground:example=fallback')).edits['src/Fallback.luc']);
  const mineCount = () => drafts.evaluate(() => Object.keys(localStorage).filter(k => k.startsWith('lucid-playground:project:')).length);
  for (let i = 0; i < 2; i++) {
    await drafts.goto(`${playground}${theirLink}`);
    await drafts.reload();
    await drafts.locator('[data-lucid][data-state="ok"]').waitFor();
    assert.equal(await textOf(drafts), theirs, 'the link does not open its files');
    assert.deepEqual(await drafts.evaluate(() => [window.__playground.origin, window.__playground.project?.name, window.__playground.example.key]), ['project', 'Fallback', 'example=fallback'], 'the link does not open as a project');
    assert.match(await drafts.locator('[data-status]').textContent(), /Your project, saved in this browser/);
    assert.match(await drafts.locator('#pg-example').inputValue(), /^project=/);
    assert.equal(await stored(), mine, 'the link replaced the draft');
    assert.equal(await mineCount(), 1, 'the same link opened another project');
  }
  await drafts.waitForFunction(() => location.hash.startsWith('#project='));
  await drafts.goto(`${playground}${draftLink}`);
  await drafts.reload();
  await drafts.locator('[data-lucid][data-state="ok"]').waitFor();
  assert.deepEqual(await drafts.evaluate(() => [window.__playground.origin, window.__playground.project]), ['draft', null], 'the link of the draft does not open the draft');
  assert.equal(await textOf(drafts), mine);
  assert.equal(await mineCount(), 1);
  await drafts.goto(`${playground}#example=fallback`);
  await drafts.reload();
  await drafts.locator('[data-lucid][data-state="ok"]').waitFor();
  assert.equal(await textOf(drafts), mine, 'the draft does not open without a link');
  await drafts.locator('.pg-input').press('Control+End');
  await drafts.keyboard.type('// and mine');
  await drafts.waitForFunction(() => window.__playground.origin === 'draft');
  assert.equal(await stored(), `${mine}// and mine`);
  await drafts.click('[data-reset]');
  assert.equal(await textOf(drafts), fallback);
  assert.equal(await drafts.evaluate(() => localStorage.getItem('lucid-playground:example=fallback')), null, 'Reset keeps the draft');
  assert.equal(await drafts.evaluate(() => document.activeElement.dataset.undo), '', 'the focus is not on Undo after Reset');
  await drafts.click('[data-status] [data-undo]');
  assert.equal(await textOf(drafts), `${mine}// and mine`, 'Undo does not bring the draft back');
  assert.equal(await stored(), `${mine}// and mine`);
  await drafts.goto(`${playground}#example=asset-reader`);
  await drafts.reload();
  await drafts.locator('[data-lucid][data-state="ok"]').waitFor();
  const readerManifest = await drafts.evaluate(() => window.__playground.files.get('lucid.json').text);
  const former = readerManifest.replace('  "out_dir": "contracts",\n', '  "out_dir": "contracts",\n  "deny_warnings": true,\n');
  assert.notEqual(former, readerManifest);
  const notCalled = read('examples/AssetReader.luc').replace(/\n\}\s*$/, '\n\n    private fn unused(): uint {\n        return 1;\n    }\n}\n');
  await drafts.evaluate(([manifest, source]) => localStorage.setItem('lucid-playground:example=asset-reader', JSON.stringify({ edits: { 'lucid.json': manifest, 'src/AssetReader.luc': source }, active: 'lucid.json' })), [former, notCalled]);
  await drafts.reload();
  await drafts.locator('[data-lucid][data-state="error"]').waitFor();
  assert.equal(await drafts.evaluate(() => window.__playground.origin), 'draft');
  assert.equal(await textOf(drafts), former, 'a draft does not keep its manifest');
  assert.match(await drafts.locator('[data-problems]').textContent(), /compilation refused: 1 warning with --deny-warnings/);
  await drafts.context().close();

  // All of the above happened while Clarinet's check was loading.
  assert.ok(asked, 'Clarinet\'s check was not requested by itself');
  assert.equal(await page.evaluate(() => window.__playground.checkStatus), 'loading');
  assert.match(await clarinet.textContent(), /Loading Clarinet/);

  // 11. Validation by Clarinet's check when it arrives, with no click, then the SDK, by itself too,
  // and calls; every contract of a project validated, and a call to one that is not the first.
  await page.selectOption('#pg-example', 'example=token');
  await lucid.and(page.locator('[data-state="ok"]')).waitFor();
  release();
  await clarinet.and(page.locator('[data-state="ok"]')).waitFor({ timeout: 120000 });
  assert.match(await clarinet.textContent(), /Validated by Clarinet/);
  assert.deepEqual((await built(page)).diagnostics, [], 'Clarinet finds something in the token example');
  // The session that each check starts from, prepared while Clarinet loaded: the first validation
  // takes the time of the next ones, a fraction of the preparation.
  const { prepare: prepared, validations: [firstCheck] } = await page.evaluate(() => window.__playground.timings);
  assert.ok(prepared > 0, 'Clarinet\'s check does not prepare its session while it loads');
  assert.ok(firstCheck.took < prepared / 2, `the first validation (${firstCheck.took} ms) does not start from the session prepared (${prepared} ms)`);
  await page.locator('[data-call]').waitFor({ timeout: 120000 });
  const callWith = async (fn, args, sender = 'deployer', contract) => {
    if (contract) await page.selectOption('[data-contract]', contract);
    await page.selectOption('[data-fn]', fn);
    for (const [i, v] of args.entries()) await page.fill(`[data-arg="${i}"]`, v);
    await page.selectOption('[data-sender]', { label: sender });
    const before = await page.locator('[data-log] > li').count();
    await page.click('[data-go]');
    await page.locator('[data-log] > li').nth(before).waitFor();
    return page.locator('[data-log] > li').first();
  };
  // In Lucid, the panel's language by default: the arguments, the results and the events.
  const wallet = 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5';
  const minted = await callWith('mint', [`'${wallet}`, '100']);
  assert.equal(await minted.locator('.pg-log__result').textContent(), 'ok(true)');
  assert.equal(await minted.locator('.pg-events').textContent(), `token.mint(100, '${wallet})`);
  const balance = await callWith('balance', [`'${wallet}`]);
  assert.equal(await balance.locator('.pg-log__result').textContent(), '100');
  const refused = await callWith('mint', [`'${wallet}`, '100'], 'wallet_1');
  assert.equal(await refused.locator('.pg-log__result').textContent(), 'err(100)');
  // The error constant of that value, from the contract's catalogue (step 21e): its name, said
  // with the result.
  assert.equal(await refused.locator('.pg-log__out').textContent(), 'err(100) · OWNER_ONLY');
  assert.equal(await page.locator('[data-run] [data-said]').textContent(), `mint('${wallet}, 100): err(100), OWNER_ONLY`);
  await page.selectOption('#pg-example', 'template=marketplace');
  await clarinet.and(page.locator('[data-state="ok"]')).waitFor({ timeout: 60000 });
  await page.locator('[data-call]').waitFor({ timeout: 60000 });
  const market = await page.evaluate(() => window.__playground.timings.validations.at(-1));
  assert.equal(market.contracts, 3);
  assert.deepEqual(await page.locator('[data-contract] option').allTextContents(), ['clarity-coin', 'collectible', 'marketplace']);
  assert.equal(await page.inputValue('[data-contract]'), 'marketplace', 'the run panel is not on the contract in the editor');
  const nft = await callWith('mint', [], 'wallet_1', 'collectible');
  assert.equal(await nft.locator('.pg-log__result').textContent(), 'ok(1)');
  assert.match(await nft.textContent(), /collectible, by wallet_1/);
  const owner = await callWith('get-owner', ['1'], 'deployer', 'collectible');
  assert.equal(await owner.locator('.pg-log__result').textContent(), `ok(some('${wallet}))`);
  // An error constant with its doc: its name and the summary of its doc beside the result, in
  // Lucid and in Clarity; a native error, which no constant of the contract holds, alone.
  const notHeld = await callWith('list-for-sale', ['1', '10'], 'deployer', 'collectible');
  assert.equal(await notHeld.locator('.pg-log__out').textContent(), 'err(400) · OWNER_ONLY — The caller does not hold the NFT, or is not the seller of its listing.');
  const native = await callWith('transfer', ['99', `'${wallet}`, `'${wallet}`], 'wallet_1', 'collectible');
  assert.equal(await native.locator('.pg-log__out').textContent(), 'err(2)');
  await page.click('[data-lang-switch] [data-lang="clarity"]');
  assert.deepEqual(await page.locator('[data-log] > li .pg-log__out').evaluateAll(outs => outs.slice(0, 2).map(o => o.textContent)), ['(err u2)', '(err u400) · OWNER_ONLY — The caller does not hold the NFT, or is not the seller of its listing.']);
  await page.click('[data-lang-switch] [data-lang="lucid"]');

  // A function that calls itself, which Clarinet refuses without a position: lucidc refuses it
  // first, at the call that closes the cycle, listed at its line and underlined.
  await page.selectOption('#pg-example', 'example=token');
  await clarinet.and(page.locator('[data-state="ok"]')).waitFor({ timeout: 60000 });
  const recursive = token.replace(/\n\}\s*$/, '\n\n    private fn count_down(n: uint): uint {\n        if n == 0 {\n            return 0;\n        }\n        return count_down(n - 1);\n    }\n}\n');
  await page.locator('.pg-input').fill(recursive);
  await lucid.and(page.locator('[data-state="error"]')).waitFor({ timeout: 30000 });
  const recursionAt = `${lineOf(recursive, 'return count_down(n - 1)')}:${columnOf(recursive, 'count_down(n - 1)')}`;
  const recursion = await problemsListed(page);
  assert.equal(recursion.length, 1, `Problems does not list the recursion alone: ${JSON.stringify(recursion)}`);
  assert.deepEqual([recursion[0].severity, recursion[0].rule, recursion[0].file, recursion[0].at], ['error', 'types', 'src/Token.luc', recursionAt]);
  assert.match(recursion[0].message, /^recursive call count_down → count_down: Clarity has no recursion/);
  assert.equal(await underlined(page), 'count_down(n - 1)', 'the recursion is not underlined at the call');
  assert.match(await page.locator('[data-run]').textContent(), /Nothing to run: lucidc refused the project/);

  // 12. A load that fails says so, and a retry loads it: Clarinet's check, then the SDK, which
  // the validation does not need.
  const failing = watch(await (await browser.newContext()).newPage());
  let failures = 0;
  await failing.route('**/clarinet_bg*.wasm', route => (failures++ === 0 ? route.abort('internetdisconnected') : route.continue()));
  let sdkFailures = 0;
  await failing.route('**/clarinet_sdk_bg*.wasm', route => (sdkFailures++ === 0 ? route.abort('internetdisconnected') : route.continue()));
  await failing.goto(playground);
  await failing.locator('[data-clarinet]', { hasText: 'Not validated: Clarinet could not be loaded' }).waitFor({ timeout: 60000 });
  assert.match(await failing.locator('[data-run]').textContent(), /could not be loaded/);
  await failing.click('[data-run] [data-load]');
  await failing.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await failing.locator('[data-run]', { hasText: 'The SDK that runs the project could not be loaded' }).waitFor({ timeout: 120000 });
  await failing.click('[data-run] [data-load]');
  await failing.locator('[data-call]').waitFor({ timeout: 120000 });
  await failing.context().close();

  // 13. A visitor who asks to save data loads nothing until the button, which loads both.
  const saver = watch(await (await browser.newContext()).newPage());
  await saver.addInitScript(() => Object.defineProperty(Navigator.prototype, 'connection', { configurable: true, get: () => ({ saveData: true }) }));
  const sdkRequests = [];
  saver.on('request', r => { if (/clarinet_(sdk_)?bg/.test(r.url())) sdkRequests.push(r.url()); });
  await saver.goto(playground);
  await saver.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  await saver.waitForTimeout(3000);
  assert.deepEqual(sdkRequests, [], 'Clarinet loaded although the browser asks to save data');
  assert.equal(await saver.evaluate(() => window.__playground.checkStatus), 'save-data');
  const load = saver.locator('[data-run] [data-load]');
  assert.match(await load.textContent(), /^Load Clarinet \([\d.]+ MB\)$/);
  assert.match(await saver.locator('[data-run]').textContent(), /save data/);
  await load.click();
  await saver.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await saver.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.equal(sdkRequests.length, 2, 'the button does not load Clarinet\'s check and the SDK, once each');
  const [checkLoad, sdkLoad] = await saver.evaluate(() => [window.__playground.timings.checkLoad, window.__playground.timings.sdkLoad]);
  await saver.context().close();

  // 14. Clarinet's lints and errors at their Lucid line (v0.16, step 16f), with the origin
  // clarinet, counted in the list of files: an unused constant, a lint that Lucid relays; the
  // same silenced by `@allow`; an error that only Clarinet finds, in a `clarity` block; and two
  // contracts refused at once, each at its line.
  const lints = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await lints.goto(`${playground}#example=token`);
  await lints.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  const checkedLucid = lints.locator('[data-lucid]');
  const checking = lints.locator('[data-clarinet]');
  const validated = async (state, change) => {
    await rebuilt(lints, change);
    await lints.waitForFunction(s => {
      const p = window.__playground;
      return p.verdict?.generation === p.generation && document.querySelector('[data-clarinet]').dataset.state === s;
    }, state, { timeout: 60000 });
  };
  const spare = token.replace('    const OWNER = tx.sender;\n', '    const OWNER = tx.sender;\n    const SPARE = 5u;\n');
  assert.notEqual(spare, token, 'the token example changed: update tests/playground.mjs');
  await validated('ok', () => lints.locator('.pg-input').fill(spare));
  const lintAt = `${lineOf(spare, 'SPARE')}:${columnOf(spare, 'SPARE')}`;
  const lintItems = await problemsListed(lints);
  assert.equal(lintItems.length, 1, `Problems does not list the lint alone: ${JSON.stringify(lintItems)}`);
  assert.deepEqual(lintItems[0], { file: 'src/Token.luc', severity: 'warning', rule: 'clarinet:unused_const', origin: 'clarinet', message: 'constant SPARE is never used', at: lintAt, line: 'const SPARE = 5u;' });
  // Its `?`, to the section of Warnings on the lints of Clarinet (step 17m), in a new tab, which
  // its name says (step 21c).
  assert.equal(await lints.locator('[data-problems] .pg-help').getAttribute('href'), '../docs/warnings/#lints-of-clarinet');
  assert.deepEqual(await lints.locator('[data-problems] .pg-help').evaluate(a => [a.target, a.rel, a.title, a.getAttribute('aria-label'), a.textContent]), ['_blank', 'noopener', 'clarinet:unused_const, in Warnings and lints (opens in a new tab)', 'clarinet:unused_const, in Warnings and lints, opens in a new tab', '?']);
  assert.equal(await lints.locator('.pg-layer .pg-mark--warning').allTextContents().then(t => t.join('')), 'SPARE', 'the lint is not underlined at the constant');
  assert.match(await lints.locator('[data-files] [data-path="src/Token.luc"]').textContent(), /1 warning/);
  assert.equal(await checkedLucid.getAttribute('data-state'), 'ok');
  const allowing = spare.replace('\ncontract Token {', '\n@allow(clarinet:unused_const)\ncontract Token {');
  await validated('ok', () => lints.locator('.pg-input').fill(allowing));
  assert.deepEqual(await problemsListed(lints), [], '@allow does not silence the lint');
  const blocked = spare.replace('    readonly fn count(who: principal): uint {', '    readonly fn plus(x: uint): uint {\n        return clarity<uint> { (+ x 1) };\n    }\n\n    readonly fn count(who: principal): uint {');
  await validated('error', () => lints.locator('.pg-input').fill(blocked));
  assert.match(await checking.textContent(), /Refused by Clarinet: 1 error/);
  assert.equal(await checkedLucid.getAttribute('data-state'), 'ok', 'lucidc should compile the clarity block');
  const blockAt = `${lineOf(blocked, '(+ x 1)')}:${columnOf(blocked, '(+ x 1)')}`;
  const blockItems = await problemsListed(lints);
  assert.equal(blockItems.length, 1, `Problems does not list the error alone: ${JSON.stringify(blockItems)}`);
  assert.deepEqual([blockItems[0].severity, blockItems[0].rule, blockItems[0].file, blockItems[0].at], ['error', 'clarinet', 'src/Token.luc', blockAt]);
  assert.match(blockItems[0].message, /^generated contract: expecting expression of type 'uint', found 'int'/);
  assert.equal(await underlined(lints), '(+ x 1)', 'the error is not underlined at the clarity block');
  assert.match(await lints.locator('[data-files] [data-path="src/Token.luc"]').textContent(), /1 error/);
  // Problems, a tab beside the run (step 17k), its count coloured by the worst.
  assert.equal(await lints.locator('[data-problems-count]').textContent(), '1');
  assert.equal(await lints.locator('[data-problems-count]').getAttribute('data-severity'), 'error');
  await lints.click('[data-bottom="problems"]');
  await lints.locator('[data-problems] [data-problem]').first().click();
  assert.equal(await lints.locator('.pg-input').evaluate(t => t.value.slice(t.selectionStart, t.selectionEnd)), '(+ x 1)', 'the error does not select its range');
  // A second contract refused too, by New contract: both errors listed, each at its line in its file.
  await lints.click('[data-new-contract]');
  await lints.fill('#pg-new-input', 'Vault');
  await rebuilt(lints, () => lints.press('#pg-new-input', 'Enter'));
  const vault = 'contract Vault {\n    readonly fn less(x: uint): uint {\n        return clarity<uint> { (- x 1) };\n    }\n}\n';
  await validated('error', () => lints.locator('.pg-input').fill(vault));
  assert.match(await checking.textContent(), /Refused by Clarinet: 2 errors/);
  const twice = await problemsListed(lints);
  assert.equal(twice.length, 2, `Problems does not list both errors: ${JSON.stringify(twice)}`);
  assert.deepEqual(twice.map(p => [p.file, p.at, p.origin]), [['src/Token.luc', blockAt, 'clarinet'], ['src/Vault.luc', '3:32', 'clarinet']]);
  for (const path of ['src/Token.luc', 'src/Vault.luc']) assert.match(await lints.locator(`[data-files] [data-path="${path}"]`).textContent(), /1 error/);
  assert.match(await lints.locator('[data-run]').textContent(), /Clarinet refused the project/);
  // The panel as an editor's (step 17m): by file, with its count, those with an error first; in a
  // file, by rule and message, the errors first, a count when more than one, each place a row with
  // the line of the file there, which selects it; the code spans of a message as code, never its
  // backquotes, the message on one line, its whole in its title, and `?` to its section of
  // Warnings, which the site has; each group folded and unfolded by the keyboard, and kept so across
  // builds; nothing wider than the panel at 390 pixels, each target of 24 pixels at least.
  await open(lints, 'src/Token.luc');
  const bangs = token.replace('require(amount > 0, ZERO_AMOUNT);', 'let unused = 1;\n        let _a = mints[to]!;\n        let _b = mints[to]!;\n        require(amount > 0, ZERO_AMOUNT);');
  await validated('error', () => lints.locator('.pg-input').fill(bangs));
  assert.deepEqual(await lints.locator('[data-problems] .pg-pfile__head').allTextContents(), ['src/Vault.luc · 1', 'src/Token.luc · 3']);
  const bangAt = lineOf(bangs, 'let _a'), bangColumn = columnOf(bangs, 'mints[to]!');
  assert.deepEqual((await problemsListed(lints)).map(p => [p.file, p.severity, p.rule, p.at, p.line]), [
    ['src/Vault.luc', 'error', 'clarinet', '3:32', 'return clarity<uint> { (- x 1) };'],
    ['src/Token.luc', 'warning', 'unused-binding', `${bangAt - 1}:13`, 'let unused = 1;'],
    ['src/Token.luc', 'warning', 'unwrap-panic', `${bangAt}:${bangColumn}`, 'let _a = mints[to]!;'],
    ['src/Token.luc', 'warning', 'unwrap-panic', `${bangAt + 1}:${bangColumn}`, 'let _b = mints[to]!;'],
  ]);
  const panic = lints.locator('[data-problems] [data-rule="unwrap-panic"]');
  assert.equal(await panic.locator('.pg-prule__n').textContent(), '×2');
  assert.ok(!(await lints.locator('[data-problems]').textContent()).includes('`'), 'a backquote in Problems');
  assert.deepEqual(await panic.locator('.pg-prule__msg code').allTextContents(), ['!', '?? return err(…)', '?', 'match', '@allow(unwrap-panic)']);
  assert.match(await panic.locator('[data-fold]').getAttribute('title'), /^! aborts the transaction without an error code .* say so with @allow\(unwrap-panic\)$/);
  assert.ok(await panic.locator('.pg-prule__msg').evaluate(m => m.getBoundingClientRect().height < 24 && m.scrollWidth > m.clientWidth), 'the message is not one line, cut');
  assert.equal(await panic.locator('.pg-ploc__mark').first().textContent(), 'mints[to]!');
  const helps = await lints.locator('[data-problems] .pg-help').evaluateAll(links => links.map(a => a.getAttribute('href')));
  assert.deepEqual(helps, ['../docs/warnings/#unused-binding', '../docs/warnings/#unwrap-panic']);
  const warningsPage = readFileSync(join(dist, 'docs', 'warnings', 'index.html'), 'utf8');
  const sections = [...read('docs/warnings.md').matchAll(/^### `([a-z-]+)`$/gm)].map(m => m[1]);
  assert.ok(sections.length > 15);
  for (const anchor of [...sections, 'lints-of-clarinet']) assert.ok(warningsPage.includes(`id="${anchor}"`), `docs/warnings has no #${anchor}`);
  await panic.locator('[data-problem]').nth(1).click();
  assert.deepEqual(await lints.locator('.pg-input').evaluate(t => [t.value.slice(0, t.selectionStart).split('\n').length, t.value.slice(t.selectionStart, t.selectionEnd)]), [bangAt + 1, 'mints[to]!'], 'a place does not select its range');
  // The keyboard: left folds the file, right unfolds it; down to the rule; Enter folds it, kept
  // across a build; Space unfolds it; down to a place, left back to its rule.
  const tokenHead = lints.locator('[data-problems] [data-file="src/Token.luc"] > [data-fold]');
  const focusedRow = () => lints.evaluate(() => { const e = document.activeElement; return `${e.closest('[data-rule]')?.dataset.rule ?? e.closest('[data-file]')?.dataset.file}${e.hasAttribute('data-problem') ? ' place' : ''}`; });
  await tokenHead.focus();
  await lints.keyboard.press('ArrowLeft');
  assert.equal(await tokenHead.getAttribute('aria-expanded'), 'false');
  assert.ok(await panic.isHidden(), 'a file folded shows its problems');
  await lints.keyboard.press('ArrowRight');
  assert.equal(await tokenHead.getAttribute('aria-expanded'), 'true');
  for (const key of ['ArrowDown', 'ArrowDown', 'ArrowDown']) await lints.keyboard.press(key);
  assert.equal(await focusedRow(), 'unwrap-panic');
  await lints.keyboard.press('Enter');
  assert.equal(await panic.locator('[data-fold]').getAttribute('aria-expanded'), 'false');
  assert.ok(await panic.locator('[data-problem]').first().isHidden(), 'a rule folded shows its places');
  await lints.locator('.pg-input').press('Control+End');
  await validated('error', () => lints.keyboard.type('// folded\n'));
  assert.equal(await panic.locator('[data-fold]').getAttribute('aria-expanded'), 'false', 'a rule folded unfolds at the next build');
  await panic.locator('[data-fold]').focus();
  await lints.keyboard.press('Space');
  assert.equal(await panic.locator('[data-fold]').getAttribute('aria-expanded'), 'true');
  await lints.keyboard.press('ArrowDown');
  assert.equal(await focusedRow(), 'unwrap-panic place');
  await lints.keyboard.press('ArrowLeft');
  assert.equal(await focusedRow(), 'unwrap-panic');
  await lints.keyboard.press('Home');
  assert.equal(await focusedRow(), 'src/Vault.luc');
  await lints.setViewportSize({ width: 390, height: 844 });
  const fit = await lints.evaluate(() => {
    const panel = document.querySelector('#pg-problems-panel');
    const targets = [...panel.querySelectorAll('button, a')].map(e => e.getBoundingClientRect());
    return { page: document.documentElement.scrollWidth, panel: panel.scrollWidth - panel.clientWidth, right: Math.max(...targets.map(r => r.right)), small: targets.filter(r => r.width < 24 || r.height < 24).length };
  });
  assert.deepEqual(fit, { page: 390, panel: 0, right: Math.min(fit.right, 390), small: 0 }, `Problems overflows at 390 pixels: ${JSON.stringify(fit)}`);
  await lints.context().close();

  // The time from the navigation to the first validation, nothing held back.
  const timed = watch(await (await browser.newContext()).newPage());
  await timed.goto(`${playground}#example=token`);
  await timed.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  const { firstValidated, prepare: preparedIn, validations: [shownFirst] } = await timed.evaluate(() => window.__playground.timings);
  await timed.context().close();

  // 15. Dependencies fetched (v0.16, step 16b-3). Two contracts written for this test, served as
  // if deployed at an address that nobody holds (a hash of a sentence): a price feed, and an oracle
  // that reads it and takes a SIP-010 token, a trait that the compiler knows. Each request to
  // Hiro's API is answered here, never sent: 404 for anything else.
  const ADDRESS = 'SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF';
  const [FEED, ORACLE] = [`${ADDRESS}.price-feed`, `${ADDRESS}.price-oracle`];
  const response = (ok, error) => ({ type: { response: { ok, error } } });
  const deployedHere = {
    [FEED]: { height: 41, source: ';; A price feed, written for the tests of the playground and served as if deployed.\n(define-data-var price uint u100)\n(define-read-only (get-price) (if (> (var-get price) u0) (ok (var-get price)) (err u1)))\n(define-public (set-price (new uint)) (begin (var-set price new) (ok true)))\n',
      functions: [{ name: 'get-price', access: 'read_only', args: [], outputs: response('uint128', 'uint128') }, { name: 'set-price', access: 'public', args: [{ name: 'new', type: 'uint128' }], outputs: response('bool', 'none') }], variables: [{ name: 'price', type: 'uint128', access: 'variable' }] },
    [ORACLE]: { height: 42, source: ";; Reads the feed of its deployer, and takes a SIP-010 token, whose trait the compiler knows.\n(use-trait ft 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait)\n(define-read-only (get-price) (contract-call? .price-feed get-price))\n(define-public (accepts (token <ft>)) (ok (contract-of token)))\n",
      functions: [{ name: 'accepts', access: 'public', args: [{ name: 'token', type: 'trait_reference' }], outputs: response('principal', 'none') }, { name: 'get-price', access: 'read_only', args: [], outputs: response('uint128', 'uint128') }], variables: [] },
  };
  const served = id => JSON.stringify({ functions: deployedHere[id].functions, variables: deployedHere[id].variables, maps: [], fungible_tokens: [], non_fungible_tokens: [], epoch: 'Epoch30', clarity_version: 'Clarity3' });
  // What the routes do: held until released, unplugged, or rate limited, for the URLs that match.
  const toHiro = [];
  let held = null, unplugged = null, limited = null;
  const holding = pattern => { let release; held = { pattern, gate: new Promise(done => (release = done)) }; return release; };
  const deps = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  const hiro = async route => {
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
  };
  await deps.route(HIRO, hiro);
  await deps.goto(`${playground}#example=token`);
  await deps.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  const projectOf = p => p.evaluate(() => Object.fromEntries([...window.__playground.files].map(([path, f]) => [path, f.text])));
  const before = await projectOf(deps);
  const tokenManifest = before['lucid.json'];
  const formError = deps.locator('[data-new] [data-form-error]');
  const progress = deps.locator('[data-new] [data-form-progress]');
  const addDependency = async id => {
    if (await deps.locator('[data-new]').isHidden()) await deps.click('[data-add-dependency]');
    await deps.fill('#pg-new-input', id);
    await deps.press('#pg-new-input', 'Enter');
  };
  // Refused before the network: a contract that the compiler knows, with the message of `deps add`.
  await addDependency('SP000000000000000000002Q6VF78.pox-4');
  assert.equal(await formError.textContent(), '`SP000000000000000000002Q6VF78.pox-4` is known to the compiler, and Clarinet provides it: a source imports it with no dependency');
  assert.deepEqual(toHiro, [], 'a refused id asks the network');
  // A testnet id asks the API of testnet, which does not have it: nothing else toHiro, nothing written.
  const nowhere = 'ST3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZPXDPX6Y.nowhere';
  await deps.fill('#pg-new-input', nowhere);
  assert.match(await deps.locator('[data-new] [data-form-hint]').textContent(), /api\.testnet\.hiro\.so \(testnet\)/);
  await deps.press('#pg-new-input', 'Enter');
  await formError.and(deps.locator(':not([hidden])')).waitFor();
  assert.equal(await formError.textContent(), `\`${nowhere}\` is not deployed: https://api.testnet.hiro.so does not have it`);
  assert.deepEqual(toHiro, [`https://api.testnet.hiro.so/v2/contracts/interface/ST3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZPXDPX6Y/nowhere`]);
  assert.match(await progress.textContent(), /Nothing written/);
  assert.deepEqual(await projectOf(deps), before, 'a contract that the node lacks changed the project');
  // The network gone at the second contract, rate limited at the first: nothing written either.
  unplugged = /source\/SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\/price-feed/;
  await addDependency(ORACLE);
  await deps.waitForFunction(() => !document.querySelector('[data-new]').classList.contains('is-fetching') && !document.querySelector('[data-new] [data-form-error]').hidden);
  assert.equal(await formError.textContent(), 'api.hiro.so could not be reached: this browser is offline, or it refused the answer.');
  assert.equal(toHiro.length, 5, 'the oracle and the interface of the feed were not toHiro before the failure');
  assert.deepEqual(await projectOf(deps), before, 'a failure of the network changed the project');
  unplugged = null;
  limited = /interface\/SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\/price-oracle/;
  await addDependency(ORACLE);
  await deps.waitForFunction(() => /HTTP 429/.test(document.querySelector('[data-new] [data-form-error]').textContent));
  assert.match(await formError.textContent(), /^api\.hiro\.so refused the request: too many requests \(HTTP 429\)\. Wait a minute/);
  assert.deepEqual(await projectOf(deps), before);
  limited = null;
  // Cancelled while it waits for the node.
  let letGo = holding(/interface\/SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\/price-oracle/);
  await addDependency(ORACLE);
  await deps.locator('[data-new].is-fetching').waitFor();
  assert.equal(await progress.textContent(), 'Fetching price-oracle…');
  await deps.click('[data-new] [data-form-cancel]');
  assert.equal(await progress.textContent(), 'Cancelled: nothing written.');
  letGo();
  held = null;
  assert.deepEqual(await projectOf(deps), before, 'a cancel changed the project');
  // Added: the oracle, then the feed that its source names, its progress shown while it waits;
  // not the SIP-010 trait, which the compiler knows. What `lucidc deps add` writes: each source, the
  // interface as served beside the oracle, the epoch and the version beside the feed, the entries
  // in lucid.json in its layout, with their height.
  letGo = holding(/interface\/SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\/price-feed/);
  toHiro.length = 0;
  await addDependency(ORACLE);
  // Counted as it goes: the contracts fetched, and those known to fetch so far (step 17k).
  await deps.waitForFunction(() => /1 fetched/.test(document.querySelector('[data-new] [data-form-progress]').textContent));
  assert.equal(await progress.textContent(), 'Fetching price-feed, named by price-oracle… 1 fetched');
  await rebuilt(deps, letGo);
  held = null;
  assert.deepEqual(toHiro.map(u => new URL(u).pathname.split('/').slice(3).join('/')), [`interface/${ADDRESS}/price-oracle`, `source/${ADDRESS}/price-oracle`, `interface/${ADDRESS}/price-feed`, `source/${ADDRESS}/price-feed`]);
  assert.ok(toHiro.every(u => u.startsWith('https://api.hiro.so/')), 'a mainnet id asks another node');
  assert.ok(await deps.locator('[data-new]').isHidden(), 'the form stays open once the dependency is added');
  const added = await projectOf(deps);
  const entryOf = (id, height) => `    { "name": "${id}", "source": "deps/${id}.clar", "publish_height": ${height} }`;
  assert.equal(added['lucid.json'], tokenManifest.replace('  ]\n}', `  ],\n  "dependencies": [\n${entryOf(ORACLE, 42)},\n${entryOf(FEED, 41)}\n  ]\n}`), 'lucid.json is not edited as lucidc deps add edits it');
  assert.equal(added[`deps/${ORACLE}.clar`], deployedHere[ORACLE].source);
  assert.equal(added[`deps/${ORACLE}.json`], served(ORACLE), 'the interface is not written as served');
  assert.equal(added[`deps/${FEED}.clar`], deployedHere[FEED].source);
  assert.equal(added[`deps/${FEED}.json`], '{"clarity_version":"Clarity3","epoch":"Epoch30"}\n');
  assert.equal(Object.keys(added).length, 6);
  assert.equal(await deps.evaluate(() => window.__playground.active), `deps/${ORACLE}.clar`);
  assert.match(await deps.locator('[data-status]').textContent(), /^Added price-oracle and 1 contract that it names\.\s*Undo$/);
  assert.equal(await deps.locator('[data-status] .pg-status__text').getAttribute('title'), `Added ${ORACLE} and 1 contract that it names.`, 'the message does not give the id in its title');
  // Under Dependencies, by their names, read-only, their interfaces left out of the list (step 17k).
  assert.equal(await deps.locator('.pg-files__group h3').textContent(), 'Dependencies');
  assert.equal(await deps.locator(`[data-files] [data-path="deps/${FEED}.clar"]`).textContent(), 'deps/price-feed.clar deployed, read-only');
  assert.equal(await deps.locator(`[data-files] [data-path="deps/${FEED}.clar"]`).getAttribute('title'), `deps/${FEED}.clar`);
  assert.equal(await deps.locator(`[data-files] [data-path="deps/${ORACLE}.json"]`).count(), 0, 'the interface of a dependency is in the list');
  assert.equal(await deps.locator('[data-file-path]').textContent(), 'deps/price-oracle.clar');
  assert.equal(await deps.locator('.pg-input').getAttribute('readonly'), '', 'the source of a deployed contract is not read-only');
  assert.ok(await deps.locator('[data-rename-file]').isHidden(), 'a deployed contract offers Rename');
  const fetchTimings = await deps.evaluate(() => window.__playground.timings.fetch);
  // Undone as a whole, then added again.
  await rebuilt(deps, () => deps.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(deps), before, 'Undo does not give the project back');
  await rebuilt(deps, () => addDependency(ORACLE));
  assert.deepEqual(await projectOf(deps), added);
  // Called from Lucid, typed by the interface: a contract that reads the oracle builds.
  await deps.click('[data-new-contract]');
  await deps.fill('#pg-new-input', 'Reader');
  await deps.press('#pg-new-input', 'Enter');
  await rebuilt(deps, () => deps.locator('.pg-input').fill(`import oracle from '${ORACLE};\n\ncontract Reader {\n    readonly fn price(): Result<uint, uint> {\n        return oracle.get_price();\n    }\n}\n`));
  assert.deepEqual((await built(deps)).contracts.map(c => c.name), ['token', 'reader']);
  assert.match((await built(deps)).contracts[1].clarity, new RegExp(`\\(contract-call\\? '${ADDRESS}\\.price-oracle get-price\\)`));
  // Validated by Clarinet, then deployed by the SDK, the dependencies first, each in its epoch;
  // each called.
  await deps.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await deps.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.deepEqual(await deps.locator('[data-contract] option').allTextContents(), ['token', 'reader', 'price-feed', 'price-oracle']);
  const callHere = async (contract, fn, args = []) => {
    await deps.selectOption('[data-contract]', contract);
    await deps.selectOption('[data-fn]', fn);
    for (const [i, v] of args.entries()) await deps.fill(`[data-arg="${i}"]`, v);
    const count = await deps.locator('[data-log] > li').count();
    await deps.click('[data-go]');
    await deps.locator('[data-log] > li').nth(count).waitFor();
    return deps.locator('[data-log] > li .pg-log__result').first().textContent();
  };
  assert.equal(await callHere('reader', 'price'), 'ok(100)');
  assert.equal(await callHere(FEED, 'set-price', ['7']), 'ok(true)');
  assert.equal(await callHere(ORACLE, 'get-price'), 'ok(7)');
  // The link carries the fetched files, like any edit: another browser opens them and builds.
  await deps.waitForFunction(() => location.hash.includes('edits=') && window.__playground.link?.fits);
  await deps.waitForFunction(() => !window.__playground.linkPending);
  const linked = await fresh(deps.url().slice(playground.length));
  assert.deepEqual(await projectOf(linked), await projectOf(deps), 'the link does not carry the fetched files');
  assert.deepEqual((await built(linked)).contracts.map(c => c.name), ['token', 'reader']);
  await linked.context().close();
  // A dependency that lucid.json names and the project lacks: its error, in Problems and in the list
  // of files, offers Fetch, which fetches it into the source that the manifest gives and sets its
  // height in its entry.
  await deps.click('[data-reset]');
  await deps.locator('[data-lucid][data-state="ok"]').waitFor();
  await open(deps, 'lucid.json');
  const naming = tokenManifest.replace('  ]\n}', `  ],\n  "dependencies": [\n    { "name": "${FEED}", "source": "deps/feed.clar" }\n  ]\n}`);
  await rebuilt(deps, () => deps.locator('.pg-input').fill(naming));
  const missingProblem = deps.locator('[data-problems] [data-rule]', { hasText: `deps/feed.clar: missing; lucidc deps add ${FEED} fetches` });
  assert.equal(await missingProblem.count(), 1, 'the missing dependency is not in Problems');
  const missingRow = deps.locator('[data-files] .pg-missing');
  assert.match(await missingRow.textContent(), /^deps\/feed\.clar missing, with its interface\s*Fetch$/);
  assert.equal(await missingRow.locator('[data-fetch]').getAttribute('aria-label'), `Fetch ${FEED}`);
  toHiro.length = 0;
  await deps.click('[data-bottom="problems"]');
  await rebuilt(deps, () => missingProblem.locator('[data-fetch]').click());
  assert.equal(toHiro.length, 2);
  const fetchedHere = await projectOf(deps);
  assert.equal(fetchedHere['deps/feed.clar'], deployedHere[FEED].source);
  assert.equal(fetchedHere['deps/feed.json'], served(FEED));
  assert.equal(fetchedHere['lucid.json'], naming.replace('deps/feed.clar" }', 'deps/feed.clar", "publish_height": 41 }'), 'the height is not set in the entry, in its layout');
  assert.equal(await deps.locator('[data-lucid]').getAttribute('data-state'), 'ok');
  assert.equal(await deps.locator('[data-files] .pg-missing').count(), 0);
  assert.match(await deps.locator('[data-status]').textContent(), /Fetched price-feed\./);
  // A dependency whose code at deployment pays from its deployer (v0.18), served at an address of
  // its own: Clarinet's check and the run panel fund each address that deploys, as `lucidc build`
  // does; validated, deployed, and called.
  const VAULT = 'SP2DP6AHTRJD4JGPYYRDGWCACN4D3EV6SHWA94XCQ.vault';
  deployedHere[VAULT] = { height: 43, source: ';; Seeds itself with 1 STX of its deployer at deployment, written for the tests of the playground.\n(define-read-only (reserve) (stx-get-balance (as-contract tx-sender)))\n(try! (stx-transfer? u1000000 tx-sender (as-contract tx-sender)))\n',
    functions: [{ name: 'reserve', access: 'read_only', args: [], outputs: { type: 'uint128' } }], variables: [] };
  await rebuilt(deps, () => addDependency(VAULT));
  await deps.waitForFunction(() => {
    const p = window.__playground;
    return p.verdict?.generation === p.generation && document.querySelector('[data-clarinet]').dataset.state === 'ok';
  }, null, { timeout: 120000 });
  await deps.locator(`[data-contract] option[value="${VAULT}"]`).waitFor({ state: 'attached', timeout: 120000 });
  await deps.click('[data-bottom="run"]');
  assert.equal(await callHere(VAULT, 'reserve'), '1000000');
  await deps.context().close();

  // 16. The run panel (v0.16, step 16c), in Lucid by default. A contract written for the test: its
  // arguments of each kind typed in Lucid and compiled as constants of their type, a principal
  // chosen among the accounts and the contracts and another typed, a bool a checkbox, Enter in a
  // field calls; the result written as Lucid writes it, then in Clarity once switched, the fields
  // and the names with it, and the switch kept after a reload; an argument refused at its field, in
  // Clarity and in Lucid, nothing called; an STX transfer by another sender, its cost, its event
  // and the balances that it changed; Advance N blocks, seen in `block.height` and
  // `block.burn_height`; a call refused (`err`); after a change of the contract, the calls made
  // again by Replay, on the contract as it is now.
  const PROBE = `contract Probe {
    struct Pair { left: uint, right_side: bool }

    readonly fn echo(
        n: uint,
        i: int,
        flag: bool,
        who: principal,
        target: principal,
        label: Ascii<8>,
        memo: Buff<4>,
        maybe: uint?,
        items: List<uint, 3>,
        pair: Pair,
    ): { n: uint, i: int, flag: bool, who: principal, target: principal, label: Ascii<8>, memo: Buff<4>, maybe: uint?, items: List<uint, 3>, pair: Pair } {
        return { n: n, i: i, flag: flag, who: who, target: target, label: label, memo: memo, maybe: maybe, items: items, pair: pair };
    }

    public fn pay(amount: uint, to: principal): Result<bool, uint> {
        stx.transfer(amount, tx.sender, to)?;
        return ok(true);
    }

    readonly fn heights(): { stacks: uint, burn: uint } {
        return { stacks: block.height, burn: block.burn_height };
    }

    public fn refuse(): Result<bool, uint> {
        return err(7);
    }
}
`;
  const DEPLOYER = 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM';
  const [wallet1, wallet2, wallet3] = ['ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5', 'ST2CY5V39NHDPWSXMW9QDT3HC3GD6Q6XX4CFRK9AG', 'ST2JHG361ZXG51QTKY2NQCVBPPRRE2KZB1HR05NNC'];
  const run = await fresh('#example=token');
  await run.click('[data-new-contract]');
  await run.fill('#pg-new-input', 'Probe');
  await run.press('#pg-new-input', 'Enter');
  await rebuilt(run, () => run.locator('.pg-input').fill(PROBE));
  const deployed = name => run.waitForFunction(n => {
    const s = window.__playground;
    return s.simnet && s.verdict?.generation === s.generation && s.out.contracts.some(c => c.name === n);
  }, name, { timeout: 120000 });
  await deployed('probe');
  await run.locator('[data-call]').waitFor();
  const callRun = async (how = () => run.click('[data-go]')) => {
    const count = await run.locator('[data-log] > li').count();
    await how();
    await run.locator('[data-log] > li').nth(count).waitFor();
    return run.locator('[data-log] > li').first();
  };
  const pick = async (fn, contract = 'probe') => {
    await run.selectOption('[data-contract]', contract);
    await run.selectOption('[data-fn]', fn);
  };
  await pick('echo');
  // A field per parameter, named and typed as the source writes them.
  assert.deepEqual(await run.locator('.pg-arg__label').allTextContents(), ['n uint', 'i int', 'flag bool', 'who principal', 'target principal', 'label Ascii<8>', 'memo Buff<4>', 'maybe uint?', 'items List<uint, 3>', 'pair { left: uint, right_side: bool }']);
  assert.equal(await run.locator('[data-arg="2"]').getAttribute('type'), 'checkbox', 'a bool is not a checkbox');
  // The principals offered: the accounts, then the contracts deployed, by their name.
  const offered = await run.locator('#pg-principals option').evaluateAll(os => os.map(o => [o.value, o.textContent]));
  assert.deepEqual(offered.map(o => o[1]), ['deployer', ...Array.from({ length: 8 }, (_, i) => `wallet_${i + 1}`), 'contract token', 'contract probe']);
  assert.deepEqual(offered.slice(9).map(o => o[0]), ['.token', '.probe']);
  assert.equal(await run.locator('[data-arg="3"]').getAttribute('list'), 'pg-principals');
  for (const [i, value] of [[0, '100'], [1, '-5'], [3, offered[2][0]], [4, '.token'], [5, '"hello"'], [6, '0x0102'], [7, 'some(3)'], [8, '[1, 2]'], [9, '{ left: 4, right_side: true }']]) await run.fill(`[data-arg="${i}"]`, value);
  await run.check('[data-arg="2"]');
  assert.equal(await run.locator('#pg-arg-3-note').textContent(), 'wallet_2', 'the account chosen is not named beside its field');
  const echoed = await callRun(() => run.press('[data-arg="9"]', 'Enter'));
  const echoCall = `echo(100, -5, true, '${wallet2}, .token, "hello", 0x0102, some(3), [1, 2], { left: 4, right_side: true })`;
  assert.equal(await echoed.locator('.pg-log__call').textContent(), echoCall);
  const echoLucid = `{ flag: true, i: -5, items: [1, 2], label: "hello", maybe: some(3), memo: 0x0102, n: 100, pair: { left: 4, right_side: true }, target: .token, who: '${wallet2} }`;
  assert.equal(await echoed.locator('.pg-log__result').textContent(), echoLucid);
  assert.match(await echoed.locator('.pg-log__cost').textContent(), /^runtime [\d,]+ · \d+ reads?, [\d,]+ B · \d+ writes?, [\d,]+ B$/, 'no cost for the call');
  // In Clarity: the call, the result, the fields, the names and the types.
  await run.click('[data-lang="clarity"]');
  const inClarity = run.locator('[data-log] > li').first();
  assert.equal(await inClarity.locator('.pg-log__call').textContent(), `(echo u100 -5 true '${wallet2} '${DEPLOYER}.token "hello" 0x0102 (some u3) (list u1 u2) { left: u4, right-side: true })`);
  const echoClarity = `{ flag: true, i: -5, items: (list u1 u2), label: "hello", maybe: (some u3), memo: 0x0102, n: u100, pair: { left: u4, right-side: true }, target: '${DEPLOYER}.token, who: '${wallet2} }`;
  assert.equal(await inClarity.locator('.pg-log__result').textContent(), echoClarity);
  assert.deepEqual(await run.locator('[data-arg]').evaluateAll(xs => xs.map(x => (x.type === 'checkbox' ? String(x.checked) : x.value))),
    ['u100', '-5', 'true', `'${wallet2}`, `'${DEPLOYER}.token`, '"hello"', '0x0102', '(some u3)', '(list u1 u2)', '{ left: u4, right-side: true }']);
  assert.equal(await run.locator('.pg-arg__label').last().textContent(), 'pair { left: uint, right-side: bool }');
  assert.equal(await run.locator('[data-fn] option:checked').textContent(), 'echo · read-only');
  assert.equal(await run.locator('.pg-call__returns code').textContent(), '{ flag: bool, i: int, items: (list 3 uint), label: (string-ascii 8), maybe: (optional uint), memo: (buff 4), n: uint, pair: { left: uint, right-side: bool }, target: principal, who: principal }');
  assert.deepEqual(await run.locator('#pg-principals option').evaluateAll(os => os.slice(9).map(o => o.value)), [`'${DEPLOYER}.token`, `'${DEPLOYER}.probe`]);
  // Kept by the page: Clarity after a reload, and an argument refused at its field in Clarity.
  await run.waitForFunction(() => location.hash.includes('edits=') && window.__playground.link?.fits);
  await run.reload();
  await deployed('probe');
  await run.locator('[data-call]').waitFor();
  const freshChain = await run.locator('[data-height]').textContent();
  assert.equal(await run.locator('[data-reset-chain]').isDisabled(), true, 'Reset chain is offered on a chain that nothing changed');
  assert.equal(await run.getAttribute('[data-lang="clarity"]', 'aria-pressed'), 'true', 'the switch is not kept after a reload');
  await pick('echo');
  assert.equal(await run.inputValue('[data-arg="0"]'), 'u1', 'the value to start from is not written in Clarity');
  await run.fill('[data-arg="0"]', '-1');
  await run.click('[data-go]');
  assert.equal(await run.locator('#pg-arg-0-error').textContent(), 'uint is expected, not an int');
  assert.equal(await run.getAttribute('[data-arg="0"]', 'aria-invalid'), 'true');
  // In Lucid again: an argument refused at its field, its range selected, nothing called.
  await run.click('[data-lang="lucid"]');
  assert.equal(await run.inputValue('[data-arg="0"]'), '-1', 'a value that does not convert is not shown as typed');
  await run.fill('[data-arg="0"]', '12 + 1');
  await run.fill('[data-arg="3"]', `'${wallet2.slice(0, -1)}H`);
  await run.click('[data-go]');
  assert.equal(await run.locator('#pg-arg-0-error').textContent(), 'a literal is expected, such as `1`, `some(1)`, `[1, 2]` or `{ a: 1 }`: the panel does not compute an expression');
  assert.match(await run.locator('#pg-arg-3-error').textContent(), /^not a principal of Stacks: .*checksum/);
  assert.deepEqual(await run.evaluate(() => [document.activeElement.dataset.arg, document.activeElement.selectionStart, document.activeElement.selectionEnd]), ['0', 0, 6], 'the first field refused does not have the focus, its range selected');
  await run.fill('[data-arg="0"]', '1');
  await run.fill('[data-arg="8"]', '[1, 2, 3, 4]');
  await run.click('[data-go]');
  assert.equal(await run.locator('#pg-arg-8-error').textContent(), 'the parameter is List<uint, 3>, but its value is of type List<uint, 4>; the maximum length of the value (4) exceeds the declared bound (3)');
  assert.deepEqual(await run.evaluate(() => [document.activeElement.dataset.arg, document.activeElement.selectionStart, document.activeElement.selectionEnd]), ['3', 0, 42], 'the first field refused does not have the focus, its text selected');
  assert.equal(await run.locator('[data-log] > li').count(), 0, 'a call was made with an argument refused');
  // An STX transfer by wallet_1: its event, its cost and the balances that it changed.
  await pick('pay');
  await run.fill('[data-arg="0"]', '1000');
  await run.fill('[data-arg="1"]', `'${wallet3}`);
  await run.selectOption('[data-sender]', { label: 'wallet_1' });
  const paid = await callRun();
  assert.equal(await paid.locator('.pg-log__result').textContent(), 'ok(true)');
  assert.match(await paid.locator('.pg-log__by').textContent(), /^probe, by wallet_1/);
  assert.equal(await paid.locator('.pg-events').textContent(), `stx.transfer(1000, '${wallet1}, '${wallet3})`);
  assert.deepEqual(await paid.locator('.pg-changes li').allTextContents(), ['wallet_1 −1,000 µSTX', 'wallet_3 +1,000 µSTX']);
  await run.click('[data-accounts] summary');
  const balances = async () => Object.fromEntries(await run.locator('.pg-accounts__table tbody tr').evaluateAll(rows => rows.map(r => [r.querySelector('.pg-accounts__name').textContent, r.querySelector('td').textContent])));
  assert.deepEqual(await balances(), { deployer: '100,000,000,000,000', wallet_1: '99,999,999,999,000', wallet_2: '100,000,000,000,000', wallet_3: '100,000,000,001,000', wallet_4: '100,000,000,000,000', wallet_5: '100,000,000,000,000', wallet_6: '100,000,000,000,000', wallet_7: '100,000,000,000,000', wallet_8: '100,000,000,000,000' }, 'the balances of Clarinet\'s devnet, then the transfer');
  // Advance 10 blocks: `block.height` and `block.burn_height` 10 higher.
  await pick('heights');
  const heights = async () => {
    const text = await (await callRun()).locator('.pg-log__result').textContent();
    const [, burn, stacks] = text.match(/^\{ burn: (\d+), stacks: (\d+) \}$/) ?? assert.fail(`not heights: ${text}`);
    return [Number(stacks), Number(burn)];
  };
  const [stacks, burn] = await heights();
  await run.fill('[data-blocks]', '10');
  await run.click('[data-advance] button[type="submit"]');
  assert.equal(await run.locator('[data-log] > li').first().textContent(), `Advanced 10 blocks: block ${stacks + 10}, Bitcoin block ${burn + 10}`);
  assert.equal(await run.locator('[data-height]').textContent(), `Block ${stacks + 10} · Bitcoin block ${burn + 10}`);
  assert.deepEqual(await heights(), [stacks + 10, burn + 10], 'block.height and block.burn_height do not move with Advance');
  // A call refused: `err`, marked.
  await pick('refuse');
  const refusedCall = await callRun();
  assert.equal(await refusedCall.locator('.pg-log__result').textContent(), 'err(7)');
  assert.equal(await refusedCall.getAttribute('class'), 'is-error');
  assert.equal(await refusedCall.locator('.pg-log__out').textContent(), 'err(7)', 'an error that no constant holds is named');
  // A change of the contract: deployed again, and the calls made so far made again on it.
  await open(run, 'src/Probe.luc');
  await run.locator('.pg-input').fill(PROBE.replace('return err(7);', 'return err(8);'));
  await run.locator('[data-replay]').waitFor({ timeout: 60000 });
  assert.equal(await run.locator('[data-log] > li').count(), 0);
  assert.equal(await run.locator('[data-replay]').textContent(), 'Replay 4 calls and 1 advance');
  await run.click('[data-replay]');
  const replayed = await run.locator('[data-log] > li .pg-log__call, [data-log] > li.pg-log__advance').allTextContents();
  assert.deepEqual(replayed, ['refuse()', 'heights()', `Advanced 10 blocks: block ${stacks + 10}, Bitcoin block ${burn + 10}`, 'heights()', `pay(1000, '${wallet3})`]);
  assert.equal(await run.locator('[data-log] > li .pg-log__result').first().textContent(), 'err(8)', 'the replay does not call the contract as it is now');
  assert.deepEqual((await balances()).wallet_3, '100,000,000,001,000', 'the transfer is not made again');
  assert.equal(await run.locator('[data-replay]').count(), 0);
  // Reset chain: a new simnet, the project deployed again; the calls and the advances forgotten,
  // the heights and the balances of the devnet back, the focus on Call. Replay, after the next
  // change, makes again the calls made since, and those only.
  await run.click('[data-reset-chain]');
  await run.waitForFunction(() => !document.querySelector('[data-log] > li') && document.activeElement?.matches('[data-go]'));
  const resetTook = await run.evaluate(() => window.__playground.timings.deploy);
  assert.equal(await run.locator('[data-height]').textContent(), freshChain, 'Reset chain does not give the heights of a new chain');
  const devnet = Object.fromEntries(['deployer', ...Array.from({ length: 8 }, (_, i) => `wallet_${i + 1}`)].map(n => [n, '100,000,000,000,000']));
  assert.deepEqual(await balances(), devnet, 'Reset chain does not give the balances of the devnet back');
  assert.match(await run.locator('[data-said]').textContent(), /^Chain reset: the project deployed again in a new simnet, at block \d+\.$/);
  assert.equal(await run.locator('[data-reset-chain]').isDisabled(), true);
  assert.deepEqual(await run.evaluate(() => [window.__playground.steps.length, window.__playground.offer]), [0, null]);
  await pick('pay');
  await run.fill('[data-arg="0"]', '1000');
  await run.fill('[data-arg="1"]', `'${wallet3}`);
  await callRun();
  assert.equal(await run.locator('[data-reset-chain]').isDisabled(), false);
  await open(run, 'src/Probe.luc');
  await run.locator('.pg-input').fill(PROBE.replace('return err(7);', 'return err(9);'));
  await run.locator('[data-replay]').waitFor({ timeout: 60000 });
  assert.equal(await run.locator('[data-replay]').textContent(), 'Replay 1 call', 'Replay offers the calls made before Reset chain');
  await run.click('[data-replay]');
  assert.deepEqual((await balances()).wallet_3, '100,000,000,001,000', 'the replay after Reset chain does not make the transfer once');
  // On a narrow screen, the panel fits: its fields, its rows of the chain, its calls, and the table
  // of the accounts, which scrolls in its own box.
  await run.setViewportSize({ width: 360, height: 800 });
  assert.equal(await run.locator('[data-accounts]').evaluate(d => d.open), true);
  assert.ok(await run.locator('.pg-runbox').evaluate(b => b.scrollWidth <= b.clientWidth + 1), 'the run panel overflows a narrow screen');
  assert.ok(await run.locator('.pg-run .pg-head').evaluate(h => h.scrollWidth <= h.clientWidth + 1), 'the head of the run panel, Reset chain in it, overflows a narrow screen');
  await run.context().close();

  // 17. Format (v0.16, step 16d): a contract written without its layout, formatted by the button
  // as `lucidc fmt` formats it, in one edit, the caret at the same token; the draft and the link
  // carry the text formatted, and a link opens it; Ctrl+Z takes it back, Shift+Alt+F formats
  // again, and Undo in the bar takes it back too; a file formatted already is left as it is, which
  // the page says; a syntax error refuses it as `lucidc fmt` refuses it, the error selected;
  // lucid.json and a Clarity file are not formatted.
  const formatting = await fresh('#example=token');
  const area = formatting.locator('.pg-input');
  const tokenText = await textOf(formatting);
  const loose = tokenText.replace(/^ +/gm, '').replace('mint(to: principal, amount: uint)', 'mint(to:principal,amount:uint)')
    .replace(/\}\n$/, 'readonly fn   owner( ) : principal { return OWNER; }\n}\n');
  const tight = execFileSync(LUCIDC, ['fmt', '-'], { input: loose, encoding: 'utf8' });
  assert.notEqual(tight, loose);
  assert.ok(tight.includes('    readonly fn owner(): principal {\n        return OWNER;\n    }\n'), 'lucidc fmt no longer lays the function out as before: update tests/playground.mjs');
  await area.fill(loose);
  await formatting.waitForFunction(() => window.__playground.origin === 'draft');
  // The link of the text before Format, written after a pause: the one after Format replaces it.
  await formatting.waitForFunction(() => location.hash.includes('edits='));
  const looseLink = await formatting.evaluate(() => location.hash);
  const caretAt = loose.indexOf('let previous') + 'let previous'.length;
  await area.evaluate((t, at) => t.setSelectionRange(at, at), caretAt);
  const formatTook = await formatting.evaluate(() => { const t = performance.now(); document.querySelector('[data-format]').click(); return performance.now() - t; });
  assert.equal(await textOf(formatting), tight, 'Format does not lay out the contract as lucidc fmt does');
  assert.equal(await formatting.evaluate(() => window.__playground.files.get('src/Token.luc').text), tight);
  const caret = await area.evaluate(t => [t.selectionStart, t.selectionEnd, document.activeElement === t]);
  assert.deepEqual(caret, [tight.indexOf('let previous') + 'let previous'.length, tight.indexOf('let previous') + 'let previous'.length, true], 'the caret does not stay at its token');
  assert.equal(await formatting.locator('[data-status]').textContent(), 'Formatted src/Token.luc.Undo');
  await formatting.waitForFunction(() => window.__playground.out.contracts[0]?.clarity.includes('(define-read-only (owner)'));
  const formatModule = await formatting.evaluate(() => window.__playground.timings.format);
  // The draft and the link: the text formatted, which a link opens.
  await formatting.waitForFunction(([text, before]) => location.hash.includes('edits=') && location.hash !== before && JSON.parse(localStorage.getItem('lucid-playground:example=token')).edits['src/Token.luc'] === text, [tight, looseLink]);
  const formattedLink = await formatting.evaluate(() => location.hash);
  const opened = await fresh(formattedLink);
  assert.equal(await textOf(opened), tight, 'the link does not carry the text formatted');
  await opened.context().close();
  // Ctrl+Z, then Shift+Alt+F, then Undo in the bar.
  await area.press('Control+z');
  assert.equal(await textOf(formatting), loose, 'Ctrl+Z does not take the format back');
  assert.equal(await formatting.evaluate(() => window.__playground.files.get('src/Token.luc').text), loose);
  assert.equal(await formatting.locator('[data-status] [data-undo]').count(), 0, 'Undo is offered after Ctrl+Z');
  await area.press('Shift+Alt+F');
  assert.equal(await textOf(formatting), tight, 'Shift+Alt+F does not format');
  await formatting.click('[data-status] [data-undo]');
  assert.equal(await textOf(formatting), loose, 'Undo does not take the format back');
  await rebuilt(formatting, () => area.press('Shift+Alt+F'));
  assert.equal(await textOf(formatting), tight);
  // Formatted already: nothing changes, and the page says so.
  const generation = await formatting.evaluate(() => window.__playground.generation);
  await formatting.click('[data-format]');
  assert.equal(await formatting.locator('[data-status]').textContent(), 'src/Token.luc is already formatted.');
  assert.equal(await formatting.locator('[data-status]').getAttribute('data-tone'), 'ok');
  assert.equal(await textOf(formatting), tight);
  await formatting.waitForTimeout(300);
  assert.equal(await formatting.evaluate(() => window.__playground.generation), generation, 'a format that changes nothing builds again');
  // A syntax error: refused as `lucidc fmt` refuses it, the file left as it is, the error selected.
  const unparsed = tight.replace('return OWNER;', 'return OWNER');
  assert.notEqual(unparsed, tight);
  mkdirSync(join(scratch, 'format', 'src'), { recursive: true });
  writeFileSync(join(scratch, 'format', 'src', 'Token.luc'), unparsed);
  const fmtRefusal = spawnSync(LUCIDC, ['fmt', '--message-format', 'json', 'src/Token.luc'], { cwd: join(scratch, 'format'), encoding: 'utf8' });
  assert.equal(fmtRefusal.status, 1, fmtRefusal.stderr);
  const [firstError, ...otherErrors] = fmtRefusal.stderr.trim().split('\n').map(line => JSON.parse(line));
  await area.fill(unparsed);
  await area.press('Shift+Alt+F');
  assert.equal(await textOf(formatting), unparsed, 'a file that does not parse is formatted');
  // On the message line, in the colour of an error; its code without its backquotes.
  const refusedNote = await formatting.locator('[data-status]').textContent();
  assert.equal(refusedNote, `Not formatted: ${firstError.rendered.split('\n')[0]}${otherErrors.length ? ` (and ${otherErrors.length} other error${otherErrors.length === 1 ? '' : 's'})` : ''}`.replace(/`/g, ''));
  assert.equal(await formatting.locator('[data-status]').getAttribute('data-tone'), 'error');
  const selected = await area.evaluate(t => [t.selectionStart, t.selectionEnd]);
  assert.deepEqual(selected, [firstError.range.start.offset, firstError.range.end.offset], 'the error is not selected');
  await formatting.keyboard.type(';');
  assert.equal(await formatting.locator('[data-status]').textContent(), 'Your draft, saved in this browser', 'the refusal stays after an edit');
  // lucid.json and a Clarity file: no Format; the shortcut says why.
  await open(formatting, 'lucid.json');
  assert.equal(await formatting.locator('[data-format]').isVisible(), false, 'Format is offered for lucid.json');
  const manifestText = await textOf(formatting);
  await area.press('Shift+Alt+F');
  assert.equal(await textOf(formatting), manifestText);
  assert.equal(await formatting.locator('[data-status]').textContent(), 'lucidc fmt formats Lucid sources: lucid.json keeps its layout.');
  await formatting.click('[data-new-file]');
  await formatting.fill('#pg-new-input', 'deps/notes.clar');
  await formatting.press('#pg-new-input', 'Enter');
  await formatting.waitForFunction(() => window.__playground.active === 'deps/notes.clar');
  assert.equal(await formatting.locator('[data-format]').isVisible(), false, 'Format is offered for a Clarity file');
  await open(formatting, 'src/Token.luc');
  assert.ok(await formatting.locator('[data-format]').isVisible());
  await formatting.context().close();

  // 18. New projects, after the visitor's in the select (v0.17, step 17j). An empty project:
  // lucid.json as the others', pinned to the page's compiler, and one contract with nothing in it,
  // which builds with no warning and which Clarinet accepts with no lint; a project of the visitor,
  // named, its link, no Reset, and its download built by `lucidc build`. Then a deployed contract
  // fetched into another in one step by Call it from Lucid, Hiro's API routed as in section 15:
  // From a Clarity contract… from the select, its form over the project shown, the focus in its
  // field, Cancel and Esc leaving nothing (step 17k); the contract fetched with the one that it
  // calls into a new project named after it, by the keyboard, validated, and called at once, the
  // run panel on it; the project apart from the empty one, its name the title of the page, its calls
  // offered to replay when it opens again (step 17l, D2, D5). A link `#deployed=…` opens the form
  // filled in, the focus on Call it from Lucid, which Enter takes, no project made, and nothing is
  // asked of Hiro's API until the reader fetches; `#example=deployed` typed by hand opens the form
  // too (D7); an id of testnet names its node, and an id refused before the network is refused at
  // its field.
  const emptyManifest = tokenManifest.replace('{ "name": "token", "source": "src/Token.luc" }', '{ "name": "main", "source": "src/Main.luc" }');
  assert.notEqual(emptyManifest, tokenManifest, 'the manifest of the example token changed: update tests/playground.mjs');
  assert.equal(JSON.parse(emptyManifest).lucidc, version);
  const MAIN = 'contract Main {\n    \n}\n';
  const blank = { 'lucid.json': emptyManifest, 'src/Main.luc': MAIN };
  const empty = await fresh();
  await empty.selectOption('#pg-example', 'new=empty');
  await empty.waitForFunction(() => window.__playground.project);
  assert.deepEqual(await empty.evaluate(() => window.__playground.project.name), 'Empty project');
  assert.match(await empty.locator('#pg-example').inputValue(), /^project=/);
  assert.deepEqual(await empty.locator('#pg-example optgroup').first().evaluate(g => [g.label, [...g.querySelectorAll('option')].map(o => o.textContent)]), ['Your projects', ['Empty project']]);
  assert.deepEqual(await projectOf(empty), blank, 'the empty project is not lucid.json and an empty contract');
  assert.equal(await empty.evaluate(() => window.__playground.active), 'src/Main.luc');
  assert.equal(await empty.locator('[data-about]').textContent(), 'lucid.json and one empty contract, src/Main.luc.');
  assert.ok(await empty.locator('[data-reset]').isHidden() && await empty.locator('[data-save-project]').isHidden(), 'Reset or Save as project beside a project');
  assert.ok(await empty.locator('[data-rename-project]').isVisible() && await empty.locator('[data-delete-project]').isVisible());
  await empty.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  const emptyBuilt = await built(empty);
  assert.deepEqual(emptyBuilt.contracts.map(c => [c.name, c.clarity]), [['main', '']]);
  assert.deepEqual(emptyBuilt.diagnostics, [], 'the empty project has a warning or a lint');
  assert.equal(await empty.locator('[data-out-code]').textContent(), 'No Clarity yet: the contract defines nothing.');
  await empty.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.match(await empty.locator('[data-run]').textContent(), /No public or read-only function/);
  await empty.locator('.pg-input').fill('contract Main {\n    readonly fn one(): uint {\n        return 1;\n    }\n}\n');
  await empty.waitForFunction(() => /^#project=[a-z0-9]+&example=empty&name=Empty%20project&edits=/.test(location.hash));
  assert.match(await empty.locator('[data-status]').textContent(), /Your project, saved in this browser/);
  const [emptyZip] = await Promise.all([empty.waitForEvent('download'), empty.click('[data-download]')]);
  assert.equal(emptyZip.suggestedFilename(), 'empty-project.zip');
  const emptyFiles = unzip(readFileSync(await emptyZip.path()));
  assert.deepEqual([...emptyFiles.keys()].sort(), ['empty-project/.gitignore', 'empty-project/AGENTS.md', 'empty-project/README.md', 'empty-project/lucid.json', 'empty-project/src/Main.luc']);
  assert.match(emptyFiles.get('empty-project/README.md'), /^# empty\n\nA Lucid project from the playground of Lucid, started from an empty project\.\n/);
  for (const [path, text] of emptyFiles) {
    mkdirSync(dirname(join(scratch, 'started', path)), { recursive: true });
    writeFileSync(join(scratch, 'started', path), text);
  }
  const emptyBuild = spawnSync(LUCIDC, ['build'], { cwd: join(scratch, 'started', 'empty-project'), encoding: 'utf8' });
  assert.equal(emptyBuild.status, 0, emptyBuild.stderr);
  assert.equal(emptyBuild.stderr, '', 'lucidc build reports something on the empty project');
  assert.match(readFileSync(join(scratch, 'started', 'empty-project', 'contracts', 'main.clar'), 'utf8'), /\(define-read-only \(one\)/);
  await empty.context().close();
  // From a Clarity contract…, by the select: its form in a view of its own in place of the project
  // shown, the select on it, the focus in its field (step 17m), each way with what it does beside
  // it, the docs of both; Cancel leaves nothing, and gives the project back as it was, the select
  // on it, its file, its caret and its scroll (step 17k). Call it from Lucid: a new project, named
  // after the contract.
  const starting = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await starting.route(HIRO, hiro);
  await starting.goto(`${playground}#example=token`);
  await starting.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  const tokenFiles = await projectOf(starting);
  const storedProjects = page => page.evaluate(() => Object.keys(localStorage).filter(k => k.startsWith('lucid-playground:project:')).length);
  toHiro.length = 0;
  // Where the editor stands: its caret and its scroll, kept through the view and back.
  const standing = page => page.evaluate(() => { const t = document.querySelector('.pg-input'); return [window.__playground.active, t.selectionStart, t.selectionEnd, document.querySelector('.pg-source .pg-scroll').scrollTop]; });
  await starting.setViewportSize({ width: 1440, height: 500 });
  await starting.locator('.pg-input').evaluate(t => { t.focus(); t.setSelectionRange(400, 410); });
  await starting.locator('.pg-source .pg-scroll').evaluate(s => { s.scrollTop = 120; });
  const stood = await standing(starting);
  assert.ok(stood[3] > 0, 'the editor does not scroll');
  await starting.focus('#pg-example');
  await starting.selectOption('#pg-example', 'new=clarity');
  assert.deepEqual(await projectOf(starting), tokenFiles, 'From a Clarity contract changes the project shown before its fetch');
  assert.equal(await starting.evaluate(() => window.__playground.project), null, 'From a Clarity contract makes a project before its fetch');
  assert.ok(await starting.locator('[data-start] [data-from-contract]').isVisible(), 'the form of From a Clarity contract is not open in its view');
  for (const panel of ['.pg-files', '.pg-source', '.pg-output', '.pg-run', '.pg-actions', '.pg-states']) assert.ok(await starting.locator(panel).isHidden(), `${panel} beside the form of From a Clarity contract`);
  assert.equal(await starting.locator('#pg-from-label').textContent(), 'From a Clarity contract');
  assert.equal(await starting.title(), 'From a Clarity contract · Playground | Lucid');
  assert.deepEqual(await starting.locator('.pg-from__ways > *').allTextContents(), ['Convert it to Lucid', 'as lucidc import writes it, the original beside it', 'Call it from Lucid', 'fetched into a new project, as a dependency']);
  assert.deepEqual(await starting.locator('.pg-from__ways .pg-btn').evaluateAll(bs => bs.map(b => [b.className.includes('pg-btn--primary'), b.getAttribute('aria-disabled')])), [[true, null], [false, null]], 'Convert it to Lucid is not the first way, or a way does not apply');
  assert.deepEqual(await starting.locator('.pg-from__docs a').evaluateAll(as => as.map(a => [a.textContent, a.getAttribute('href'), a.target, a.rel])), [['How converting works, opens in a new tab', '/lucid/docs/import/#in-the-playground', '_blank', 'noopener'], ['How fetching works, opens in a new tab', '/lucid/docs/project/#fetching-a-deployed-contract', '_blank', 'noopener']]);
  assert.equal(await starting.inputValue('#pg-from-input'), '');
  assert.equal(await starting.evaluate(() => document.activeElement.id), 'pg-from-input', 'the field has not the focus');
  assert.equal(await starting.inputValue('#pg-example'), 'new=clarity', 'the select is not on the command chosen');
  // An empty field, refused at the field by either way.
  await starting.click('[data-call-it]');
  assert.equal(await starting.locator('#pg-from-error').textContent(), 'Give the id of a deployed contract.');
  assert.equal(await starting.getAttribute('#pg-from-input', 'aria-invalid'), 'true');
  await starting.click('[data-convert-it]');
  assert.equal(await starting.locator('#pg-from-error').textContent(), 'Give the id of a deployed contract, or its Clarity.');
  // Its link, in the address while it is open: `#deployed=`, the id that the field holds, as
  // Clarity writes it too, never Clarity pasted; Cancel writes back the link of the project left.
  const hashOf = page => page.evaluate(() => location.hash);
  assert.equal(await hashOf(starting), '#deployed=', 'the address is not the link of the form');
  for (const [typed, hash] of [[ORACLE, `#deployed=${ORACLE}`], ['(define-read-only (one) u1)\n', '#deployed='], [`'${ORACLE}`, `#deployed=${ORACLE}`]]) {
    await starting.fill('#pg-from-input', typed);
    assert.equal(await hashOf(starting), hash, `the link of the form, the field holding ${typed}`);
  }
  const formLinked = await hashOf(starting);
  await starting.fill('#pg-from-input', '');
  await starting.click('[data-from-contract] [data-form-cancel]');
  await starting.waitForFunction(() => location.hash === '#example=token', null, { timeout: 5000 });
  assert.ok(await starting.locator('[data-from-contract]').isHidden() && await starting.locator('[data-start]').isHidden());
  assert.equal(await storedProjects(starting), 0, 'Cancel leaves a project');
  assert.equal(await starting.inputValue('#pg-example'), 'example=token');
  assert.equal(await starting.title(), 'Token · Playground | Lucid');
  assert.deepEqual(await projectOf(starting), tokenFiles);
  assert.deepEqual(await standing(starting), stood, 'Cancel does not give the editor back as it was');
  assert.ok(await starting.locator('.pg-files [data-new-contract]').isVisible(), 'the actions of the files stay hidden');
  // Esc, the same, in the field and on a button of the form.
  for (const at of ['#pg-from-input', '[data-call-it]']) {
    await starting.selectOption('#pg-example', 'new=clarity');
    await starting.fill('#pg-from-input', ORACLE);
    await starting.focus(at);
    await starting.keyboard.press('Escape');
    assert.deepEqual([await starting.locator('[data-start]').isHidden(), await starting.inputValue('#pg-example'), await standing(starting), await storedProjects(starting)], [true, 'example=token', stood, 0], `Esc on ${at} does not give the project back`);
    await starting.waitForFunction(() => location.hash === '#example=token', null, { timeout: 5000 });
  }
  // By the keyboard: the id typed, Tab to Call it from Lucid, past Open .clar… and Convert it to
  // Lucid, and Enter.
  await starting.setViewportSize({ width: 1440, height: 900 });
  await starting.selectOption('#pg-example', 'new=clarity');
  await starting.keyboard.type(ORACLE);
  assert.equal(await starting.locator('#pg-from-hint').textContent(), 'Fetched from api.hiro.so (mainnet) with the contracts it names.');
  const tabbed = [];
  for (let i = 0; i < 3; i++) {
    await starting.keyboard.press('Tab');
    tabbed.push(await starting.evaluate(() => document.activeElement.textContent));
  }
  assert.deepEqual(tabbed, ['Open .clar…', 'Convert it to Lucid', 'Call it from Lucid'], 'the order of the keys');
  await rebuilt(starting, () => starting.keyboard.press('Enter'));
  assert.equal(toHiro.length, 4);
  assert.equal(await starting.evaluate(() => window.__playground.project.name), 'price-oracle', 'the project is not named after the contract');
  assert.match(await starting.locator('[data-status]').textContent(), /^Fetched price-oracle and 1 contract that it names\./);
  assert.match(await starting.locator('[data-about]').textContent(), /^A deployed contract and those it names, to call\. Docs, opens in a new tab$/);
  assert.equal(await starting.locator('[data-about] a').getAttribute('href'), '../docs/project/#fetching-a-deployed-contract');
  assert.equal(await starting.locator('[data-about] a').getAttribute('target'), '_blank');
  // The title of the page, the project's name (step 17l, D5).
  assert.equal(await starting.title(), 'price-oracle · Playground | Lucid');
  const deployedProject = await starting.evaluate(() => window.__playground.project.id);
  const startedFrom = await projectOf(starting);
  assert.deepEqual(Object.keys(startedFrom).sort(), ['lucid.json', 'src/Main.luc', ...[FEED, ORACLE].flatMap(id => [`deps/${id}.clar`, `deps/${id}.json`])].sort());
  assert.equal(startedFrom['lucid.json'], emptyManifest.replace('  ]\n}', `  ],\n  "dependencies": [\n${entryOf(ORACLE, 42)},\n${entryOf(FEED, 41)}\n  ]\n}`));
  await starting.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await starting.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.equal(await starting.inputValue('[data-contract]'), ORACLE, 'the run panel is not on the contract fetched');
  await starting.selectOption('[data-fn]', 'get-price');
  await starting.click('[data-go]');
  await starting.locator('[data-log] > li').first().waitFor();
  assert.equal(await starting.locator('[data-log] > li .pg-log__result').first().textContent(), 'ok(100)', 'the contract fetched is not called in its first state');
  await starting.waitForFunction(id => location.hash.startsWith(`#project=${id}&example=deployed&name=price-oracle&edits=`), deployedProject);
  await starting.selectOption('#pg-example', 'new=empty');
  assert.deepEqual(await projectOf(starting), blank, 'the empty project holds the contract fetched');
  assert.ok(await starting.locator('[data-start]').isHidden() && await starting.locator('.pg-source').isVisible());
  await starting.selectOption('#pg-example', `project=${deployedProject}`);
  assert.deepEqual(await projectOf(starting), startedFrom, 'the project started from a deployed contract is not kept');
  assert.ok(await starting.locator('[data-start]').isHidden(), 'the form of From a Clarity contract opens on a project');
  // A project opens as it is, whatever it started from: by its link, reloaded, no form. Its calls
  // offered to replay when it opens again in the page (step 17l, D2).
  const deployedLink = await starting.evaluate(() => location.hash);
  await starting.reload();
  await starting.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  assert.equal(await starting.evaluate(() => location.hash), deployedLink);
  assert.deepEqual([await starting.evaluate(() => window.__playground.project?.id), await projectOf(starting)], [deployedProject, startedFrom], 'the link of the project does not open it');
  assert.ok(await starting.locator('[data-start]').isHidden(), 'the link of a project started from a deployed contract opens a form');
  await starting.locator('[data-call]').waitFor({ timeout: 120000 });
  await starting.selectOption('[data-fn]', 'get-price');
  await starting.click('[data-go]');
  await starting.locator('[data-log] > li').first().waitFor();
  await starting.selectOption('#pg-example', 'template=nft');
  await starting.selectOption('#pg-example', `project=${deployedProject}`);
  await starting.locator('[data-replay]').waitFor({ timeout: 120000 });
  assert.equal(await starting.locator('[data-replay]').textContent(), 'Replay 1 call', 'the calls of a project are not offered when it opens again');
  // `#example=deployed`, typed by hand, is the form of From a Clarity contract (D7), the focus in
  // its field.
  await starting.goto(`${playground}#example=deployed`);
  await starting.locator('[data-lucid][data-state="ok"]').waitFor({ state: 'attached', timeout: 30000 });
  assert.ok(await starting.locator('[data-start] [data-from-contract]').isVisible(), '#example=deployed does not open the form of From a Clarity contract');
  assert.equal(await starting.inputValue('#pg-example'), 'new=clarity');
  assert.equal(await starting.evaluate(() => document.activeElement.id), 'pg-from-input');
  assert.equal(await starting.evaluate(() => window.__playground.project), null, '#example=deployed makes a project');
  assert.equal(await hashOf(starting), '#deployed=', 'the address of the form opened by #example=deployed is not its link');
  // A link that names the contract, the one that the form wrote above: the form filled in, over
  // the first example, the focus on Call it from Lucid, and nothing asked of Hiro's API until the
  // reader fetches; then Enter, and the project, named after it.
  const linkedFrom = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await linkedFrom.route(HIRO, hiro);
  toHiro.length = 0;
  assert.equal(formLinked, `#deployed=${ORACLE}`);
  await linkedFrom.goto(`${playground}${formLinked}`);
  await linkedFrom.locator('[data-lucid][data-state="ok"]').waitFor({ state: 'attached', timeout: 30000 });
  assert.deepEqual(await linkedFrom.evaluate(() => [window.__playground.example.key, window.__playground.project]), ['example=token', null]);
  assert.equal(await linkedFrom.inputValue('#pg-from-input'), ORACLE);
  assert.equal(await linkedFrom.evaluate(() => document.activeElement.dataset.callIt), '', 'Call it from Lucid has not the focus');
  assert.equal(await linkedFrom.title(), 'From a Clarity contract · Playground | Lucid');
  assert.match(await linkedFrom.locator('#pg-from-hint').textContent(), /^Fetched from api\.hiro\.so \(mainnet\)/);
  await linkedFrom.locator('[data-clarinet][data-state="ok"]').waitFor({ state: 'attached', timeout: 120000 });
  assert.deepEqual(toHiro, [], 'a link asks Hiro\'s API before the reader fetches');
  assert.equal(await linkedFrom.evaluate(() => location.hash), `#deployed=${ORACLE}`, 'the address of the link changes before the reader fetches');
  await rebuilt(linkedFrom, () => linkedFrom.keyboard.press('Enter'));
  assert.equal(toHiro.length, 4);
  assert.deepEqual(await projectOf(linkedFrom), startedFrom, 'a link does not fetch what the select fetches');
  assert.equal(await linkedFrom.evaluate(() => window.__playground.project.name), 'price-oracle');
  await linkedFrom.goto(`${playground}#deployed=ST3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZPXDPX6Y.nowhere`);
  await linkedFrom.waitForFunction(() => /^Fetched from api\.testnet\.hiro\.so \(testnet\)/.test(document.querySelector('#pg-from-hint').textContent));
  assert.equal(await linkedFrom.evaluate(() => window.__playground.project), null, 'a link to a deployed contract makes a project before its fetch');
  await linkedFrom.goto(`${playground}#deployed=SP000000000000000000002Q6VF78.pox-4`);
  await linkedFrom.waitForFunction(() => !document.querySelector('#pg-from-error').hidden);
  assert.equal(await linkedFrom.locator('#pg-from-error').textContent(), '`SP000000000000000000002Q6VF78.pox-4` is known to the compiler, and Clarinet provides it: a source imports it with no dependency');
  assert.equal(await linkedFrom.getAttribute('#pg-from-input', 'aria-invalid'), 'true');
  assert.equal(await linkedFrom.evaluate(() => document.activeElement.id), 'pg-from-input', 'the field refused has not the focus');
  assert.equal(toHiro.length, 4, 'a link asks Hiro\'s API before the reader fetches');
  assert.equal(await storedProjects(linkedFrom), 1, 'a link to a deployed contract makes a project before its fetch');
  await linkedFrom.context().close();
  // A link opened while the page is still writing the link of the project that it has just made:
  // the address changes, then the page's link is compressed, then the event `hashchange` comes, as
  // a slow machine ran them once. The address stays the link opened, which the page opens, the
  // form of From a Clarity contract on its id. Forced here: the compression held until the address
  // changes, and the event until the page's link is done.
  const raced = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await raced.addInitScript(() => {
    const Real = CompressionStream;
    let held = null;
    window.holdLink = () => { held = new Promise(done => addEventListener('popstate', done, { once: true })); };
    window.CompressionStream = class {
      constructor(format) {
        const real = new Real(format), gate = held;
        this.writable = real.writable;
        this.readable = gate ? real.readable.pipeThrough(new TransformStream({ flush: () => gate })) : real.readable;
      }
    };
    addEventListener('hashchange', e => {
      if (!held || !e.isTrusted) return;
      e.stopImmediatePropagation();
      held = null;
      const late = () => (window.__playground.linkPending ? setTimeout(late) : dispatchEvent(new HashChangeEvent('hashchange', { oldURL: e.oldURL, newURL: e.newURL })));
      late();
    });
  });
  await raced.route(HIRO, hiro);
  await raced.goto(`${playground}#deployed=${ORACLE}`);
  await raced.locator('[data-clarinet][data-state="ok"]').waitFor({ state: 'attached', timeout: 120000 });
  await raced.evaluate(() => window.holdLink());
  await rebuilt(raced, () => raced.keyboard.press('Enter'));
  assert.equal(await raced.evaluate(() => window.__playground.project.name), 'price-oracle');
  await raced.goto(`${playground}#deployed=${nowhere}`);
  await raced.waitForFunction(() => window.__playground.project === null, null, { timeout: 10000 }).catch(() => {});
  assert.deepEqual(await raced.evaluate(() => [location.hash, window.__playground.project?.name ?? null, document.querySelector('#pg-from-input').value]), [`#deployed=${nowhere}`, null, nowhere], 'a link opened while the page writes its own is written over and not opened');
  await raced.context().close();
  await starting.context().close();

  // 19. Convert to Lucid to a new project (v0.17, steps 17g and 17j), by the module of the compiler
  // that the page loaded at its opening, no other. A deployed contract that a project from a
  // deployed contract has fetched, Hiro's API routed as in section 15: converted from the head of
  // its file with no request more, into the project that `lucidc import` writes from the same
  // answers (the routes' contracts written into a node on disk), opened as a new project, `price-
  // oracle (Lucid)`, where it comes from on the first line of its Lucid, the original beside it at
  // its id, its interface the original's on the tab of its Clarity until an edit changes it; validated by
  // Clarinet, the Lucid contract and the original called, the same result; its link opened in
  // another browser; the same after a reload, its contracts fetched again, the progress said; Back
  // to the project converted from. Then Convert it to Lucid in the form of From a Clarity
  // contract… (step 17l), by its id and from Clarity pasted, below; and the head of a Clarity file
  // that a project holds: a refusal at its line, under Problems, the project untouched, and a trap.
  // Four more contracts, for a conversion whose original a dependency calls back (below): a trait;
  // the keeper, which uses it, and names as values two contracts published after it; the pool,
  // which calls it back, uses the trait and names the router as a value; the router, published in
  // the same block, which calls the pool, and which its deployer alone may close.
  const [TRAIT, KEEPER, POOL, ROUTER] = ['approver-trait', 'keeper', 'pool', 'router'].map(name => `${ADDRESS}.${name}`);
  const constant = name => ({ name, type: 'principal', access: 'constant' });
  deployedHere[TRAIT] = { height: 43, source: ';; The trait of an approver, written for the tests of the playground.\n(define-trait approver ((is-approved (principal) (response bool uint))))\n', functions: [], variables: [] };
  deployedHere[KEEPER] = { height: 44, source: ';; Approves two contracts published after it, and asks an approver, written for the tests of the playground.\n(use-trait approver .approver-trait.approver)\n(define-constant POOL .pool)\n(define-constant ROUTER .router)\n(define-read-only (is-approved (who principal)) (ok (or (is-eq who POOL) (is-eq who ROUTER))))\n(define-public (ask (other <approver>) (who principal)) (contract-call? other is-approved who))\n',
    functions: [{ name: 'ask', access: 'public', args: [{ name: 'other', type: 'trait_reference' }, { name: 'who', type: 'principal' }], outputs: response('bool', 'uint128') }, { name: 'is-approved', access: 'read_only', args: [{ name: 'who', type: 'principal' }], outputs: response('bool', 'none') }], variables: [constant('POOL'), constant('ROUTER')] };
  deployedHere[POOL] = { height: 45, source: ';; Calls the keeper back, asks an approver, and names the router.\n(use-trait approver .approver-trait.approver)\n(define-constant NEXT .router)\n(define-read-only (approved) (contract-call? .keeper is-approved NEXT))\n(define-public (ask (other <approver>)) (contract-call? other is-approved NEXT))\n',
    functions: [{ name: 'approved', access: 'read_only', args: [], outputs: response('bool', 'none') }, { name: 'ask', access: 'public', args: [{ name: 'other', type: 'trait_reference' }], outputs: response('bool', 'uint128') }], variables: [constant('NEXT')] };
  deployedHere[ROUTER] = { height: 45, source: ';; Calls the pool, published in the same block; closed by its deployer alone.\n(define-constant OWNER tx-sender)\n(define-data-var open bool true)\n(define-read-only (route) (contract-call? .pool approved))\n(define-public (close) (begin (asserts! (is-eq tx-sender OWNER) (err u401)) (ok (var-set open false))))\n',
    functions: [{ name: 'close', access: 'public', args: [], outputs: response('bool', 'uint128') }, { name: 'route', access: 'read_only', args: [], outputs: response('bool', 'none') }], variables: [constant('OWNER'), { name: 'open', type: 'bool', access: 'variable' }] };
  // And one that writes the address of its deployer (step 22d).
  const ADMIN = `${ADDRESS}.price-admin`;
  deployedHere[ADMIN] = { height: 46, source: `;; Reads the feed of its deployer, whose address it writes, as its admin.\n(define-constant ADMIN '${ADDRESS})\n(define-read-only (is-admin) (is-eq tx-sender ADMIN))\n(define-read-only (price) (contract-call? '${ADDRESS}.price-feed get-price))\n`,
    functions: [{ name: 'is-admin', access: 'read_only', args: [], outputs: { type: 'bool' } }, { name: 'price', access: 'read_only', args: [], outputs: response('uint128', 'uint128') }], variables: [constant('ADMIN')] };
  const node = join(scratch, 'node');
  for (const [id, contract] of Object.entries(deployedHere)) {
    const [address, name] = id.split('.');
    for (const kind of ['interface', 'source']) mkdirSync(join(node, 'v2/contracts', kind, address), { recursive: true });
    writeFileSync(join(node, 'v2/contracts/interface', address, name), served(id));
    writeFileSync(join(node, 'v2/contracts/source', address, name), JSON.stringify({ source: contract.source, publish_height: contract.height, proof: '' }));
  }
  // What `lucidc import` writes, by path: the files of its report, read from its folder.
  const imported = (args, cwd) => {
    const run = spawnSync(LUCIDC, ['import', ...args, '--message-format', 'json'], { cwd, encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr);
    const report = JSON.parse(run.stdout);
    return Object.fromEntries(report.files.map(path => [path, readFileSync(join(cwd, report.out, path), 'utf8')]));
  };
  // The files of a folder, by path.
  const treeOf = folder => Object.fromEntries(readdirSync(folder, { recursive: true, withFileTypes: true }).filter(e => e.isFile()).map(e => [relative(folder, join(e.parentPath, e.name)), readFileSync(join(e.parentPath, e.name), 'utf8')]));
  const nativeOracle = imported([ORACLE, '--api', `file://${node}`, '--out', 'oracle'], scratch);
  const converting = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await converting.route(HIRO, hiro);
  toHiro.length = 0;
  // The modules that the page asks for, by their name before Astro's hash.
  const modulesAsked = [];
  converting.on('request', r => { if (new URL(r.url()).pathname.endsWith('.wasm')) modulesAsked.push(new URL(r.url()).pathname.split('/').pop().replace(/\.[^.]+\.wasm$/, '')); });
  // For the traps at the end of this section: the exports of each instance of lucidc, wrapped in
  // this page by the test only, the instances counted; the entry that `window.__trap` names is
  // called once with an input out of its memory, a real trap in the instance.
  await converting.addInitScript(() => {
    const descriptor = Object.getOwnPropertyDescriptor(WebAssembly.Instance.prototype, 'exports');
    Object.defineProperty(WebAssembly.Instance.prototype, 'exports', { ...descriptor, get() {
      const exports = descriptor.get.call(this);
      if (!exports.lucid_import) return exports;
      window.__instances = (window.__instances ?? 0) + 1;
      return Object.fromEntries(Object.entries(exports).map(([name, value]) => [name, typeof value !== 'function' ? value : (...args) => {
        if (window.__trap !== name) return value(...args);
        window.__trap = null;
        return value(0xffff0000, 64);
      }]));
    } });
  });
  await converting.goto(`${playground}#example=token`);
  await converting.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  await converting.selectOption('#pg-example', 'new=clarity');
  await converting.fill('#pg-from-input', ORACLE);
  await rebuilt(converting, () => converting.click('[data-call-it]'));
  assert.equal(toHiro.length, 4);
  await converting.waitForFunction(() => /^#project=[a-z0-9]+&example=deployed&name=price-oracle&edits=/.test(location.hash));
  const fetchedLink = await converting.evaluate(() => location.hash);
  const fetchedProject = await projectOf(converting);
  assert.equal(await converting.evaluate(() => window.__playground.active), `deps/${ORACLE}.clar`);
  // The button in the head of the file, within it whatever the length of the path.
  const convertBox = await converting.locator('[data-convert]').boundingBox();
  const headBox = await converting.locator('.pg-filehead').boundingBox();
  assert.ok(convertBox && convertBox.x + convertBox.width <= headBox.x + headBox.width, `Convert to Lucid is outside the head of the file: ${JSON.stringify([convertBox, headBox])}`);
  assert.ok(await converting.locator('[data-convert]').isHidden() === false);
  await converting.click('[data-convert]');
  // The form: the contract by its name, its id in the title; the two ways, each with what it does
  // beside it; how a conversion works in the docs (step 17k).
  assert.equal(await converting.locator('[data-convert-form] [data-form-label]').textContent(), 'Convert price-oracle to Lucid');
  assert.equal(await converting.locator('[data-convert-form] [data-form-label]').getAttribute('title'), ORACLE);
  assert.ok(await converting.locator('#pg-convert-version').isHidden(), 'the version of a deployed contract asked');
  assert.deepEqual(await converting.locator('[data-convert-form] .pg-convert__ways > *').allTextContents(), ['In this project', 'keeps its id; the contracts that name it, unchanged', 'In a new project', 'the original beside it']);
  const ways = await converting.locator('[data-convert-form] .pg-convert__ways .pg-btn').evaluateAll(bs => bs.map(b => [b.getBoundingClientRect().width, b.className]));
  assert.ok(ways[0][0] === ways[1][0] && ways[0][1] === ways[1][1], `the two ways are not of equal weight: ${JSON.stringify(ways)}`);
  assert.equal(await converting.locator('.pg-convert__docs').getAttribute('href'), '/lucid/docs/import/#in-the-playground');
  assert.equal(await converting.locator('.pg-convert__docs').getAttribute('target'), '_blank');
  assert.equal(await converting.evaluate(() => document.activeElement.dataset.convertHere), '', 'the focus is not on In this project');
  await converting.click('[data-convert-new]');
  await converting.waitForFunction(() => window.__playground.example.key === 'example=converted', null, { timeout: 60000 });
  assert.equal(toHiro.length, 4, 'the conversion asks Hiro\'s API again for what the page has fetched');
  assert.deepEqual(modulesAsked.filter(m => m.startsWith('lucidc')), ['lucidc'], 'the conversion loads another module of lucidc');
  assert.equal(await converting.evaluate(() => window.__playground.project.name), 'price-oracle (Lucid)');
  assert.match(await converting.locator('#pg-example').inputValue(), /^project=/);
  assert.equal(await converting.evaluate(() => window.__playground.active), 'src/PriceOracle.luc');
  const oracleTimings = await converting.evaluate(() => window.__playground.timings.convert);
  const convertedOracle = await projectOf(converting);
  // The same, but for the node, on disk here, Hiro's API for the page.
  for (const [path, text] of Object.entries(nativeOracle)) {
    if (path === '.gitignore' || path === 'lucid.json') continue;
    assert.equal(convertedOracle[path], text.replace(`file://${node}`, 'https://api.hiro.so'), `${path} is not what lucidc import writes`);
  }
  assert.equal(convertedOracle['lucid.json'], nativeOracle['lucid.json'].replace(/\n {2}\]\n\}\n$/, `,\n${entryOf(ORACLE, 42)}\n  ]\n}\n`), 'lucid.json is not that of lucidc import with the original added');
  assert.equal(convertedOracle[`deps/${ORACLE}.clar`], deployedHere[ORACLE].source);
  assert.equal(convertedOracle[`deps/${ORACLE}.json`], served(ORACLE));
  assert.deepEqual(Object.keys(convertedOracle).sort(), [...Object.keys(nativeOracle).filter(p => p !== '.gitignore'), `deps/${ORACLE}.clar`, `deps/${ORACLE}.json`].sort());
  // No file of notes: where it comes from is the first line of its Lucid (step 17l).
  assert.ok(!('IMPORT.md' in convertedOracle), 'IMPORT.md written');
  assert.ok(convertedOracle['src/PriceOracle.luc'].startsWith(`// Imported from ${ORACLE}.\n\n// Reads the feed`), convertedOracle['src/PriceOracle.luc']);
  assert.match(await converting.locator('[data-status]').textContent(), /^Converted price-oracle to a new project: 2 definitions, same interface(?: · \d+ lints? on the original)?Back to price-oracle$/);
  assert.equal(await converting.locator('[data-status]').getAttribute('data-tone'), 'ok');
  assert.match(await converting.locator('[data-about]').textContent(), /^A contract converted to Lucid, the original beside it\. Docs, opens in a new tab$/);
  await converting.waitForFunction(() => /^#project=[a-z0-9]+&example=converted&name=price-oracle%20\(Lucid\)&edits=/.test(location.hash));
  const convertedProject = await converting.evaluate(() => window.__playground.project.id);
  assert.ok(await converting.evaluate(id => localStorage.getItem(`lucid-playground:project:${id}`), convertedProject), 'the project converted is not stored');
  // Validated by Clarinet, then called: the Lucid contract and the original, deployed at its id.
  await converting.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await converting.locator('[data-call]').waitFor({ timeout: 120000 });
  // Its interface the original's, computed by the build, on the tab of its Clarity (step 17l).
  const shownTab = page => page.locator('[data-out-tabs] [aria-selected="true"]').textContent();
  assert.equal(await shownTab(converting), 'price-oracle.clarsame interface');
  assert.equal(await converting.locator('.pg-tab__mark').getAttribute('title'), `The interface of ${ORACLE}`);
  // By their names, but where two share one: the contract at an id by its id.
  assert.deepEqual(await converting.locator('[data-contract] option').allTextContents(), ['price-oracle', 'price-feed', ORACLE]);
  assert.equal(await converting.inputValue('[data-contract]'), 'price-oracle', 'the run panel is not on the contract converted');
  const callOn = async (page, contract, fn, args = []) => {
    await page.selectOption('[data-contract]', contract);
    await page.selectOption('[data-fn]', fn);
    for (const [i, v] of args.entries()) await page.fill(`[data-arg="${i}"]`, v);
    const count = await page.locator('[data-log] > li').count();
    await page.click('[data-go]');
    await page.locator('[data-log] > li').nth(count).waitFor();
    return page.locator('[data-log] > li .pg-log__result').first().textContent();
  };
  assert.equal(await callOn(converting, 'price-oracle', 'get-price'), 'ok(100)');
  assert.equal(await callOn(converting, ORACLE, 'get-price'), 'ok(100)');
  // Its link, in another browser: the same project, nothing asked of Hiro's API.
  const convertedLink = await converting.evaluate(() => location.hash);
  const linkedConverted = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await linkedConverted.route(HIRO, hiro);
  await linkedConverted.goto(`${playground}${convertedLink}`);
  await linkedConverted.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  assert.deepEqual(await projectOf(linkedConverted), convertedOracle, 'the link does not carry the project converted');
  await linkedConverted.context().close();
  assert.equal(toHiro.length, 4, 'a link to a project converted asks Hiro\'s API');
  // The project fetched opened from its link in another browser, which has no answer of Hiro's
  // API: the conversion asks for the contracts again, the progress said, and writes the same.
  const reloaded = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await reloaded.route(HIRO, hiro);
  await reloaded.goto(`${playground}${fetchedLink}`);
  await reloaded.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  await open(reloaded, `deps/${ORACLE}.clar`);
  let letGoConvert = holding(/source\/SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\/price-feed/);
  await reloaded.click('[data-convert]');
  await reloaded.click('[data-convert-new]');
  await reloaded.waitForFunction(() => /fetching .*price-feed/.test(document.querySelector('[data-status]').textContent));
  assert.equal(await reloaded.locator('[data-status]').textContent(), 'Converting price-oracle: fetching price-feed, named by price-oracle… 1 fetchedCancel');
  letGoConvert();
  held = null;
  await reloaded.waitForFunction(() => window.__playground.example.key === 'example=converted', null, { timeout: 60000 });
  assert.equal(toHiro.length, 8, 'the conversion does not ask Hiro\'s API for the contracts');
  assert.deepEqual(await projectOf(reloaded), convertedOracle, 'the conversion after a reload writes another project');
  await reloaded.context().close();

  // Back to the project converted from, as it was.
  await rebuilt(converting, () => converting.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(converting), fetchedProject, 'Back does not open the project converted from');
  assert.equal(await converting.evaluate(() => window.__playground.project.name), 'price-oracle');

  // Convert it to Lucid (step 17l), by its id, in a browser of its own: the form of From a Clarity
  // contract… over the project shown, its one field focused, Call it from Lucid at hand for an id;
  // cancelled while it fetches, nothing made; then, by Enter in the field, the project that the
  // head of a file converts to, named after the contract, the original beside it, its interface
  // the original's on its tab; its link `#convert=…`. Then Convert all to Lucid (step
  // 17n), which counts the feed and not the original, *original, read-only*: the feed converted at
  // its id as `lucidc import --into` converts it once the original, which Clarinet cannot deploy
  // after it, is out; undone, and done again; its link `&deps`. The links
  // opened in another browser convert the same again, once: opened twice, the same project, and
  // nothing asked of Hiro's API the second time; made by another lucidc, said.
  const byId = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await byId.route(HIRO, hiro);
  await byId.goto(`${playground}#example=token`);
  await byId.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  const tokenShown = await projectOf(byId);
  await byId.selectOption('#pg-example', 'new=clarity');
  assert.ok(await byId.locator('[data-start] [data-from-contract]').isVisible(), 'From a Clarity contract… opens no form in its view');
  assert.ok(await byId.locator('.pg-source').isHidden() && await byId.locator('.pg-files').isHidden(), 'the project shown beside the form of From a Clarity contract…');
  assert.equal(await byId.evaluate(() => document.activeElement.id), 'pg-from-input', 'the field has not the focus');
  assert.equal(await byId.inputValue('#pg-example'), 'new=clarity', 'the select is not on the command chosen');
  assert.deepEqual(await projectOf(byId), tokenShown, 'From a Clarity contract… changes the project shown');
  await byId.fill('#pg-from-input', ORACLE);
  assert.equal(await byId.locator('#pg-from-hint').textContent(), 'Fetched from api.hiro.so (mainnet) with the contracts it names.');
  assert.ok(await byId.locator('[data-source-version]').isHidden(), 'the version of a deployed contract asked');
  assert.deepEqual([await byId.getAttribute('[data-call-it]', 'aria-disabled'), await byId.locator('[data-call-what]').textContent()], [null, 'fetched into a new project, as a dependency'], 'Call it from Lucid does not apply to an id');
  let letGoId = holding(/source\/SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\/price-feed/);
  await byId.click('[data-convert-it]');
  await byId.waitForFunction(() => /fetching .*price-feed/.test(document.querySelector('[data-from-contract] [data-form-progress]').textContent));
  // At work: its progress, the field read-only, both ways off.
  assert.deepEqual(await byId.evaluate(() => [document.querySelector('[data-from-contract]').classList.contains('is-fetching'), document.querySelector('#pg-from-input').readOnly, [...document.querySelectorAll('.pg-from__ways .pg-btn')].map(b => b.disabled)]), [true, true, [true, true]]);
  await byId.click('[data-from-contract] [data-form-cancel]');
  letGoId();
  held = null;
  assert.equal(await byId.locator('[data-from-contract] [data-form-progress]').textContent(), 'Cancelled: nothing written.');
  assert.deepEqual([await byId.evaluate(() => window.__playground.project), await storedProjects(byId)], [null, 0], 'a cancelled conversion made a project');
  assert.ok(await byId.locator('[data-from-contract]').isVisible(), 'a cancel during the conversion leaves the form');
  toHiro.length = 0;
  // Enter in the field: Convert it to Lucid.
  assert.equal(await byId.evaluate(() => document.activeElement.id), 'pg-from-input', 'the field has not the focus after a cancel');
  await byId.keyboard.press('Enter');
  await byId.waitForFunction(() => window.__playground.project, null, { timeout: 60000 });
  assert.ok(toHiro.length <= 4, 'the conversion asks again for what the page has fetched');
  assert.equal(await byId.evaluate(() => window.__playground.project.name), 'price-oracle', 'the project is not named after the contract');
  assert.equal(await byId.evaluate(() => window.__playground.active), 'src/PriceOracle.luc');
  assert.deepEqual(await projectOf(byId), convertedOracle, 'Convert it to Lucid writes another project than the head of the file');
  assert.match(await byId.locator('[data-status]').textContent(), /^Converted price-oracle: 2 definitions, same interface(?: · \d+ lints? on the original)?$/);
  assert.ok(await byId.locator('[data-from-contract]').isHidden(), 'the form stays open');
  const convertLink = `#convert=${ORACLE}&lucidc=${version}`;
  await byId.waitForFunction(h => location.hash === h, convertLink);
  await byId.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  assert.equal(await shownTab(byId), 'price-oracle.clarsame interface');
  // A function added takes the mark away, and the link of the conversion; written back, both again.
  const oracleLucid = convertedOracle['src/PriceOracle.luc'];
  await rebuilt(byId, () => byId.locator('.pg-input').fill(oracleLucid.replace(/\n\}\n$/, '\n\n    readonly fn added(): uint {\n        return 1;\n    }\n}\n')));
  assert.equal(await shownTab(byId), 'price-oracle.clar', 'the interface is said the same after a function is added');
  await byId.waitForFunction(() => location.hash.startsWith('#project='));
  await rebuilt(byId, () => byId.locator('.pg-input').fill(oracleLucid));
  assert.equal(await shownTab(byId), 'price-oracle.clarsame interface');
  await byId.waitForFunction(h => location.hash === h, convertLink);
  // Its dependency: Convert all on the heading Dependencies, one, the original apart; the result, as
  // `lucidc import --into` converts the feed in the project without its original, whose interface
  // stays (step 17m).
  const convertAllOf = page => page.locator('[data-files] [data-convert-all]');
  assert.deepEqual([await convertAllOf(byId).innerText(), await convertAllOf(byId).getAttribute('aria-label')], ['Convert', 'Convert the dependency to Lucid']);
  assert.equal(await byId.locator(`[data-files] [data-path="deps/${ORACLE}.clar"] .pg-file__kind`).textContent(), 'original, read-only');
  const withoutOriginal = join(scratch, 'without-original');
  for (const [path, text] of Object.entries(convertedOracle)) {
    if (path === `deps/${ORACLE}.clar`) continue;
    mkdirSync(dirname(join(withoutOriginal, path)), { recursive: true });
    writeFileSync(join(withoutOriginal, path), path === 'lucid.json' ? text.replace(`,\n${entryOf(ORACLE, 42)}`, '') : text);
  }
  const feedInto = spawnSync(LUCIDC, ['import', FEED, '--api', `file://${node}`, '--into', 'lucid.json'], { cwd: withoutOriginal, encoding: 'utf8' });
  assert.equal(feedInto.status, 0, feedInto.stderr);
  await rebuilt(byId, () => convertAllOf(byId).click());
  const withDeps = await projectOf(byId);
  const treeAt = folder => Object.fromEntries(readdirSync(folder, { recursive: true, withFileTypes: true }).filter(e => e.isFile()).map(e => [relative(folder, join(e.parentPath, e.name)), readFileSync(join(e.parentPath, e.name), 'utf8')]));
  assert.deepEqual(withDeps, Object.fromEntries(Object.entries(treeAt(withoutOriginal)).map(([p, t]) => [p, t.replaceAll(`file://${node}`, 'https://api.hiro.so')])), 'the dependency is not converted as lucidc import --into converts it');
  assert.match(await byId.locator('[data-status]').textContent(), /^Converted price-feed at its id: 3 definitions, same interface; the original price-oracle left the project(?: · \d+ lints? on the original)?Undo$/);
  await byId.waitForFunction(h => location.hash === h, `#convert=${ORACLE}&deps&lucidc=${version}`);
  assert.equal(await byId.locator('[data-convert-all]:visible').count(), 0, 'Convert all to Lucid stays');
  // The description says what the project holds now: no original beside it (step 17m).
  assert.match(await byId.locator('[data-about]').innerText(), /^A contract converted to Lucid, with its dependencies\./);
  await rebuilt(byId, () => byId.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(byId), convertedOracle, 'Undo does not give the project back');
  assert.match(await byId.locator('[data-about]').innerText(), /^A contract converted to Lucid, the original beside it\./);
  await byId.waitForFunction(h => location.hash === h, convertLink);
  await rebuilt(byId, () => convertAllOf(byId).click());
  assert.deepEqual(await projectOf(byId), withDeps);
  const dependenciesTook = await byId.evaluate(() => window.__playground.timings.dependencies);
  await byId.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await byId.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.deepEqual(await byId.locator('[data-contract] option').allTextContents(), ['price-oracle', 'price-feed']);
  assert.equal(await callOn(byId, 'price-oracle', 'get-price'), 'ok(100)');
  // Each interface the original's, kept in the project out of the list (step 17m): both marks; a
  // function added to the feed takes its mark away, the oracle's staying.
  assert.ok(withDeps[`deps/${ORACLE}.json`] && withDeps[`deps/${FEED}.json`] && !withDeps[`deps/${FEED}.clar`]);
  assert.deepEqual(await filesOf(byId), ['lucid.json', 'src/PriceOracle.luc', 'deps/PriceFeed.luc'], 'an interface kept is in the list, or the feed at its id not among the dependencies');
  const feedTab = byId.locator(`[data-out-tabs] [data-tab="${FEED}"]`);
  assert.deepEqual([await shownTab(byId), await feedTab.textContent()], ['price-oracle.clarsame interface', 'price-feed.clarsame interface'], 'the interface is not said the same after the dependencies are converted');
  await open(byId, 'deps/PriceFeed.luc');
  await rebuilt(byId, () => byId.locator('.pg-input').fill(withDeps['deps/PriceFeed.luc'].replace(/\n\}\n$/, '\n\n    readonly fn added(): uint {\n        return 1;\n    }\n}\n')));
  assert.equal(await feedTab.textContent(), 'price-feed.clar', 'the interface of the feed is said the same after a function is added');
  assert.equal(await byId.locator('[data-out-tabs] [data-tab="price-oracle"]').textContent(), 'price-oracle.clarsame interface');
  await rebuilt(byId, () => byId.locator('.pg-input').fill(withDeps['deps/PriceFeed.luc']));
  assert.equal(await feedTab.textContent(), 'price-feed.clarsame interface');
  await open(byId, 'src/PriceOracle.luc');
  // Its links, in another browser: converted again, the same project; opened again, the same.
  for (const [hash, files, said] of [[`#convert=${ORACLE}&deps&lucidc=${version}`, withDeps, /^Converted price-feed at its id: /], [`#convert=${ORACLE}&lucidc=0.0.1`, convertedOracle, new RegExp(`^Converted price-oracle: 2 definitions, same interface · converted by lucidc ${version.replace(/\./g, '\\.')}; the link was made with 0\\.0\\.1(?: · \\d+ lints? on the original)?$`)]]) {
    const elsewhere = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
    // Hiro answers late, for the conversion to be seen: in the form of From a Clarity contract…,
    // its id in the field, not over the first example (step 17m).
    await elsewhere.route(HIRO, async r => { await new Promise(done => setTimeout(done, 300)); return hiro(r); });
    toHiro.length = 0;
    await elsewhere.goto(`${playground}${hash}`);
    await elsewhere.locator('[data-from-contract]').waitFor({ state: 'visible' });
    assert.equal(await elsewhere.locator('#pg-from-input').inputValue(), ORACLE);
    assert.ok(await elsewhere.locator('[data-from-contract] [data-form-progress]').isVisible(), `${hash}: its progress is not in the form`);
    // Meanwhile the address is still the link and the title the command's (17m).
    assert.equal(await elsewhere.evaluate(() => location.hash), hash);
    assert.equal(await elsewhere.title(), 'From a Clarity contract · Playground | Lucid');
    await elsewhere.waitForFunction(f => window.__playground.project && [...window.__playground.files.keys()].length === f, Object.keys(files).length, { timeout: 60000 });
    await elsewhere.waitForFunction(() => /^Converted/.test(document.querySelector('[data-status]').textContent));
    assert.deepEqual(await projectOf(elsewhere), files, `${hash} does not convert the same`);
    assert.equal(await elsewhere.evaluate(() => window.__playground.project.name), 'price-oracle');
    assert.match(await elsewhere.locator('[data-status]').textContent(), said);
    assert.equal(await elsewhere.locator('[data-status] [data-undo]').count(), 0, `${hash}: Undo offered for a conversion the reader did not make`);
    assert.equal(toHiro.length, 4, `${hash}: the contracts are not fetched once`);
    const made = await elsewhere.evaluate(() => window.__playground.project.id);
    await elsewhere.goto('about:blank');
    await elsewhere.goto(`${playground}${hash}`);
    await elsewhere.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
    assert.deepEqual([await elsewhere.evaluate(() => window.__playground.project?.id), await storedProjects(elsewhere), toHiro.length], [made, 1, 4], `${hash} opened twice: another project, or a request`);
    await elsewhere.context().close();
  }
  await byId.context().close();

  // A contract that writes the address of its deployer (step 22d): its link converts it as
  // `lucidc import` does, the lines that name that address marked in the Lucid, and said.
  const nativeAdmin = imported([ADMIN, '--api', `file://${node}`, '--out', 'admin'], scratch);
  const admin = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await admin.route(HIRO, hiro);
  await admin.goto(`${playground}#convert=${ADMIN}&lucidc=${version}`);
  await admin.waitForFunction(() => /^Converted/.test(document.querySelector('[data-status]')?.textContent ?? ''), null, { timeout: 60000 });
  assert.match(await admin.locator('[data-status]').textContent(), /^Converted price-admin: 3 definitions, same interface; the address of the original's deployer on 2 lines(?: · \d+ lints? on the original)?$/);
  const adminLucid = (await projectOf(admin))['src/PriceAdmin.luc'];
  assert.equal(adminLucid, nativeAdmin['src/PriceAdmin.luc'], 'the Lucid is not the one of lucidc import');
  assert.equal(adminLucid.split('\n').filter(l => l.trim() === "// lucidc import: the address of the original's deployer: a copy deployed from another address still names it").length, 2, adminLucid);
  await admin.context().close();

  // A conversion whose original a dependency calls back, published after it: the link `#convert=`
  // of the keeper writes the project of `lucidc import`, the original kept among the dependencies;
  // Clarinet's check deploys them as `lucidc build` has Clarinet publish them, by their height,
  // each after what it calls and not after what it names as a value, and validates the project,
  // as `lucidc build` validates the command's; the router called through the original. Then
  // Convert all to Lucid: the original, which the pool calls at its id, converted at its id with the
  // three others, as `lucidc import --into` converts the router, the pool, the keeper, then the
  // trait that the keeper uses; validated, and the router called through them.
  const nativeKeeper = imported([KEEPER, '--api', `file://${node}`, '--out', 'called-back'], scratch);
  const keeperBuild = spawnSync(LUCIDC, ['build'], { cwd: join(scratch, 'called-back'), encoding: 'utf8' });
  assert.equal(keeperBuild.status, 0, keeperBuild.stderr);
  const calledBack = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await calledBack.route(HIRO, hiro);
  await calledBack.goto(`${playground}#convert=${KEEPER}`);
  await calledBack.waitForFunction(() => {
    const p = window.__playground;
    return p.project && p.verdict?.generation === p.generation && document.querySelector('[data-clarinet]').dataset.state !== 'pending';
  }, null, { timeout: 120000 });
  const keeperProject = await projectOf(calledBack);
  for (const [path, text] of Object.entries(nativeKeeper)) {
    if (path !== '.gitignore') assert.equal(keeperProject[path], text.replaceAll(`file://${node}`, 'https://api.hiro.so'), `${path} is not what lucidc import writes`);
  }
  assert.ok(nativeKeeper['lucid.json'].includes(entryOf(KEEPER, 44)), 'the original is not among the dependencies');
  assert.equal(await calledBack.locator('[data-clarinet]').getAttribute('data-state'), 'ok', `Clarinet's check refuses what lucidc build validates: ${JSON.stringify(await problemsListed(calledBack))}`);
  assert.deepEqual(await calledBack.evaluate(() => window.__playground.plan.deployments.map(d => d.id)), [TRAIT, KEEPER, POOL, ROUTER, `${DEPLOYER}.keeper`]);
  await calledBack.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.equal(await callOn(calledBack, ROUTER, 'route'), 'ok(true)');
  const folderKeeper = join(scratch, 'called-back-all');
  for (const [path, text] of Object.entries(keeperProject)) {
    mkdirSync(dirname(join(folderKeeper, path)), { recursive: true });
    writeFileSync(join(folderKeeper, path), text);
  }
  for (const id of [ROUTER, POOL, KEEPER, TRAIT]) {
    const into = spawnSync(LUCIDC, ['import', id, '--api', `file://${node}`, '--into', 'lucid.json'], { cwd: folderKeeper, encoding: 'utf8' });
    assert.equal(into.status, 0, into.stderr);
  }
  const keeperAll = Object.fromEntries(Object.entries(treeOf(folderKeeper)).map(([path, text]) => [path, text.replaceAll(`file://${node}`, 'https://api.hiro.so')]));
  const keeperButton = calledBack.locator('[data-files] [data-convert-all]');
  const keeperCount = await keeperButton.innerText();
  await keeperButton.click();
  await calledBack.waitForFunction(() => /^(Converted|Not converted)/.test(document.querySelector('[data-status]').textContent), null, { timeout: 60000 });
  assert.match(await calledBack.locator('[data-status]').textContent(), /^Converted the 4 dependencies at their ids: \d+ definitions, same interfaces(?: · \d+ lints? on the original)?Undo$/);
  assert.equal(keeperCount, 'Convert all 4');
  assert.deepEqual(await projectOf(calledBack), keeperAll, 'Convert all to Lucid does not write what lucidc import --into writes, the router, the pool, the keeper, then the trait');
  assert.equal(await calledBack.evaluate(() => window.__playground.project.convert.deps), true, 'the link of the conversion does not say its dependencies');
  await calledBack.waitForFunction(() => {
    const p = window.__playground;
    return p.verdict?.generation === p.generation && document.querySelector('[data-clarinet]').dataset.state !== 'pending';
  }, null, { timeout: 120000 });
  assert.equal(await calledBack.locator('[data-clarinet]').getAttribute('data-state'), 'ok', `Clarinet's check refuses the dependencies converted: ${JSON.stringify(await problemsListed(calledBack))}`);
  await calledBack.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.equal(await callOn(calledBack, ROUTER, 'route'), 'ok(true)');
  // Each at its id in deps/, the keeper beside the visitor's, the same text: the list tells them
  // apart, the visitor's among the project's own files by its name, the other with the
  // dependencies by its id shortened, the whole in its title, and so does the head of the editor.
  assert.equal(keeperAll['deps/Keeper.luc'], keeperAll['src/Keeper.luc'], 'the keeper at its id is not the text of the visitor\'s');
  const rowsOf = page => page.locator('[data-files] [data-path]').evaluateAll(rows => rows.map(r => [r.closest('ul').getAttribute('aria-labelledby'), r.dataset.path, r.querySelector('.pg-file__kind').textContent.split(' · ')[0], r.title]));
  const at = name => ['pg-deps-title', `deps/${name.replace(/(^|-)([a-z])/g, (_, __, c) => c.toUpperCase())}.luc`, `contract SP3TA….${name}`, `${ADDRESS}.${name}`];
  assert.deepEqual(await rowsOf(calledBack), [['pg-files-title', 'lucid.json', 'manifest', ''], ['pg-files-title', 'src/Keeper.luc', 'contract keeper', ''], ...['approver-trait', 'keeper', 'pool', 'router'].map(at)], 'the list does not tell the keeper at its id from the visitor\'s');
  await open(calledBack, 'deps/Keeper.luc');
  assert.deepEqual([await calledBack.locator('[data-file-kind]').textContent(), await calledBack.locator('[data-file-kind]').getAttribute('title')], ['contract SP3TA….keeper', KEEPER]);
  // Make it mine (step 22f) on the pool, which the keeper at its id names and the router calls, as
  // the visitor of alex-vault makes a dependency theirs: a copy, as `lucidc own` writes it from the
  // same files, which calls the visitor's keeper, the copy of the keeper already, and which the
  // visitor's keeper names; the originals untouched, kept for those at their ids; the editor on the
  // copy; validated, called by its name, and undone byte for byte.
  const ownedKeeper = ids => {
    const folder = join(scratch, `own-${ids.map(id => id.split('.')[1]).join('-')}`);
    for (const [path, text] of Object.entries(keeperAll)) {
      mkdirSync(dirname(join(folder, path)), { recursive: true });
      writeFileSync(join(folder, path), text);
    }
    const run = spawnSync(LUCIDC, ['own', ...ids], { cwd: folder, encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr);
    return treeOf(folder);
  };
  await open(calledBack, 'deps/Pool.luc');
  await rebuilt(calledBack, () => calledBack.click('[data-own]'));
  assert.equal(await calledBack.locator('[data-status] .pg-status__text').textContent(), "Made pool yours; the original stays at its id, named by router and 1 other; 1 line still names its original's deployer: Problems lists it.");
  assert.equal(await calledBack.locator('[data-status] .pg-status__text').getAttribute('title'), `Made pool yours; the original stays at its id, named by ${ROUTER} and 1 other; 1 line still names its original's deployer: Problems lists it.`);
  const poolMine = await projectOf(calledBack);
  assert.deepEqual(poolMine, ownedKeeper([POOL]), 'Make it mine does not write what lucidc own writes, the pool');
  assert.equal(poolMine['src/Pool.luc'], keeperAll['deps/Pool.luc'].replaceAll(`'${KEEPER}`, '.keeper'));
  assert.equal(poolMine['src/Keeper.luc'], keeperAll['src/Keeper.luc'].replaceAll(`'${POOL}`, '.pool'));
  for (const path of Object.keys(keeperAll).filter(p => p.startsWith('deps/'))) assert.equal(poolMine[path], keeperAll[path], `${path} changed`);
  assert.equal(await calledBack.evaluate(() => window.__playground.active), 'src/Pool.luc', 'the editor is not on the copy');
  await calledBack.waitForFunction(() => {
    const p = window.__playground;
    return p.verdict?.generation === p.generation && document.querySelector('[data-clarinet]').dataset.state !== 'pending';
  }, null, { timeout: 120000 });
  assert.equal(await calledBack.locator('[data-clarinet]').getAttribute('data-state'), 'ok', `Clarinet's check refuses the pool made yours: ${JSON.stringify(await problemsListed(calledBack))}`);
  await calledBack.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.equal(await callOn(calledBack, 'pool', 'approved'), 'ok(true)');
  assert.equal(await callOn(calledBack, ROUTER, 'route'), 'ok(true)');
  await rebuilt(calledBack, () => calledBack.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(calledBack), keeperAll, 'Undo does not give the project back');
  // On the keeper at its id: the visitor's keeper, of its interface, is its copy already; once it
  // has another interface, refused, the two told apart, nothing changed.
  await open(calledBack, 'deps/Keeper.luc');
  await calledBack.click('[data-own]');
  assert.equal(await calledBack.locator('[data-status] .pg-status__text').textContent(), "Made keeper yours: src/Keeper.luc is its copy already; the original stays at its id, named by pool; 2 lines still name its original's deployer: Problems lists them.");
  assert.deepEqual(await projectOf(calledBack), ownedKeeper([KEEPER]), 'Make it mine does not write what lucidc own writes, the keeper');
  await rebuilt(calledBack, () => calledBack.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(calledBack), keeperAll, 'Undo does not give the project back');
  await open(calledBack, 'src/Keeper.luc');
  const otherKeeper = keeperAll['src/Keeper.luc'].replace(/\n}\s*$/, '\n\n    readonly fn version(): uint {\n        return 2;\n    }\n}\n');
  await rebuilt(calledBack, () => calledBack.locator('.pg-input').fill(otherKeeper));
  const otherProject = await projectOf(calledBack);
  await open(calledBack, 'deps/Keeper.luc');
  await calledBack.click('[data-own]');
  assert.equal(await calledBack.locator('[data-status] .pg-status__text').textContent(), 'Not made yours: keeper, src/Keeper.luc, has another interface than SP3TA….keeper, whose copy deploys as keeper: rename that contract first.');
  assert.equal(await calledBack.locator('[data-status]').getAttribute('data-tone'), 'error');
  assert.deepEqual(await projectOf(calledBack), otherProject, 'a refusal of Make it mine changed the project');
  await open(calledBack, 'src/Keeper.luc');
  await rebuilt(calledBack, () => calledBack.locator('.pg-input').fill(keeperAll['src/Keeper.luc']));
  assert.deepEqual(await projectOf(calledBack), keeperAll);
  await calledBack.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await calledBack.locator('[data-call]').waitFor({ timeout: 120000 });
  await calledBack.waitForFunction(() => document.querySelectorAll('[data-sender] option').length === 10, null, { timeout: 120000 });
  // The address that deploys them among the senders, after the accounts: the router, at its id, is
  // its own, closed by it alone.
  const senders = await calledBack.locator('[data-sender] option').evaluateAll(options => options.map(o => [o.textContent, o.value]));
  assert.deepEqual(senders.slice(-2), [['wallet_8', 'ST3NBRSFKX28FQ2ZJ1MAKX58HKHSDGNV5N7R21XCP'], ['SP3TA…VAHF', ADDRESS]], 'the address that deploys the dependencies is not a sender');
  assert.equal(senders.length, 10);
  await calledBack.selectOption('[data-sender]', { label: 'deployer' });
  assert.equal(await callOn(calledBack, ROUTER, 'close'), 'err(401)');
  await calledBack.selectOption('[data-sender]', { label: 'SP3TA…VAHF' });
  assert.equal(await callOn(calledBack, ROUTER, 'close'), 'ok(true)');
  assert.match(await calledBack.locator('[data-log] > li .pg-log__by').first().textContent(), /^router, by SP3TA…VAHF/);
  // The what-if of docs/import.md: the entry of the keeper's id pointed to the visitor's source,
  // which both entries share, listed once with both names, the other file named by no entry; Add to
  // lucid.json refuses its name, taken, as New contract does; a rename takes both entries with it.
  await open(calledBack, 'lucid.json');
  const sharedManifest = keeperAll['lucid.json'].replace(`{ "name": "${KEEPER}", "source": "deps/Keeper.luc" }`, `{ "name": "${KEEPER}", "source": "src/Keeper.luc" }`);
  assert.notEqual(sharedManifest, keeperAll['lucid.json']);
  await rebuilt(calledBack, () => calledBack.locator('.pg-input').fill(sharedManifest));
  assert.deepEqual((await rowsOf(calledBack)).slice(0, 4), [['pg-files-title', 'lucid.json', 'manifest', ''], ['pg-files-title', 'deps/Keeper.luc', 'contract, not in lucid.json', ''], ['pg-files-title', 'src/Keeper.luc', 'contracts keeper and SP3TA….keeper', `keeper, ${KEEPER}`], at('approver-trait')], 'a file that two entries name is not listed with both');
  assert.deepEqual((await built(calledBack)).contracts.map(c => c.name).filter(n => n.endsWith('keeper')), ['keeper', KEEPER]);
  await open(calledBack, 'deps/Keeper.luc');
  assert.ok(await calledBack.locator('[data-add]').isVisible());
  await calledBack.click('[data-add]');
  assert.equal(await calledBack.locator('[data-status]').textContent(), 'lucid.json already deploys a contract named keeper.');
  assert.equal(await calledBack.locator('[data-status]').getAttribute('data-tone'), 'error');
  assert.equal(await calledBack.evaluate(() => window.__playground.files.get('lucid.json').text), sharedManifest, 'Add to lucid.json gives a name twice');
  await open(calledBack, 'src/Keeper.luc');
  await calledBack.click('[data-rename-file]');
  await calledBack.fill('#pg-rename-input', 'src/MyKeeper.luc');
  await rebuilt(calledBack, () => calledBack.press('#pg-rename-input', 'Enter'));
  assert.equal(await calledBack.evaluate(() => window.__playground.files.get('lucid.json').text), sharedManifest.replaceAll('"src/Keeper.luc"', '"src/MyKeeper.luc"'), 'a rename does not take both entries with it');
  await calledBack.context().close();

  // Convert it to Lucid from Clarity pasted: Call it from Lucid, which takes an id, unavailable and
  // its reason in its place, a click on it doing nothing, back for an id; the version, which the
  // first line says, chosen; Shift+Enter a new line; none, asked by Enter in the field, the focus
  // on it; chosen, and Enter there: the project of `lucidc import contract.clar --clarity-version
  // 2`, named after the contract, its code run at deployment in `init` (step 18d) and its
  // migrations under their comments, no `clarity { }` block, the original beside it as
  // `contract-original` in Clarity 2, in epoch 4.0, both called. Its warnings, lints on
  // the original (step 17l): on the message line once validated, in the verdict, above Problems and
  // beside the file; once the file is edited, the visitor's warnings. Its download built by `lucidc
  // build`. The version chosen remembered; a .clar opened, and one dropped on the page.
  // A contract written for this test, in Clarity 2, whose `unwrap-panic` lucidc warns of.
  const pasted = ';; A counter and its start (Clarity 2), pasted.\n(define-constant err-too-big (err u100))\n(define-data-var count uint u0)\n(define-data-var started uint u0)\n\n;; Run once, at deployment.\n(var-set started block-height)\n\n' +
    '(define-public (add (n uint))\n  (begin\n    (asserts! (< n u10) err-too-big)\n    (var-set count (+ (var-get count) n))\n    (ok (var-get count))))\n\n(define-read-only (get-count) (var-get count))\n\n(define-read-only (first) (unwrap-panic (some u1)))\n\n(define-read-only (age)\n  (- block-height (var-get started)))\n';
  const projectBefore = await converting.evaluate(() => window.__playground.project.id);
  const askedBefore = toHiro.length;
  await converting.selectOption('#pg-example', 'new=clarity');
  await converting.fill('#pg-from-input', pasted);
  assert.equal(await converting.locator('#pg-from-hint').textContent(), `contract.clar, ${pasted.trim().split('\n').length} lines of Clarity.`);
  assert.equal(await converting.inputValue('#pg-from-version'), '2', 'the version that the first line says is not chosen');
  const callState = () => converting.evaluate(() => [document.querySelector('[data-call-it]').getAttribute('aria-disabled'), document.querySelector('[data-call-what]').textContent]);
  assert.deepEqual(await callState(), ['true', 'needs a deployed contract, by its id'], 'Call it from Lucid applies to Clarity pasted');
  assert.equal(await converting.locator('[data-call-it]').getAttribute('aria-describedby'), 'pg-from-call', 'the reason is not the description of Call it from Lucid');
  // In the order of the keys still, with its reason: a click or Enter on it does nothing.
  assert.ok(await converting.locator('[data-call-it]').evaluate(b => { b.focus(); return document.activeElement === b && !b.disabled; }), 'Call it from Lucid leaves the order of the keys');
  await converting.keyboard.press('Enter');
  await converting.click('[data-call-it]', { force: true });
  await converting.waitForTimeout(200);
  assert.deepEqual([await converting.locator('#pg-from-error').isHidden(), await converting.locator('[data-from-contract] [data-form-progress]').isHidden(), await converting.locator('[data-from-contract]').isVisible(), await converting.evaluate(() => window.__playground.project.id), toHiro.length], [true, true, true, projectBefore, askedBefore], 'Call it from Lucid does something for Clarity pasted');
  await converting.fill('#pg-from-input', ORACLE);
  assert.deepEqual(await callState(), [null, 'fetched into a new project, as a dependency'], 'Call it from Lucid does not apply to an id again');
  assert.ok(await converting.locator('[data-source-version]').isHidden());
  await converting.fill('#pg-from-input', pasted);
  await converting.locator('#pg-from-input').press('Control+End');
  await converting.keyboard.press('Shift+Enter');
  assert.equal(await converting.inputValue('#pg-from-input'), `${pasted}\n`, 'Shift+Enter does not write a new line');
  assert.ok(await converting.locator('[data-from-contract]').isVisible() && await converting.locator('#pg-from-error').isHidden(), 'Shift+Enter converts');
  await converting.fill('#pg-from-input', pasted);
  await converting.selectOption('#pg-from-version', '');
  await converting.locator('#pg-from-input').press('Enter');
  assert.equal(await converting.locator('#pg-from-error').textContent(), 'Give its version of Clarity: the source does not say it.');
  assert.equal(await converting.evaluate(() => document.activeElement.id), 'pg-from-version', 'the version asked has not the focus');
  assert.equal(await converting.getAttribute('#pg-from-version', 'aria-invalid'), 'true');
  mkdirSync(join(scratch, 'file'));
  writeFileSync(join(scratch, 'file', 'contract.clar'), pasted);
  const nativeFile = imported(['contract.clar', '--clarity-version', '2'], join(scratch, 'file'));
  await converting.selectOption('#pg-from-version', '2');
  assert.equal(await converting.evaluate(() => document.activeElement.id), 'pg-from-version');
  await converting.keyboard.press('Enter');
  await converting.waitForFunction(() => window.__playground.active === 'src/Contract.luc', null, { timeout: 60000 });
  assert.equal(await converting.evaluate(() => window.__playground.project.name), 'contract');
  const fileProject = await converting.evaluate(() => window.__playground.project.id);
  const fileTimings = await converting.evaluate(() => window.__playground.timings.convert);
  const convertedFile = await projectOf(converting);
  for (const [path, text] of Object.entries(nativeFile)) {
    if (path === '.gitignore' || path === 'lucid.json') continue;
    assert.equal(convertedFile[path], text, `${path} is not what lucidc import writes`);
  }
  assert.deepEqual(JSON.parse(convertedFile['lucid.json']), { ...JSON.parse(nativeFile['lucid.json']), dependencies: [{ name: 'contract-original', source: 'deps/contract-original.clar' }] });
  assert.equal(convertedFile['deps/contract-original.clar'], pasted);
  assert.equal(convertedFile['deps/contract-original.json'], '{"epoch":"Epoch40","clarity_version":"Clarity2"}\n');
  assert.deepEqual(Object.keys(convertedFile).sort(), ['deps/contract-original.clar', 'deps/contract-original.json', 'lucid.json', 'src/Contract.luc']);
  const contractLucid = convertedFile['src/Contract.luc'];
  assert.ok(contractLucid.startsWith('// Imported from contract.clar.\n\ncontract Contract {'), contractLucid);
  assert.ok(contractLucid.includes('    init {\n        // Run once, at deployment.\n        // lucidc import: `block-height` (Clarity 1–2) written `block.tenure_height`: since epoch 3.0 it reads the tenure height\n        started = block.tenure_height;\n    }\n'), contractLucid);
  assert.ok(!contractLucid.includes('clarity {'), contractLucid);
  assert.ok(contractLucid.includes('        // lucidc import: `block-height` (Clarity 1–2) written `block.tenure_height`: since epoch 3.0 it reads the tenure height\n        return block.tenure_height - started;'), contractLucid);
  const fileResult = 'Converted contract.clar: 7 definitions, interface not compared; 2 migrated';
  assert.match(await converting.locator('[data-status]').textContent(), new RegExp(`^${fileResult.replace(/[.()]/g, '\\$&')}(?: · \\d+ lints? on the original)?$`));
  await converting.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await converting.locator('[data-call]').waitFor({ timeout: 120000 });
  // The lints on the original, said as such where its warnings are counted.
  const lintCount = (await built(converting)).diagnostics.filter(d => d.severity === 'warning').length;
  assert.ok(lintCount >= 1, 'no warning on the contract converted');
  const linted = `${lintCount} lint${lintCount === 1 ? '' : 's'}`;
  assert.equal(await converting.locator('[data-status]').textContent(), `${fileResult} · ${linted} on the original`);
  assert.match(await converting.locator('[data-clarinet]').getAttribute('title'), new RegExp(`^Validated by Clarinet in [\\d.]+ ms, ${linted} on the original$`));
  assert.equal(await converting.locator('[data-problems-head]').textContent(), `${linted} on the original · Warnings and lints, opens in a new tab`);
  assert.equal(await converting.locator('[data-problems-head]').getAttribute('title'), `${linted} on the original, whose code the conversion keeps as it was`);
  assert.equal(await converting.locator('[data-problems-head] a').getAttribute('href'), '../docs/warnings/');
  assert.equal(await converting.locator('[data-problems-head] a').getAttribute('target'), '_blank');
  assert.match(await converting.locator('[data-files] [data-path="src/Contract.luc"]').textContent(), new RegExp(`· ${linted}$`));
  assert.deepEqual(await converting.locator('[data-contract] option').allTextContents(), ['contract', 'contract-original']);
  // The same results: the original's written with their `u`, its source the only type of its
  // results, as for any Clarity dependency without its interface.
  assert.equal(await callOn(converting, 'contract', 'add', ['5']), 'ok(5)');
  assert.equal(await callOn(converting, 'contract-original', 'add', ['5']), 'ok(5u)');
  assert.equal(await callOn(converting, 'contract', 'add', ['12']), 'err(100)');
  assert.equal(await callOn(converting, 'contract-original', 'add', ['12']), 'err(100u)');
  assert.equal(await callOn(converting, 'contract', 'get-count'), '5');
  assert.equal(await callOn(converting, 'contract-original', 'get-count'), '5u');
  // Its download, in a folder named after the contract, built by `lucidc build` to the Clarity of
  // the page, Clarinet validating the original in Clarity 2 beside it.
  const [convertedZip] = await Promise.all([converting.waitForEvent('download'), converting.click('[data-download]')]);
  assert.equal(convertedZip.suggestedFilename(), 'contract.zip');
  const convertedEntries = unzip(readFileSync(await convertedZip.path()));
  assert.deepEqual([...convertedEntries.keys()].sort(), ['.gitignore', 'deps/contract-original.clar', 'deps/contract-original.json', 'lucid.json', 'src/Contract.luc'].map(p => `contract/${p}`).sort());
  for (const [path, text] of convertedEntries) {
    mkdirSync(dirname(join(scratch, 'downloaded', path)), { recursive: true });
    writeFileSync(join(scratch, 'downloaded', path), text);
  }
  const convertedBuild = spawnSync(LUCIDC, ['build'], { cwd: join(scratch, 'downloaded', 'contract'), encoding: 'utf8' });
  assert.equal(convertedBuild.status, 0, convertedBuild.stderr);
  assert.equal(readFileSync(join(scratch, 'downloaded', 'contract', 'contracts', 'contract.clar'), 'utf8'), (await built(converting)).contracts[0].clarity);
  // Edited, the file is the visitor's: its warnings are warnings.
  await converting.locator('.pg-input').press('Control+End');
  await rebuilt(converting, () => converting.keyboard.type('// edited\n'));
  await converting.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  assert.match(await converting.locator('[data-clarinet]').getAttribute('title'), new RegExp(`^Validated by Clarinet in [\\d.]+ ms, ${lintCount} warning${lintCount === 1 ? '' : 's'}$`));
  assert.ok(await converting.locator('[data-problems-head]').isHidden(), 'the lints on the original stay after an edit');
  // The version chosen, remembered; a .clar opened, named after its file; one dropped on the page.
  await converting.selectOption('#pg-example', 'new=clarity');
  await converting.fill('#pg-from-input', pasted.replace(' (Clarity 2)', ''));
  assert.equal(await converting.inputValue('#pg-from-version'), '2', 'the version chosen last is not remembered');
  await converting.setInputFiles('[data-clar-file]', { name: 'vault.clar', mimeType: 'text/plain', buffer: Buffer.from(pasted) });
  await converting.waitForFunction(() => /^vault\.clar, /.test(document.querySelector('#pg-from-hint').textContent));
  assert.equal(await converting.inputValue('#pg-from-input'), pasted);
  assert.deepEqual(await callState(), ['true', 'needs a deployed contract, by its id'], 'Call it from Lucid applies to a .clar');
  await converting.click('[data-from-contract] [data-form-cancel]');
  assert.ok(await converting.locator('[data-from-contract]').isHidden());
  const dropped = await converting.evaluateHandle(text => { const t = new DataTransfer(); t.items.add(new File([text], 'dropped.clar')); return t; }, pasted);
  await converting.dispatchEvent('[data-out-code]', 'drop', { dataTransfer: dropped });
  await converting.waitForFunction(() => /^dropped\.clar, /.test(document.querySelector('#pg-from-hint').textContent));
  assert.ok(await converting.locator('[data-from-contract]').isVisible(), 'a .clar dropped does not open the form');
  // Refused, `at-block`: said under the field, at its line; no project made.
  const past = '(define-data-var n uint u0)\n(define-read-only (past) (at-block 0x0101010101010101010101010101010101010101010101010101010101010101 (var-get n)))\n';
  const madeBefore = await storedProjects(converting);
  await converting.fill('#pg-from-input', past);
  await converting.selectOption('#pg-from-version', '2');
  await converting.click('[data-convert-it]');
  await converting.waitForFunction(() => !document.querySelector('#pg-from-error').hidden);
  assert.match(await converting.locator('#pg-from-error').textContent(), /^Not converted: line 2: `at-block` reads the state of a past block: .*\.$/);
  assert.equal(await converting.locator('[data-from-contract] [data-form-progress]').textContent(), 'Nothing written.');
  assert.equal(await converting.getAttribute('#pg-from-input', 'aria-invalid'), 'true');
  assert.equal(await storedProjects(converting), madeBefore, 'a refusal made a project');
  // Refused, a contract called and not given: the two ways to give it, in the page's words.
  await converting.fill('#pg-from-input', '(define-public (f) (contract-call? .token-x mint u1 tx-sender))\n');
  await converting.selectOption('#pg-from-version', '2');
  await converting.click('[data-convert-it]');
  await converting.waitForFunction(() => /token-x/.test(document.querySelector('#pg-from-error').textContent));
  assert.match(await converting.locator('#pg-from-error').textContent(), /^Not converted: contracts called and not given: `\.token-x`, called by [\w.-]+\.clar: convert the contract by its id if it is deployed, which fetches what it calls, or in a project that holds them\.$/);
  assert.equal(await storedProjects(converting), madeBefore, 'a refusal made a project');
  await converting.click('[data-from-contract] [data-form-cancel]');

  // The head of a Clarity file (step 17g), in a project that holds one: refused at its line in
  // Problems, the line selected, the project untouched; an edit takes the refusal away.
  await converting.selectOption('#pg-example', 'new=empty');
  await converting.click('[data-new-file]');
  await converting.fill('#pg-new-input', 'contract.clar');
  await rebuilt(converting, () => converting.press('#pg-new-input', 'Enter'));
  await rebuilt(converting, () => converting.locator('.pg-input').fill(past));
  const untouched = await projectOf(converting);
  const refusedProject = await converting.locator('#pg-example').inputValue();
  await converting.click('[data-convert]');
  await converting.selectOption('#pg-convert-version', '2');
  await converting.click('[data-convert-new]');
  await converting.waitForFunction(() => window.__playground.refusal, null, { timeout: 60000 });
  assert.equal(await converting.locator('#pg-example').inputValue(), refusedProject);
  assert.deepEqual(await projectOf(converting), untouched, 'a refusal changed the project');
  assert.match(await converting.locator('[data-status]').textContent(), /^Not converted, line 2: at-block reads the state of a past block: .*\.$/);
  assert.equal(await converting.locator('[data-status]').getAttribute('data-tone'), 'error');
  assert.equal(await converting.locator('[data-bottom="problems"]').getAttribute('aria-selected'), 'true', 'Problems is not shown with the refusal');
  const [refusedRow] = await problemsListed(converting);
  assert.match(refusedRow.message, /^the import is refused: at-block/);
  assert.deepEqual([refusedRow.file, refusedRow.at, refusedRow.origin], ['contract.clar', '2:1', 'import']);
  assert.match(await converting.locator('[data-files] [data-path="contract.clar"]').textContent(), /1 error/);
  assert.equal(await converting.evaluate(() => { const t = document.querySelector('.pg-input'); return t.value.slice(t.selectionStart, t.selectionEnd); }), past.split('\n')[1], 'the line refused is not selected');
  assert.deepEqual(JSON.parse(await converting.evaluate(id => localStorage.getItem(`lucid-playground:project:${id}`), fileProject)).edits['src/Contract.luc'], `${contractLucid}// edited\n`, 'a refusal changed the project converted before');
  // The Clarity pane on a Clarity file in the editor says so, its tabs at hand (step 17l, D1).
  assert.match(await converting.locator('[data-out-code]').textContent(), /^contract is Clarity: the editor shows it\. The tabs? above (?:is|are) the Clarity of its Lucid\.$/);
  assert.equal(await converting.locator('[data-out-tabs] [aria-selected="true"]').count(), 0);
  // An edit takes the refusal away.
  await converting.locator('.pg-input').press('End');
  await rebuilt(converting, () => converting.keyboard.type(' '));
  assert.deepEqual(await problemsListed(converting), [], 'the refusal stays after an edit');

  // A trap, a fault of lucidc in a call (v0.17): said where that call says its failures, lucidc
  // started again from the module that the page compiled at its opening, nothing downloaded, and
  // the page going on. In the import, on the counter pasted above: not converted, the project as
  // it was; then a build, a format and the same conversion, by the new instance.
  await rebuilt(converting, () => converting.locator('.pg-input').fill(pasted));
  const beforeTrap = await projectOf(converting);
  assert.equal(await converting.evaluate(() => window.__instances), 1);
  await converting.evaluate(() => { window.__trap = 'lucid_import'; });
  await converting.click('[data-convert]');
  await converting.selectOption('#pg-convert-version', '2');
  await converting.click('[data-convert-new]');
  await converting.waitForFunction(() => /^Not converted/.test(document.querySelector('[data-status]').textContent), null, { timeout: 60000 });
  assert.equal(await converting.evaluate(() => window.__trap), null, 'the import did not reach the module');
  assert.equal(await converting.locator('[data-status]').textContent(), 'Not converted: lucidc import failed: memory access out of bounds.');
  assert.deepEqual(await projectOf(converting), beforeTrap, 'a trap in the import changed the project');
  assert.equal(await converting.evaluate(() => window.__instances), 2, 'lucidc is not started again after a trap in the import');
  // In a build: not compiled, the fault in Problems; the next edit builds.
  await converting.evaluate(() => { window.__trap = 'lucid_build'; });
  await converting.locator('.pg-input').press('End');
  await rebuilt(converting, () => converting.keyboard.type(' '));
  assert.match(await converting.locator('[data-lucid]').textContent(), /Not compiled: 1 error/);
  const [trapped] = await problemsListed(converting);
  assert.deepEqual([trapped.message, trapped.origin, trapped.file], ['lucidc build failed: memory access out of bounds', 'lucidc', null]);
  assert.equal(await converting.evaluate(() => window.__instances), 3, 'lucidc is not started again after a trap in a build');
  await rebuilt(converting, () => converting.keyboard.type(' '));
  await converting.locator('[data-lucid][data-state="ok"]').waitFor();
  assert.deepEqual(await problemsListed(converting), [], 'the fault of the build stays after an edit');
  await open(converting, 'src/Main.luc');
  await rebuilt(converting, () => converting.click('[data-format]'));
  assert.equal((await projectOf(converting))['src/Main.luc'], 'contract Main {}\n', 'Format after a trap does not format');
  await open(converting, 'contract.clar');
  await converting.click('[data-convert]');
  await converting.selectOption('#pg-convert-version', '2');
  await converting.click('[data-convert-new]');
  await converting.waitForFunction(() => window.__playground.active === 'src/Contract.luc', null, { timeout: 60000 });
  assert.equal((await projectOf(converting))['src/Contract.luc'], convertedFile['src/Contract.luc'], 'the conversion after a trap writes another contract');
  assert.deepEqual(modulesAsked.filter(m => m.startsWith('lucidc')), ['lucidc'], 'lucidc is downloaded again after a trap');
  await converting.context().close();

  // 20. The visitor's projects (v0.17, step 17j). Save as project: an example with its edits copied
  // into a project named after it, the example keeping its draft; renamed, the name in its link and
  // in the select, kept after a reload; a name taken refused; deleted, the example opened, then
  // undone. A storage full: said, the change kept in the page, then stored once there is room. A
  // project's link opened in another browser: a new project there, the same files and name, and the
  // same link again opens it, no other. Then Convert in this project, as `lucidc import --into`
  // converts it from the same files: a Clarity file of the project under its name, the file
  // replaced, undone; a deployed dependency at its id, refused while a dependency deployed in an
  // earlier epoch calls it, then the one that calls it converted first, each validated by Clarinet
  // and called in the run panel at its id, the contracts that name them unchanged.
  const saving = await fresh('#example=token');
  await saving.locator('.pg-input').press('Control+End');
  await saving.keyboard.type('// saved');
  await saving.waitForFunction(() => window.__playground.origin === 'draft');
  const tokenDraft = await textOf(saving);
  await saving.click('[data-save-project]');
  assert.deepEqual(await saving.evaluate(() => [window.__playground.origin, window.__playground.project.name]), ['project', 'Token']);
  assert.equal(await textOf(saving), tokenDraft, 'Save as project does not keep the edits');
  assert.equal(await saving.locator('[data-status]').textContent(), 'Saved as your project Token; the example keeps its draft.');
  assert.equal(await saving.evaluate(() => JSON.parse(localStorage.getItem('lucid-playground:example=token')).edits['src/Token.luc']), tokenDraft, 'the example lost its draft');
  await saving.click('[data-rename-project]');
  assert.equal(await saving.inputValue('#pg-project-name'), 'Token');
  await saving.fill('#pg-project-name', '  My   token ');
  await saving.press('#pg-project-name', 'Enter');
  await saving.waitForFunction(() => /&name=My%20token&edits=/.test(location.hash));
  assert.equal(await saving.locator('#pg-example option:checked').textContent(), 'My token');
  // The rename replaces the message of the save (step 17k).
  assert.equal(await saving.locator('[data-status]').textContent(), 'Renamed the project Token to My token.');
  await saving.reload();
  await saving.locator('[data-lucid][data-state="ok"]').waitFor();
  assert.deepEqual(await saving.evaluate(() => [window.__playground.project?.name, window.__playground.example.key]), ['My token', 'example=token'], 'a reload does not open the project');
  assert.equal(await textOf(saving), tokenDraft);
  const myToken = await saving.evaluate(() => window.__playground.project.id);
  await saving.selectOption('#pg-example', 'example=token');
  await saving.click('[data-save-project]');
  assert.equal(await saving.evaluate(() => window.__playground.project.name), 'Token');
  await saving.click('[data-rename-project]');
  await saving.fill('#pg-project-name', 'MY TOKEN');
  await saving.press('#pg-project-name', 'Enter');
  assert.equal(await saving.locator('[data-status]').textContent(), 'Another project of yours is named MY TOKEN.');
  assert.equal(await saving.locator('[data-status]').getAttribute('data-tone'), 'error');
  assert.equal(await saving.locator('#pg-project-error').textContent(), 'Another project of yours is named MY TOKEN.');
  await saving.press('#pg-project-name', 'Escape');
  assert.deepEqual(await saving.locator('#pg-example optgroup').first().evaluate(g => [...g.querySelectorAll('option')].map(o => o.textContent)), ['My token', 'Token']);
  await saving.click('[data-delete-project]');
  assert.deepEqual(await saving.evaluate(() => [window.__playground.project, window.__playground.example.key, window.__playground.origin]), [null, 'example=token', 'draft']);
  assert.match(await saving.locator('[data-status]').textContent(), /Deleted the project Token\.\s*Undo/);
  assert.deepEqual(await saving.locator('#pg-example optgroup').first().evaluate(g => [...g.querySelectorAll('option')].map(o => o.textContent)), ['My token']);
  await saving.click('[data-status] [data-undo]');
  assert.equal(await saving.evaluate(() => window.__playground.project?.name), 'Token', 'Undo does not bring the project back');
  assert.deepEqual(await saving.locator('#pg-example optgroup').first().evaluate(g => [...g.querySelectorAll('option')].map(o => o.textContent)), ['My token', 'Token']);
  // A storage full: said, the change in the page, then stored once there is room.
  await saving.selectOption('#pg-example', `project=${myToken}`);
  // Filled to the last character, in smaller and smaller pieces.
  const filled = await saving.evaluate(() => {
    let n = 0, refused = null;
    for (const size of [256 * 1024, 16 * 1024, 1024, 64, 1]) {
      try { for (;; n++) localStorage.setItem(`filler-${n}`, 'x'.repeat(size)); } catch (e) { refused = e.name; }
    }
    return [n, refused];
  });
  assert.equal(filled[1], 'QuotaExceededError', `the storage is not full: ${filled}`);
  await saving.locator('.pg-input').press('Control+End');
  await saving.keyboard.type('// more than fits');
  await saving.waitForFunction(() => window.__playground.unsaved);
  assert.equal(await saving.locator('[data-status] [data-unsaved]').textContent(), 'Not saved: the storage of this browser is full, and your changes are only in this page.');
  assert.equal(await saving.locator('[data-status]').getAttribute('data-tone'), 'warn');
  assert.ok((await textOf(saving)).endsWith('// more than fits'), 'the change is lost');
  assert.ok(!(await saving.evaluate(id => localStorage.getItem(`lucid-playground:project:${id}`), myToken)).includes('more than fits'));
  await saving.evaluate(n => { for (let i = 0; i < n; i++) localStorage.removeItem(`filler-${i}`); }, filled[0] + 1);
  await saving.keyboard.type('!');
  await saving.waitForFunction(() => !window.__playground.unsaved);
  assert.ok((await saving.evaluate(id => localStorage.getItem(`lucid-playground:project:${id}`), myToken)).includes('more than fits!'), 'the project is not stored once there is room');
  assert.equal(await saving.locator('[data-status] [data-unsaved]').count(), 0);
  // Its link in another browser: a new project, the same files and name; the same link, the same.
  await saving.waitForFunction(() => !window.__playground.linkPending);
  const sharedLink = await saving.evaluate(() => location.hash);
  const savedFiles = await projectOf(saving);
  const other = await fresh(sharedLink);
  assert.deepEqual(await projectOf(other), savedFiles, 'the link does not carry the project');
  assert.equal(await other.evaluate(() => window.__playground.project?.name), 'My token');
  assert.notEqual(await other.evaluate(() => window.__playground.project.id), myToken);
  await other.goto(`${playground}${sharedLink}`);
  await other.reload();
  await other.locator('[data-lucid][data-state="ok"]').waitFor();
  assert.deepEqual(await other.evaluate(() => Object.keys(localStorage).filter(k => k.startsWith('lucid-playground:project:')).length), 1, 'the same link opened another project');
  await other.context().close();
  await saving.context().close();

  // Convert in this project: a Clarity file of the project, as `lucidc import contract.clar --into
  // lucid.json --clarity-version 2` converts it from the same files.
  const here = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await here.route(HIRO, hiro);
  await here.goto(`${playground}#example=token`);
  await here.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  // A Clarity file in an empty project, by New file (step 17l: Clarity file… is gone).
  const withClarityFile = async (page, text) => {
    await page.selectOption('#pg-example', 'new=empty');
    await page.click('[data-new-file]');
    await page.fill('#pg-new-input', 'contract.clar');
    await rebuilt(page, () => page.press('#pg-new-input', 'Enter'));
    await rebuilt(page, () => page.locator('.pg-input').fill(text));
  };
  await withClarityFile(here, pasted);
  const beforeHere = await projectOf(here);
  const nativeHere = join(scratch, 'here-file');
  for (const [path, text] of Object.entries(beforeHere)) {
    mkdirSync(dirname(join(nativeHere, path)), { recursive: true });
    writeFileSync(join(nativeHere, path), text);
  }
  const intoFile = spawnSync(LUCIDC, ['import', 'contract.clar', '--into', 'lucid.json', '--clarity-version', '2'], { cwd: nativeHere, encoding: 'utf8' });
  assert.equal(intoFile.status, 0, intoFile.stderr);
  await here.click('[data-convert]');
  assert.equal(await here.inputValue('#pg-convert-version'), '2', 'the version that the first line says is not chosen');
  await here.click('[data-convert-here]');
  await here.waitForFunction(() => window.__playground.active === 'src/Contract.luc', null, { timeout: 60000 });
  assert.deepEqual(await projectOf(here), treeOf(nativeHere), 'the project is not what lucidc import --into writes');
  assert.match(await here.locator('[data-status]').textContent(), /^Converted contract\.clar: 7 definitions, interface not compared; 2 migrated(?: · \d+ lints? on the original)?Undo$/);
  // The Clarity pane on the contract converted (step 17k).
  assert.equal(await here.locator('[data-out-tabs] [aria-selected="true"]').textContent(), 'contract.clar');
  await here.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await here.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.deepEqual(await here.locator('[data-contract] option').allTextContents(), ['main', 'contract']);
  assert.equal(await callOn(here, 'contract', 'add', ['5']), 'ok(5)');
  await rebuilt(here, () => here.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(here), beforeHere, 'Undo does not give the project back');
  // A deployed dependency at its id: the feed refused while the oracle, deployed in epoch 3.0, calls
  // it; the oracle converted at its id, then the feed; each as `lucidc import --into` converts it.
  await here.selectOption('#pg-example', 'new=clarity');
  await here.fill('#pg-from-input', ORACLE);
  await rebuilt(here, () => here.click('[data-call-it]'));
  let conversions = 0;
  const atId = async (id, name, refusal) => {
    const files = await projectOf(here);
    const folder = join(scratch, `here-${++conversions}`);
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(folder, path)), { recursive: true });
      writeFileSync(join(folder, path), text);
    }
    const native = spawnSync(LUCIDC, ['import', id, '--api', `file://${node}`, '--into', 'lucid.json'], { cwd: folder, encoding: 'utf8' });
    await open(here, `deps/${id}.clar`);
    await here.click('[data-convert]');
    await here.click('[data-convert-here]');
    if (refusal) {
      assert.equal(native.status, 1);
      // On the message line, in place of what the fetch said (step 17k), the contracts by their
      // names, the whole in its title.
      await here.waitForFunction(() => /^Not converted/.test(document.querySelector('[data-status]').textContent), null, { timeout: 60000 });
      assert.equal(await here.locator('[data-status]').textContent(), refusal);
      assert.equal(await here.locator('[data-status] .pg-status__text').getAttribute('title'), `Not converted: ${native.stderr.replace(/^lucidc: error: /, '').trim()}.`.replace(/`/g, ''));
      assert.equal(await here.locator('[data-status]').getAttribute('data-tone'), 'error');
      assert.deepEqual(await projectOf(here), files, 'a refusal changed the project');
      return;
    }
    assert.equal(native.status, 0, native.stderr);
    await here.waitForFunction(p => window.__playground.active === p, `deps/${name}.luc`, { timeout: 60000 });
    const after = await projectOf(here);
    const expected = treeOf(folder);
    for (const [path, text] of Object.entries(expected)) expected[path] = text.replaceAll(`file://${node}`, 'https://api.hiro.so');
    assert.deepEqual(after, expected, `${id} is not converted as lucidc import --into converts it`);
    const short = id.slice(id.indexOf('.') + 1);
    assert.match(await here.locator('[data-status]').textContent(), new RegExp(`^Converted ${short}: \\d+ definitions, same interface(?: · \\d+ lints? on the original)?Undo$`));
    // The Clarity pane on the contract converted, by its name, its id in its title (step 17k), its
    // interface the original's, kept in the project (step 17m).
    const tab = here.locator('[data-out-tabs] [aria-selected="true"]');
    assert.deepEqual([await tab.textContent(), await tab.getAttribute('title')], [`${short}.clarsame interface`, id], 'the Clarity pane does not follow the conversion, or the interface is not said the same');
    assert.ok(after[`deps/${id}.json`] && !after[`deps/${id}.clar`], 'the interface of the original is not kept');
  };
  assert.match(await here.locator('[data-status]').textContent(), /^Fetched price-oracle/);
  await atId(FEED, 'PriceFeed', 'Not converted: price-oracle (epoch 3.0) uses price-feed: convert price-oracle first.');
  await atId(ORACLE, 'PriceOracle');
  await here.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await here.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.deepEqual(await here.locator('[data-contract] option').allTextContents(), ['main', 'price-oracle', 'price-feed']);
  assert.equal(await callOn(here, ORACLE, 'get-price'), 'ok(100)');
  assert.match(await here.locator('[data-log] > li .pg-log__by').first().textContent(), /^price-oracle, by deployer/);
  // The function chosen kept while the contract converted still has it (step 17k).
  await here.selectOption('[data-contract]', FEED);
  await here.selectOption('[data-fn]', 'set-price');
  await atId(FEED, 'PriceFeed');
  assert.ok(!(await projectOf(here))['lucid.json'].includes('"dependencies"'));
  await here.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await here.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.equal(await here.inputValue('[data-fn]'), 'set-price', 'the function chosen is lost by the conversion');
  assert.deepEqual(await here.locator('[data-contract] option').allTextContents(), ['main', 'price-oracle', 'price-feed']);
  // The oracle's mark, gone with a function added, back when it goes.
  await open(here, 'deps/PriceOracle.luc');
  const oracleHere = await textOf(here);
  await rebuilt(here, () => here.locator('.pg-input').fill(oracleHere.replace(/\n\}\n$/, '\n\n    readonly fn added(): uint {\n        return 1;\n    }\n}\n')));
  assert.equal(await here.locator('[data-out-tabs] [aria-selected="true"]').textContent(), 'price-oracle.clar', 'the interface is said the same after a function is added');
  await rebuilt(here, () => here.locator('.pg-input').fill(oracleHere));
  assert.equal(await here.locator('[data-out-tabs] [aria-selected="true"]').textContent(), 'price-oracle.clarsame interface');
  // The bar keeps its two lines with a message and a count of warnings, at 1440 and 1024; the
  // page, Problems shown, the height of the window.
  await here.click('[data-bottom="problems"]');
  for (const width of [1440, 1024]) {
    await here.setViewportSize({ width, height: width === 1440 ? 900 : 768 });
    const bar = await barOf(here);
    oneLine(bar, `a project converted at ${width}`);
    assert.equal(bar.height, exampleBar.height, `the bar at ${width} is not of the height of the first example's`);
    assert.equal(await here.evaluate(() => document.documentElement.scrollHeight), width === 1440 ? 900 : 768, `the page scrolls at ${width}`);
  }
  await here.setViewportSize({ width: 1440, height: 900 });
  await here.click('[data-bottom="run"]');
  assert.equal(await callOn(here, FEED, 'set-price', ['7']), 'ok(true)');
  assert.equal(await callOn(here, ORACLE, 'get-price'), 'ok(7)');
  // Its download, built by `lucidc build`, Clarinet deploying both at their ids.
  const [hereZip] = await Promise.all([here.waitForEvent('download'), here.click('[data-download]')]);
  assert.equal(hereZip.suggestedFilename(), 'price-oracle.zip');
  for (const [path, text] of unzip(readFileSync(await hereZip.path()))) {
    mkdirSync(dirname(join(scratch, 'here-zip', path)), { recursive: true });
    writeFileSync(join(scratch, 'here-zip', path), text);
  }
  const hereBuild = spawnSync(LUCIDC, ['build'], { cwd: join(scratch, 'here-zip', 'price-oracle'), encoding: 'utf8' });
  assert.equal(hereBuild.status, 0, hereBuild.stderr);
  await here.context().close();

  // Convert all to Lucid (step 17n), in a project that Call it from Lucid made: on the
  // heading Dependencies, its count, its name and its title, the heading of one height, its right
  // edge on the rows'; beside the select of the files at 390 pixels, in a row of its height.
  // Cancelled while it fetches, the project as it was meanwhile, the editor read-only, the focus
  // back on it; cancelled by a change of the project; then the oracle and the feed converted at
  // their ids as `lucidc import --into` converts the oracle then the feed, the focus on Undo, gone
  // once nothing is left to convert, validated, each tab saying same interface, called; undone;
  // refused, the project as it was; its count following a conversion by hand.
  const all = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await all.route(HIRO, hiro);
  await all.goto(`${playground}#example=token`);
  await all.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  await all.selectOption('#pg-example', 'new=clarity');
  await all.fill('#pg-from-input', ORACLE);
  await rebuilt(all, () => all.click('[data-call-it]'));
  const fetchedAll = await projectOf(all);
  const allButton = all.locator('[data-files] [data-convert-all]');
  assert.deepEqual([await allButton.innerText(), await allButton.getAttribute('aria-label'), await allButton.getAttribute('title')], ['Convert all 2', 'Convert all 2 dependencies to Lucid', 'Write each deployed dependency in Lucid at its id, as lucidc import --into does']);
  assert.equal(await all.locator('.pg-files__group h3').textContent(), 'Dependencies');
  const heading = () => all.evaluate(() => {
    const box = el => el.getBoundingClientRect();
    const group = document.querySelector('.pg-files__group'), button = group.querySelector('[data-convert-all]');
    return { height: box(group).height, right: button && box(button).right, rows: box(document.querySelector('[data-files] .pg-file')).right };
  });
  const atRest = await heading();
  assert.deepEqual([atRest.height, atRest.right], [28, atRest.rows], 'the heading Dependencies is not of its height, or its button not on the rows\' edge');
  await all.setViewportSize({ width: 390, height: 844 });
  const narrowAll = all.locator('.pg-filepick [data-convert-all]');
  assert.equal(await narrowAll.innerText(), 'Convert all 2 to Lucid');
  assert.equal((await narrowAll.boundingBox()).height, (await all.locator('#pg-file').boundingBox()).height, 'Convert all to Lucid is not of the height of the select');
  await all.setViewportSize({ width: 1440, height: 900 });
  assert.ok(await narrowAll.isHidden(), 'Convert all to Lucid twice at 1440 pixels');
  // What `lucidc import --into` writes, the oracle, then the feed.
  const folderAll = join(scratch, 'convert-all');
  for (const [path, text] of Object.entries(fetchedAll)) {
    mkdirSync(dirname(join(folderAll, path)), { recursive: true });
    writeFileSync(join(folderAll, path), text);
  }
  for (const id of [ORACLE, FEED]) {
    const into = spawnSync(LUCIDC, ['import', id, '--api', `file://${node}`, '--into', 'lucid.json'], { cwd: folderAll, encoding: 'utf8' });
    assert.equal(into.status, 0, into.stderr);
  }
  const convertedAll = Object.fromEntries(Object.entries(treeOf(folderAll)).map(([path, text]) => [path, text.replaceAll(`file://${node}`, 'https://api.hiro.so')]));
  // Cancelled while it fetches: reloaded, the page has no answer of Hiro's API.
  await all.waitForFunction(() => location.hash.startsWith('#project='));
  await all.reload();
  await all.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  const oracleAsked = /interface\/SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF\/price-oracle/;
  const linkAll = await all.evaluate(() => location.hash);
  let letGoAll = holding(oracleAsked);
  await allButton.click();
  await all.waitForFunction(() => /^Converting the dependencies: 1 of 2, fetching price-oracle…/.test(document.querySelector('[data-status]').textContent));
  await all.waitForTimeout(300);
  assert.equal(await all.evaluate(() => location.hash), linkAll, 'the link changes before the conversion is done');
  assert.deepEqual([await allButton.isDisabled(), await allButton.getAttribute('aria-busy'), await all.locator('.pg-input').getAttribute('readonly')], [true, 'true', ''], 'Convert all to Lucid not busy, or the editor not read-only, while it converts');
  assert.deepEqual(await projectOf(all), fetchedAll, 'the project changes before the conversion is done');
  assert.deepEqual(await heading(), atRest, 'the heading moves while it converts');
  await all.click('[data-status] [data-undo]');
  letGoAll();
  held = null;
  assert.equal(await all.locator('[data-status]').textContent(), 'Conversion cancelled: nothing changed.');
  assert.deepEqual(await projectOf(all), fetchedAll, 'a cancel changed the project');
  assert.ok(!await allButton.isDisabled() && await allButton.evaluate(b => b === document.activeElement), 'Convert all to Lucid not back, with the focus, after a cancel');
  // Cancelled by a change of the project, whose message stays.
  letGoAll = holding(oracleAsked);
  await allButton.click();
  await all.waitForFunction(() => /^Converting the dependencies/.test(document.querySelector('[data-status]').textContent));
  await open(all, 'src/Main.luc');
  await all.click('[data-delete-file]');
  letGoAll();
  held = null;
  assert.match(await all.locator('[data-status]').textContent(), /^Deleted src\/Main\.luc\.\s*Undo$/);
  await all.waitForTimeout(300);
  assert.ok(!(await projectOf(all))['deps/PriceOracle.luc'] && await all.evaluate(() => window.__playground.files.has('deps/SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.price-oracle.clar')), 'a conversion went on after the project changed');
  await rebuilt(all, () => all.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(all), fetchedAll);
  // Converted: by the keyboard, the oracle, then the feed; the oracle's source in the editor.
  await open(all, `deps/${ORACLE}.clar`);
  await allButton.focus();
  await all.keyboard.press('Enter');
  await all.waitForFunction(() => /^(Converted|Not converted)/.test(document.querySelector('[data-status]').textContent), null, { timeout: 60000 });
  assert.match(await all.locator('[data-status]').textContent(), /^Converted the 2 dependencies at their ids: 5 definitions, same interfaces(?: · \d+ lints? on the original)?Undo$/);
  assert.deepEqual(await projectOf(all), convertedAll, 'Convert all to Lucid does not write what lucidc import --into writes, the oracle then the feed');
  assert.equal(await all.evaluate(() => window.__playground.active), 'deps/PriceOracle.luc', 'the editor is not on the Lucid of the file it showed');
  assert.ok(await all.evaluate(() => document.activeElement.matches('[data-status] [data-undo]')), 'the focus is not on Undo');
  // Gone, the heading kept for the contracts at their ids, which the project calls without owning.
  assert.deepEqual([await all.locator('[data-convert-all]:visible').count(), await all.locator('.pg-files__group h3').textContent()], [0, 'Dependencies'], 'Convert all to Lucid stays with nothing to convert');
  assert.deepEqual(await all.locator('[aria-labelledby="pg-deps-title"] [data-path]').evaluateAll(rows => rows.map(r => r.dataset.path)), ['deps/PriceFeed.luc', 'deps/PriceOracle.luc']);
  const convertAllTook = await all.evaluate(() => window.__playground.timings.dependencies);
  await all.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await all.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.deepEqual(await all.locator('[data-out-tabs] .pg-tab').allTextContents(), ['main.clar', 'price-oracle.clarsame interface', 'price-feed.clarsame interface']);
  assert.equal(await callOn(all, ORACLE, 'get-price'), 'ok(100)');
  assert.equal(await callOn(all, FEED, 'set-price', ['8']), 'ok(true)');
  assert.equal(await callOn(all, ORACLE, 'get-price'), 'ok(8)');
  await rebuilt(all, () => all.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(all), fetchedAll, 'Undo does not give the project back');
  assert.equal(await allButton.innerText(), 'Convert all 2');
  // Refused, the project as it was: a project that does not compile.
  await open(all, 'src/Main.luc');
  await rebuilt(all, () => all.locator('.pg-input').fill('contract Main {\n'));
  const brokenAll = await projectOf(all);
  await allButton.click();
  await all.waitForFunction(() => /^(Converted|Not converted)/.test(document.querySelector('[data-status]').textContent), null, { timeout: 60000 });
  assert.match(await all.locator('[data-status]').textContent(), /^Not converted: price-oracle(?:, line \d+)?: .+\.$/);
  assert.equal(await all.locator('[data-status]').getAttribute('data-tone'), 'error');
  assert.deepEqual(await projectOf(all), brokenAll, 'a refusal changed the project');
  assert.ok(!await allButton.isDisabled(), 'Convert all to Lucid not back after a refusal');
  await rebuilt(all, () => all.locator('.pg-input').fill(fetchedAll['src/Main.luc']));
  // The oracle converted by hand, In this project: one left, the feed.
  await open(all, `deps/${ORACLE}.clar`);
  await all.click('[data-convert]');
  await all.click('[data-convert-here]');
  await all.waitForFunction(() => window.__playground.active === 'deps/PriceOracle.luc', null, { timeout: 60000 });
  assert.deepEqual([await allButton.innerText(), await allButton.getAttribute('aria-label')], ['Convert', 'Convert the dependency to Lucid']);
  // Make it mine (step 22f), once the feed is converted too: on the Lucid of a contract at an id
  // only, at once. The feed, which the oracle at its id names: a copy, the original kept for the
  // oracle; the oracle alone, its original gone; the feed then the oracle, whose copy calls the
  // feed's; each as `lucidc own` writes it from the same files, the editor on the copy, validated
  // and called by its name, undone byte for byte; a project that does not compile refused.
  await allButton.click();
  await all.waitForFunction(() => /^(Converted|Not converted)/.test(document.querySelector('[data-status]').textContent), null, { timeout: 60000 });
  const atIds = await projectOf(all);
  assert.ok(atIds['deps/PriceFeed.luc'] && atIds['deps/PriceOracle.luc'], JSON.stringify(Object.keys(atIds)));
  const ownButton = all.locator('[data-own]');
  for (const path of ['src/Main.luc', 'lucid.json']) {
    await open(all, path);
    assert.ok(await ownButton.isHidden(), `Make it mine on ${path}`);
  }
  // What `lucidc own` writes in a folder of the same files, run after run.
  const ownedBy = (name, ...runs) => {
    const folder = join(scratch, name);
    for (const [path, text] of Object.entries(atIds)) {
      mkdirSync(dirname(join(folder, path)), { recursive: true });
      writeFileSync(join(folder, path), text);
    }
    for (const ids of runs) {
      const run = spawnSync(LUCIDC, ['own', ...ids], { cwd: folder, encoding: 'utf8' });
      assert.equal(run.status, 0, run.stderr);
    }
    return treeOf(folder);
  };
  await open(all, 'deps/PriceFeed.luc');
  assert.deepEqual([await ownButton.innerText(), await ownButton.getAttribute('title')], ['Make it mine', 'Deploy a copy from your address under its name, as lucidc own does']);
  await rebuilt(all, () => ownButton.click());
  assert.equal(await all.locator('[data-status] .pg-status__text').textContent(), 'Made price-feed yours; the original stays at its id, named by price-oracle.');
  assert.deepEqual(await projectOf(all), ownedBy('own-feed', [FEED]), 'Make it mine does not write what lucidc own writes, the feed');
  assert.equal(await all.evaluate(() => window.__playground.active), 'src/PriceFeed.luc', 'the editor is not on the copy');
  // The copy and the original kept, each a tab of its own: the original's by its address.
  const feedTabs = (await all.locator('[data-out-tabs] .pg-tab').evaluateAll(tabs => tabs.map(t => t.firstChild.textContent))).filter(t => t.includes('price-feed.clar'));
  assert.ok(feedTabs.length === 2 && feedTabs.includes('price-feed.clar') && feedTabs.some(t => /^SP\w+….price-feed\.clar/.test(t)), `the tabs of the copy and of the original are not told apart: ${feedTabs}`);
  assert.ok(await all.evaluate(() => document.activeElement.matches('[data-status] [data-undo]')), 'the focus is not on Undo');
  await rebuilt(all, () => all.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(all), atIds, 'Undo does not give the project back');
  // The oracle alone: the feed stays at its id; the line of the copy that names it counted on the
  // message line, the note at its line in the editor and in Problems, of the lowest severity,
  // gone with Undo.
  await open(all, 'deps/PriceOracle.luc');
  await rebuilt(all, () => ownButton.click());
  assert.equal(await all.locator('[data-status] .pg-status__text').textContent(), "Made price-oracle yours; 1 line still names its original's deployer: Problems lists it.");
  const oracleMine = await projectOf(all);
  assert.deepEqual(oracleMine, ownedBy('own-oracle', [ORACLE]), 'Make it mine does not write what lucidc own writes, the oracle');
  assert.equal(await all.evaluate(() => window.__playground.active), 'src/PriceOracle.luc', 'the editor is not on the copy');
  const feedAt = lineOf(oracleMine['src/PriceOracle.luc'], `'${FEED}`);
  const noteOf = at => ({ file: 'src/PriceOracle.luc', severity: 'info', rule: 'own', origin: 'own', message: `${FEED}, ${CONTRACT_NOTE}`, at, line: oracleMine['src/PriceOracle.luc'].split('\n')[feedAt - 1].trim() });
  const notesListed = async page => (await problemsListed(page)).filter(p => p.severity === 'info');
  assert.deepEqual(await notesListed(all), [noteOf(`${feedAt}:${columnOf(oracleMine['src/PriceOracle.luc'], `'${FEED}`)}`)]);
  assert.equal((await all.locator('.pg-layer .pg-mark--info').allTextContents()).join(''), `'${FEED}`, 'the note is not marked at the feed');
  assert.equal(await all.locator('[data-problems] .pg-prule--info .pg-prule__name').first().textContent(), 'Make it mine');
  assert.equal(await all.locator('[data-problems-count]').getAttribute('data-severity'), 'info');
  // The message whole at 1,280 pixels.
  await all.setViewportSize({ width: 1280, height: 900 });
  assert.ok(await all.locator('[data-status] .pg-status__text').evaluate(t => t.scrollWidth <= t.clientWidth), 'the message is cut at 1,280 pixels');
  await all.setViewportSize({ width: 1440, height: 900 });
  await rebuilt(all, () => all.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(all), atIds, 'Undo does not give the project back');
  assert.deepEqual([await notesListed(all), await all.locator('.pg-layer .pg-mark--info').count()], [[], 0], 'Undo leaves the notes');
  const atIdsLink = await all.evaluate(() => location.hash);
  // The feed, then the oracle: its copy calls the feed's.
  await open(all, 'deps/PriceFeed.luc');
  await rebuilt(all, () => ownButton.click());
  const feedMine = await projectOf(all);
  await open(all, 'deps/PriceOracle.luc');
  await rebuilt(all, () => ownButton.click());
  assert.equal(await all.locator('[data-status] .pg-status__text').textContent(), 'Made price-oracle yours.');
  assert.deepEqual(await projectOf(all), ownedBy('own-both', [FEED], [ORACLE]), 'Make it mine does not write what lucidc own writes, the feed then the oracle');
  assert.ok((await projectOf(all))['src/PriceOracle.luc'].includes('.price-feed.'), 'the copy of the oracle does not call the feed\'s');
  assert.deepEqual(Object.keys(await projectOf(all)).filter(p => p.endsWith('.luc') && p.startsWith('deps/')), [], 'an original stays that nothing names');
  await all.locator('[data-clarinet][data-state="ok"]').waitFor({ timeout: 120000 });
  await all.locator('[data-call]').waitFor({ timeout: 120000 });
  assert.equal(await callOn(all, 'price-feed', 'set-price', ['9']), 'ok(true)');
  assert.equal(await callOn(all, 'price-oracle', 'get-price'), 'ok(9)');
  await rebuilt(all, () => all.click('[data-status] [data-undo]'));
  assert.deepEqual(await projectOf(all), feedMine, 'Undo does not give the project back');
  // Refused: a project that does not compile.
  await open(all, 'src/Main.luc');
  await rebuilt(all, () => all.locator('.pg-input').fill('contract Main {\n'));
  const brokenOwn = await projectOf(all);
  await open(all, 'deps/PriceOracle.luc');
  await ownButton.click();
  assert.equal(await all.locator('[data-status] .pg-status__text').textContent(), 'Not made yours: the project does not compile: fix the errors that Problems lists first.');
  assert.equal(await all.locator('[data-status]').getAttribute('data-tone'), 'error');
  assert.deepEqual(await projectOf(all), brokenOwn, 'a refusal changed the project');
  await all.context().close();
  // The notes of Make it mine (step 22f), in the project at the ids opened by its link: selected
  // from Problems; the message within a phone's width; a line added above the note moves it, an
  // edit of its line removes it.
  const noted = await fresh(atIdsLink);
  assert.deepEqual(await projectOf(noted), atIds, 'the link does not open the project at the ids');
  await open(noted, 'deps/PriceOracle.luc');
  await rebuilt(noted, () => noted.click('[data-own]'));
  assert.deepEqual(await projectOf(noted), oracleMine);
  const feedColumn = columnOf(oracleMine['src/PriceOracle.luc'], `'${FEED}`);
  await noted.click('[data-bottom="problems"]');
  await placeOf(noted, 'src/PriceOracle.luc', `${feedAt}:${feedColumn}`).click();
  assert.equal(await noted.locator('.pg-input').evaluate(t => t.value.slice(t.selectionStart, t.selectionEnd)), `'${FEED}`, 'the note is not selected from Problems');
  await noted.setViewportSize({ width: 390, height: 844 });
  assert.ok(await noted.locator('[data-status]').evaluate(s => s.getBoundingClientRect().right <= 390 && document.documentElement.scrollWidth <= 390), 'the message is wider than a phone');
  await noted.setViewportSize({ width: 1440, height: 900 });
  await open(noted, 'src/PriceOracle.luc');
  await rebuilt(noted, () => noted.locator('.pg-input').fill(`// Mine.\n${oracleMine['src/PriceOracle.luc']}`));
  assert.deepEqual(await notesListed(noted), [{ ...noteOf(`${feedAt + 1}:${feedColumn}`) }]);
  const lines = `// Mine.\n${oracleMine['src/PriceOracle.luc']}`.split('\n');
  lines[feedAt] += ' // still the feed';
  await rebuilt(noted, () => noted.locator('.pg-input').fill(lines.join('\n')));
  assert.deepEqual([await notesListed(noted), await noted.locator('.pg-layer .pg-mark--info').count()], [[], 0], 'an edit of its line leaves the note');
  await noted.context().close();

  // 21. The life of a project across visits (step 17k). Each kind of project, made once, then
  // opened again in each way that a visitor comes back to it: by the select, after another project,
  // reloaded, by its link, through the history (a link typed, a page left), by a link of an id that
  // this browser does not know, in another browser, with a storage full, and in two tabs. Each
  // opens as it was: the same project and files, the file in the editor, its link, no form, the
  // message line at rest, the select on it, the Clarity pane on the same contract. Elsewhere, its
  // link opens a project of the same name and files, a draft's included, and a link too long for
  // the files says so; in two tabs, an edit in one is shown in the other, and neither writes over
  // the other. A project that Convert it to Lucid made from an id (step 17l), by its link
  // `#convert=…`, elsewhere converted again, its project the same, under the contract's name. A
  // project deleted: Undo; deleted in another tab, left there with Undo; gone after a reload, and
  // its link a new project. Hiro's API, routed as in section 15, is asked nothing once the projects
  // are made but by such a link elsewhere; Clarinet's check is left out, which no cell needs.
  const matrixStarted = Date.now();
  const lifeContext = async () => {
    const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    await context.route('**/clarinet_bg*.wasm', route => route.abort());
    await context.route(HIRO, hiro);
    return context;
  };
  const life = await lifeContext();
  const home = watch(await life.newPage());
  // What a visitor sees of a project: which one, its files, the file in the editor, its link, a
  // form open or the view of New project (step 17m), the message line, the select, and the tab of
  // the Clarity pane.
  const seen = page => page.evaluate(() => {
    const s = window.__playground, q = sel => document.querySelector(sel);
    return {
      id: s.project?.id ?? null, project: s.project?.name ?? null, example: s.example.key, origin: s.origin, active: s.active,
      files: Object.fromEntries([...s.files].map(([path, f]) => [path, f.text]).sort()),
      hash: location.hash.replace(/^#project=[a-z0-9]+/, '#project=ID'),
      select: q('#pg-example option:checked')?.textContent ?? null,
      forms: ['[data-new]', '[data-rename]', '[data-convert-form]', '[data-project-form]', '[data-start]'].filter(f => !q(f).hidden).length,
      status: q('[data-status]').textContent, tab: q('[data-out-tabs] [aria-selected="true"]')?.textContent ?? null,
    };
  });
  // The page once it has opened what it was asked: built, its link written.
  const reopened = async (page, action) => {
    const generation = await page.evaluate(() => { window.__mark = true; return window.__playground?.generation ?? -1; });
    await action();
    await page.waitForFunction(g => { const s = window.__playground; return s?.ready && (!window.__mark || s.generation > g) && s.link; }, generation, { timeout: 30000 });
  };
  const choose = (page, value) => reopened(page, () => page.selectOption('#pg-example', value));
  // A comment typed at the end of `path`, or of the file in the editor.
  const typeIn = async (page, text, path = null) => {
    await page.bringToFront();
    if (path && await page.evaluate(() => window.__playground.active) !== path) await open(page, path);
    const active = await page.evaluate(() => window.__playground.active);
    await page.locator('.pg-input').focus();
    await page.keyboard.press('Control+End');
    await page.keyboard.type(`\n${active.endsWith('.clar') ? ';;' : '//'} ${text}\n`);
  };
  const fetchInto = async id => {
    await home.selectOption('#pg-example', 'new=clarity');
    await home.fill('#pg-from-input', id);
    await reopened(home, () => home.click('[data-call-it]'));
  };
  const convertedTo = path => home.waitForFunction(p => window.__playground.active === p, path, { timeout: 60000 });
  const AT_REST = { project: 'Your project, saved in this browser', draft: 'Your draft, saved in this browser', example: '' };
  // The kinds of project: how each is made, and the file that an edit goes to when the one in the
  // editor is read-only.
  let clarityOption;
  // Convert it to Lucid (step 17l): by its id, its dependency converted or not, whose links convert
  // it again elsewhere (`convert`); from Clarity pasted.
  const convertById = async () => {
    await home.selectOption('#pg-example', 'new=clarity');
    await home.fill('#pg-from-input', ORACLE);
    await reopened(home, () => home.click('[data-convert-it]'));
  };
  const kinds = [
    { name: 'an example', make: () => choose(home, 'template=nft') },
    { name: 'a draft', make: async () => { await choose(home, 'example=asset-reader'); await typeIn(home, 'my draft'); } },
    { name: 'an example saved as a project', make: () => reopened(home, () => home.click('[data-save-project]')) },
    { name: 'an empty project', make: () => choose(home, 'new=empty') },
    { name: 'a project from a deployed contract', make: () => fetchInto(ORACLE), edit: 'src/Main.luc' },
    { name: 'the same, converted in it', make: async () => { await fetchInto(ORACLE); await home.click('[data-convert]'); await home.click('[data-convert-here]'); await convertedTo('deps/PriceOracle.luc'); } },
    { name: 'the same, all converted', make: async () => { await fetchInto(ORACLE); await reopened(home, () => home.click('[data-files] [data-convert-all]')); } },
    { name: 'a contract converted by its id', convert: 'price-oracle', make: convertById },
    { name: 'the same, its dependency converted', convert: 'price-oracle', make: async () => { await convertById(); await reopened(home, () => home.click('[data-files] [data-convert-all]')); } },
    { name: 'a contract converted from Clarity', make: async () => { await home.selectOption('#pg-example', 'new=clarity'); await home.fill('#pg-from-input', pasted); await reopened(home, () => home.click('[data-convert-it]')); } },
    { name: 'a project with a Clarity file', make: async () => { await withClarityFile(home, pasted); clarityOption = await home.inputValue('#pg-example'); } },
    { name: 'the same, converted in it', make: async () => { await withClarityFile(home, pasted); await home.click('[data-convert]'); await home.click('[data-convert-here]'); await convertedTo('src/Contract.luc'); } },
    { name: 'a project converted to a new one', make: async () => { await choose(home, clarityOption); await home.click('[data-convert]'); await reopened(home, () => home.click('[data-convert-new]')); } },
    { name: 'a project with a dependency added', make: async () => { await choose(home, 'new=empty'); await home.click('[data-add-dependency]'); await home.fill('#pg-new-input', FEED); await rebuilt(home, () => home.press('#pg-new-input', 'Enter')); }, edit: 'src/Main.luc' },
    { name: 'a renamed project', make: async () => { await choose(home, 'new=empty'); await home.click('[data-rename-project]'); await home.fill('#pg-project-name', 'Vault'); await home.press('#pg-project-name', 'Enter'); } },
    { name: 'a project whose link is too long', make: async () => { await choose(home, 'new=empty'); await home.locator('.pg-input').fill(`contract Main {\n    // ${noise}\n}\n`); await home.waitForFunction(() => window.__playground.link?.fits === false); } },
  ];
  await reopened(home, () => home.goto(`${playground}#template=dao`));
  for (const kind of kinds) {
    await kind.make();
    // The link of the last change written.
    await home.waitForFunction(() => !window.__playground.linkPending);
    const now = await seen(home);
    kind.url = await home.evaluate(() => location.href);
    kind.option = await home.inputValue('#pg-example');
    kind.label = await home.evaluate(() => window.__playground.example.label);
    kind.tooLong = await home.evaluate(() => window.__playground.link.fits === false);
    // At rest, once what made it is said: the project or the draft kept; a link too long is said
    // only when it is asked for (step 17l, D3).
    kind.expected = { ...now, status: AT_REST[now.origin] };
    if (kind.tooLong) assert.equal(now.status, AT_REST.project, 'a link too long is said at rest');
    if (kind.convert) assert.match(now.hash, /^#convert=/, `${kind.name}: its link is not that of its conversion`);
    assert.equal(now.forms, 0, `${kind.name}: a form stays open`);
    // In another browser: a project of the same name and files, a draft's as a project; a project
    // whose files its link does not hold, the first example, said.
    const { id, ...elsewhere } = kind.expected;
    const name = now.project ?? (now.origin === 'draft' ? kind.label : null);
    kind.elsewhere = kind.tooLong
      ? { project: null, example: 'example=token', origin: 'example', select: 'Token', hash: '#example=token', forms: 0, status: `The project of this link, ${name}, is not in this browser, and its link holds no files.` }
      : now.origin === 'draft'
        ? { ...elsewhere, project: name, origin: 'project', select: name, status: AT_REST.project, hash: now.hash.replace(/^#([^&]+)/, `#project=ID&$1&name=${encodeURIComponent(name)}`) }
        // Converted again elsewhere, under the contract's name, which says what it did; nothing of
        // the reader's to undo there (17m).
        : kind.convert ? { ...elsewhere, project: kind.convert, select: kind.convert, status: now.status.replace(/^(Converted [^:]+:.*?)(?: · \d+ lints? on the original)?(Undo)?$/, '$1') }
          : elsewhere;
  }
  const fetched = toHiro.length;
  const cells = new Map(kinds.map(k => [k, []]));
  const check = async (page, kind, way, expected = kind.expected) => {
    // A conversion again, elsewhere, is done once its project is as expected.
    if (kind.convert) await page.waitForFunction(([e, h]) => JSON.stringify(Object.fromEntries([...window.__playground.files].map(([path, f]) => [path, f.text]).sort())) === e && /^(Converted|Not saved|Your)/.test(document.querySelector('[data-status]').textContent) && location.hash === h, [JSON.stringify(expected.files), expected.hash], { timeout: 60000 }).catch(() => {});
    const got = await seen(page);
    assert.deepEqual(Object.fromEntries(Object.keys(expected).map(key => [key, got[key]])), expected, `${kind.name}, ${way}: not as it was`);
    cells.get(kind).push(way);
  };
  // A storage full, in a browser of its own: the project of a link shown, not stored, said.
  const fullContext = await lifeContext();
  const full = watch(await fullContext.newPage());
  await reopened(full, () => full.goto(`${playground}#example=fallback`));
  await full.evaluate(() => {
    for (const size of [256 * 1024, 16 * 1024, 1024, 64, 1]) {
      try { for (let n = 0; ; n++) localStorage.setItem(`filler-${size}-${n}`, 'x'.repeat(size)); } catch { /* full */ }
    }
  });
  const returns = {
    'the select': async kind => {
      await home.goto('about:blank');
      await reopened(home, () => home.goto(`${playground}#template=dao`));
      await choose(home, kind.option);
      await check(home, kind, 'the select');
    },
    'after another project': async kind => {
      await choose(home, 'template=dao');
      await choose(home, kind.option);
      await check(home, kind, 'after another project');
    },
    reloaded: async kind => {
      await reopened(home, () => home.reload());
      await check(home, kind, 'reloaded');
    },
    'its link': async kind => {
      await home.goto('about:blank');
      await reopened(home, () => home.goto(kind.url));
      await check(home, kind, 'its link');
    },
    'the history': async kind => {
      // A link typed, then Back; the page left for another, then Back.
      await reopened(home, () => home.goto(`${playground}#template=dao`));
      await reopened(home, () => home.goBack());
      await check(home, kind, 'Back from a link typed');
      await home.goto(`${origin}${BASE}docs/`);
      await home.goBack();
      await home.waitForFunction(() => window.__playground?.ready && window.__playground.link, null, { timeout: 30000 });
      await check(home, kind, 'Back from another page');
    },
    'an unknown id': async kind => {
      if (!kind.expected.id) return;
      // The project of this browser that holds the same name and files, or the link said.
      await home.goto('about:blank');
      await reopened(home, () => home.goto(kind.url.replace(kind.expected.id, 'zz0unknown')));
      await check(home, kind, 'an unknown id', kind.tooLong ? kind.elsewhere : kind.expected);
    },
    'another browser': async kind => {
      const context = await lifeContext();
      const page = watch(await context.newPage());
      await reopened(page, () => page.goto(kind.url));
      await check(page, kind, 'another browser', kind.elsewhere);
      await context.close();
    },
    'a storage full': async kind => {
      await full.goto('about:blank');
      await reopened(full, () => full.goto(kind.url));
      const unsaved = kind.elsewhere.origin === 'project' ? 'Not saved: the storage of this browser is full, and your changes are only in this page.' : kind.elsewhere.status;
      await check(full, kind, 'a storage full', { ...kind.elsewhere, status: unsaved });
    },
    'two tabs': async kind => {
      await home.goto('about:blank');
      await reopened(home, () => home.goto(kind.url));
      const other = watch(await life.newPage());
      await reopened(other, () => other.goto(kind.url));
      await check(other, kind, 'two tabs');
      const has = (page, text) => page.waitForFunction(t => [...window.__playground.files.values()].some(f => f.text.includes(t)), text, { timeout: 30000 });
      await typeIn(home, 'from the first tab', kind.edit);
      await has(other, 'from the first tab');
      const told = kind.expected.project ? `The project ${kind.expected.project} changed in another tab.` : `Your draft of ${kind.label} changed in another tab.`;
      assert.equal(await other.locator('[data-status]').textContent(), told, `${kind.name}: the other tab does not say that it changed`);
      await typeIn(other, 'from the second tab', kind.edit);
      await has(home, 'from the second tab');
      const both = await home.evaluate(() => {
        const s = window.__playground;
        return localStorage.getItem(s.project ? `lucid-playground:project:${s.project.id}` : `lucid-playground:${s.example.key}`);
      });
      assert.ok(both.includes('from the first tab') && both.includes('from the second tab'), `${kind.name}: a tab wrote over the other`);
      assert.deepEqual((await seen(home)).files, (await seen(other)).files, `${kind.name}: the two tabs differ`);
      await other.close();
      cells.get(kind).push('two tabs, edited in each');
    },
  };
  for (const kind of kinds) for (const way of Object.values(returns)) await way(kind);
  // A change reloaded at once, before the link follows it (250 ms): the draft, newer than its link,
  // not a project of the link.
  await choose(home, 'example=asset-reader');
  const projectsBefore = await storedProjects(home);
  await typeIn(home, 'reloaded at once');
  await reopened(home, () => home.reload());
  assert.deepEqual(await home.evaluate(() => [window.__playground.origin, window.__playground.project]), ['draft', null], 'a draft reloaded at once opens as a project');
  assert.ok((await textOf(home)).includes('reloaded at once'), 'a change reloaded at once is lost');
  assert.equal(await storedProjects(home), projectsBefore, 'a draft reloaded at once makes a project');
  cells.get(kinds[1]).push('reloaded at once');
  // A tab that takes another tab's change keeps its caret in a file whose text is the same (step
  // 17l, D6).
  await choose(home, 'template=nft');
  await typeIn(home, 'a caret kept', 'src/Collectible.luc');
  await home.waitForFunction(() => !window.__playground.linkPending);
  const caretTab = watch(await life.newPage());
  await reopened(caretTab, async () => caretTab.goto(await home.evaluate(() => location.href)));
  await caretTab.evaluate(() => document.querySelector('.pg-input').setSelectionRange(12, 15));
  await typeIn(home, 'another file', 'src/types/Sale.luc');
  await caretTab.waitForFunction(() => [...window.__playground.files.values()].some(f => f.text.includes('another file')), null, { timeout: 30000 });
  assert.deepEqual(await caretTab.evaluate(() => { const t = document.querySelector('.pg-input'); return [window.__playground.active, t.selectionStart, t.selectionEnd]; }), ['src/Collectible.luc', 12, 15], 'the caret moves in a file that the other tab did not change');
  await caretTab.close();
  // A storage full is said of the project that could not be stored, not of the next one (step 17k).
  await choose(full, 'template=nft');
  assert.equal(await full.locator('[data-status]').textContent(), '', 'the message of a storage full stays on an example');
  await fullContext.close();
  // A project deleted: Undo gives it back. Deleted in another tab: that one leaves it, its select
  // without it, with Undo, which gives it back to both. Deleted, then reloaded: no Undo, the select
  // without it, and its link, which holds it, a new project of the same name and files.
  await choose(home, 'new=empty');
  await typeIn(home, 'to delete');
  await home.waitForFunction(() => !window.__playground.linkPending);
  const doomed = { name: 'a deleted project', ...(await seen(home)), url: await home.evaluate(() => location.href) };
  doomed.expected = { ...doomed, status: AT_REST.project };
  delete doomed.expected.name; delete doomed.expected.url;
  const named = page => page.locator('#pg-example optgroup').first().evaluate(g => g.label === 'Your projects' ? [...g.querySelectorAll('option')].map(o => o.textContent) : []);
  cells.set(doomed, []);
  await reopened(home, () => home.click('[data-delete-project]'));
  assert.match(await home.locator('[data-status]').textContent(), new RegExp(`^Deleted the project ${doomed.project}\\.\\s*Undo$`));
  assert.ok(!(await named(home)).includes(doomed.project));
  await reopened(home, () => home.click('[data-status] [data-undo]'));
  await check(home, doomed, 'Undo');
  const second = watch(await life.newPage());
  await reopened(second, () => second.goto(doomed.url));
  await reopened(second, () => home.click('[data-delete-project]'));
  assert.equal(await second.locator('[data-status]').textContent(), `The project ${doomed.project} was deleted in another tab.Undo`);
  assert.equal(await second.locator('[data-status]').getAttribute('data-tone'), 'warn');
  assert.ok(!(await named(second)).includes(doomed.project), 'the other tab still lists the project deleted');
  cells.get(doomed).push('deleted in another tab');
  await reopened(second, () => second.click('[data-status] [data-undo]'));
  await check(second, doomed, 'its Undo in the other tab');
  await home.waitForFunction(p => [...document.querySelectorAll('#pg-example option')].some(o => o.textContent === p), doomed.project);
  await second.close();
  await choose(home, `project=${doomed.id}`);
  await reopened(home, () => home.click('[data-delete-project]'));
  await reopened(home, () => home.reload());
  assert.equal(await home.locator('[data-status] [data-undo]').count(), 0, 'Undo after a reload');
  assert.ok(!(await named(home)).includes(doomed.project), 'a project deleted is listed after a reload');
  cells.get(doomed).push('reloaded');
  await home.goto('about:blank');
  await reopened(home, () => home.goto(doomed.url));
  const { id: doomedId, ...recreated } = doomed.expected;
  await check(home, doomed, 'its link', recreated);
  assert.notEqual(await home.evaluate(() => window.__playground.project.id), doomedId);
  // Only a conversion by its link in another browser asks Hiro's API, for the oracle and its feed.
  assert.equal(toHiro.length, fetched + kinds.filter(k => k.convert).length * 2 * 4, 'opening a project asks Hiro\'s API');
  await life.close();
  const matrixTook = Date.now() - matrixStarted;
  const cellCount = [...cells.values()].reduce((n, done) => n + done.length, 0);

  // 21. Hover and completion (v0.21, step 21c), from the compiler's last build. The pointer still
  // over a function shows its signature and its errors with their values, over an error constant
  // its value and the function that returns it, in a tooltip that the editor is described by; off
  // the name, it goes. Ctrl+K, Ctrl+I shows it at the caret, said to a screen reader, and Esc hides
  // it; Ctrl+K opens the site's search from outside the editor, and Ctrl+K twice from it. A doc
  // comment's Markdown is text: an `<img>` is not an element, a link to `javascript:` not a link.
  const ide = watch(await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage());
  await ide.goto(`${playground}#example=token`);
  await ide.locator('[data-lucid][data-state="ok"]').waitFor({ timeout: 30000 });
  // The point of the `nth` occurrence of `needle`, `shift` characters in, from the metrics of the
  // editor, its line brought into view.
  const pointAt = (page, needle, shift = 1, nth = 0) => page.evaluate(([needle, shift, nth]) => {
    const input = document.querySelector('.pg-input'), scroller = document.querySelector('.pg-source .pg-scroll');
    let at = -1;
    for (let i = 0; i <= nth; i++) at = input.value.indexOf(needle, at + 1);
    at += shift;
    const style = getComputedStyle(input), line = parseFloat(style.lineHeight), char = document.querySelector('.pg-probe').getBoundingClientRect().width / 64;
    const before = input.value.slice(0, at), row = before.split('\n').length - 1, col = before.length - before.lastIndexOf('\n') - 1;
    const y = parseFloat(style.paddingTop) + row * line;
    if (y < scroller.scrollTop || y + line > scroller.scrollTop + scroller.clientHeight) scroller.scrollTop = y - scroller.clientHeight / 2;
    const r = input.getBoundingClientRect();
    return { x: r.left + parseFloat(style.paddingLeft) + (col + 0.5) * char, y: r.top + parseFloat(style.paddingTop) + (row + 0.5) * line, at };
  }, [needle, shift, nth]);
  // The text of the hover shown, as it reads, the name of a link in one piece; null when there is none.
  const hoverShown = page => page.evaluate(() => { const b = document.querySelector('[data-hover]'); return b.matches(':popover-open') ? b.innerText.replace(/\n, opens in a new tab/g, ', opens in a new tab') : null; });
  const pause = async (page, needle, shift) => {
    await page.mouse.move(2, 2);
    await page.waitForFunction(() => !document.querySelector('[data-hover]').matches(':popover-open'));
    const p = await pointAt(page, needle, shift);
    await page.mouse.move(p.x, p.y);
    await page.waitForFunction(() => document.querySelector('[data-hover]').matches(':popover-open'));
    return hoverShown(page);
  };
  assert.equal(await hoverShown(ide), null);
  assert.equal(await pause(ide, 'fn mint', 4), 'public fn mint(to: principal, amount: uint): Result<bool, uint>\n\nErrors:\n\nOWNER_ONLY, (err u100)\nZERO_AMOUNT, (err u101)');
  assert.equal(await ide.locator('[data-hover]').getAttribute('role'), 'tooltip');
  assert.equal(await ide.locator('.pg-input').getAttribute('aria-describedby'), 'pg-editor-hint pg-hover');
  assert.equal(await ide.locator('[data-hover] .pg-hover__code [style]').count() > 3, true, 'the signature is not coloured');
  const mintAt = await pointAt(ide, 'fn mint', 4);
  await ide.mouse.move(mintAt.x, mintAt.y + 160);
  await ide.waitForFunction(() => !document.querySelector('[data-hover]').matches(':popover-open'));
  assert.equal(await ide.locator('.pg-input').getAttribute('aria-describedby'), 'pg-editor-hint');
  assert.equal(await pause(ide, 'OWNER_ONLY);', 2), 'const OWNER_ONLY: Result<_, uint>\n\n(err u100), returned by mint.');
  // The standard library, its link to the site's page in a new tab.
  assert.match(await pause(ide, 'balance_of', 2), /^asset\.balance_of\(who\)\n\nClarity: ft-get-balance, since Clarity 1/);
  assert.deepEqual(await ide.locator('[data-hover] a').evaluateAll(as => as.map(a => [a.getAttribute('href'), a.target, a.rel, a.textContent])), [['../docs/stdlib/', '_blank', 'noopener', 'Standard library, opens in a new tab']]);
  await ide.mouse.move(2, 2);
  await ide.waitForFunction(() => !document.querySelector('[data-hover]').matches(':popover-open'));
  // The keyboard, at the caret.
  const caretOn = (page, needle, shift) => page.evaluate(([needle, shift]) => { const i = document.querySelector('.pg-input'); i.focus(); const at = i.value.indexOf(needle) + shift; i.setSelectionRange(at, at); }, [needle, shift]);
  await caretOn(ide, 'fn count', 4);
  await ide.keyboard.press('Control+k');
  assert.equal(await ide.locator('[data-hint]').textContent(), 'Ctrl+K: then Ctrl+I describes what is at the caret, Ctrl+K searches');
  await ide.keyboard.press('Control+i');
  assert.equal(await hoverShown(ide), 'readonly fn count(who: principal): uint');
  assert.equal(await ide.locator('[data-editor-said]').textContent(), 'readonly fn count(who: principal): uint');
  assert.equal(await ide.locator('[data-hint]').textContent(), 'Tab indents; Ctrl+Space completes; Esc, then Tab, leaves the editor');
  assert.equal(await ide.evaluate(() => document.querySelector('dialog.lx-search').open), false, 'Ctrl+K in the editor opened the search');
  await ide.keyboard.press('Escape');
  assert.equal(await hoverShown(ide), null, 'Esc does not hide the hover');
  await ide.keyboard.press('Control+k');
  await ide.keyboard.press('Control+k');
  await ide.waitForFunction(() => document.querySelector('dialog.lx-search').open);
  await ide.keyboard.press('Escape');
  await ide.locator('[data-format]').focus();
  await ide.keyboard.press('Control+k');
  await ide.waitForFunction(() => document.querySelector('dialog.lx-search').open);
  await ide.keyboard.press('Escape');
  await ide.waitForFunction(() => !document.querySelector('dialog.lx-search').open);
  // A doc comment written as HTML, bold, and a link that is not one: text, bold, and text.
  const hostile = (await textOf(ide)).replace('    readonly fn count(', '    /// <img src=x onerror="window.__pwned=1"> **Counted** [run](javascript:alert(1)) [docs](https://github.com/bertho-zero/lucid/blob/main/docs/storage.md#maps)\n    readonly fn count(');
  await rebuilt(ide, () => ide.locator('.pg-input').fill(hostile));
  await caretOn(ide, 'fn count', 4);
  await ide.keyboard.press('Control+k');
  await ide.keyboard.press('Control+i');
  assert.equal(await hoverShown(ide), 'readonly fn count(who: principal): uint\n\n<img src=x onerror="window.__pwned=1"> Counted run docs, opens in a new tab');
  assert.deepEqual(await ide.locator('[data-hover]').evaluate(b => [b.querySelectorAll('img').length, b.querySelector('strong')?.textContent, [...b.querySelectorAll('a')].map(a => a.getAttribute('href'))]), [0, 'Counted', ['../docs/storage/#maps']]);
  assert.equal(await ide.evaluate(() => window.__pwned), undefined);
  await ide.keyboard.press('Escape');

  // The problems at a place, first (step 21e), as Problems shows them: over a warning's squiggle,
  // its icon, its name, its message with its code and `?`, which opens its section of Warnings in
  // a new tab, with no mark after it; a rule, then what the name is. Over an error on a literal,
  // which has no hover, the problems there alone, the error first, by its stage. At the caret by
  // Ctrl+K, Ctrl+I, the same, said to a screen reader; within the window at 390 pixels.
  const unflawed = await textOf(ide);
  const flawed = unflawed.replace('        return mints[who] ?? 0;', '        let unused_x = 1;\n        return mints[who] ?? 0;')
    .replace('        return token.balance_of(who);', '        let wrong = some(1 + true)!;\n        return token.balance_of(who);');
  await rebuilt(ide, () => ide.locator('.pg-input').fill(flawed));
  // The parts of the hover, the problems each as its severity, its icon, its text, its code and its
  // `?`: href, target, rel, name, text and the mark after it.
  const hoverParts = page => page.locator('[data-hover]').evaluate(b => [...b.children].map(part => (part.matches('.pg-hover__problems')
    ? [...part.children].map(p => ({
      severity: p.className, icon: p.querySelector('.pg-sevicon') !== null, said: p.querySelector('.pg-hover__said').textContent,
      code: [...p.querySelectorAll('.pg-hover__said code:not(.pg-prule__name)')].map(c => c.textContent),
      help: [...p.querySelectorAll('.pg-help')].map(a => [a.getAttribute('href'), a.target, a.rel, a.getAttribute('aria-label'), a.textContent, getComputedStyle(a, '::after').content]),
    }))
    : part.textContent)));
  const unusedX = {
    severity: 'pg-hover__problem pg-prule--warning', icon: true,
    said: 'warning: unused-binding unused_x is never read; to ignore the value on purpose, write _unused_x or _', code: ['unused_x', '_unused_x', '_'],
    help: [['../docs/warnings/#unused-binding', '_blank', 'noopener', 'unused-binding, in Warnings and lints, opens in a new tab', '?', 'none']],
  };
  await pause(ide, 'unused_x', 3);
  assert.deepEqual(await hoverParts(ide), [[unusedX], '(binding) unused_x: int']);
  assert.equal(await ide.locator('.pg-input').getAttribute('aria-describedby'), 'pg-editor-hint pg-hover');
  const [warningsTab] = await Promise.all([ide.context().waitForEvent('page'), ide.locator('[data-hover] .pg-help').click()]);
  await warningsTab.waitForLoadState();
  assert.equal(warningsTab.url(), `${origin}${BASE}docs/warnings/#unused-binding`);
  assert.equal(await warningsTab.locator('#unused-binding').count(), 1);
  await warningsTab.close();
  assert.ok(ide.url().startsWith(`${playground}#example=token`), 'the ? of a problem left the playground');
  const literal = [
    { severity: 'pg-hover__problem pg-prule--error', icon: true, said: 'error: types + expects integers (int or uint), found bool', code: ['+'], help: [] },
    { severity: 'pg-hover__problem pg-prule--warning', icon: true, said: `warning: unwrap-panic ${(await problemsListed(ide)).find(p => p.rule === 'unwrap-panic').message}`, code: ['!', '?? return err(…)', '?', 'match', '@allow(unwrap-panic)'], help: [['../docs/warnings/#unwrap-panic', '_blank', 'noopener', 'unwrap-panic, in Warnings and lints, opens in a new tab', '?', 'none']] },
  ];
  await pause(ide, '1 + true)!', 5);
  assert.deepEqual(await hoverParts(ide), [literal]);
  await ide.mouse.move(2, 2);
  await ide.waitForFunction(() => !document.querySelector('[data-hover]').matches(':popover-open'));
  await caretOn(ide, 'unused_x', 'unused_x'.length);
  await ide.keyboard.press('Control+k');
  await ide.keyboard.press('Control+i');
  assert.deepEqual(await hoverParts(ide), [[unusedX], '(binding) unused_x: int']);
  assert.equal(await ide.locator('[data-editor-said]').textContent(), 'warning: unused-binding, unused_x is never read; to ignore the value on purpose, write _unused_x or _. (binding) unused_x: int');
  await ide.keyboard.press('Escape');
  await caretOn(ide, '1 + true)!', 4);
  await ide.keyboard.press('Control+k');
  await ide.keyboard.press('Control+i');
  assert.deepEqual(await hoverParts(ide), [literal]);
  assert.match(await ide.locator('[data-editor-said]').textContent(), /^error: types, \+ expects integers \(int or uint\), found bool\. warning: unwrap-panic, ! aborts/);
  await ide.keyboard.press('Escape');
  await ide.setViewportSize({ width: 390, height: 800 });
  await ide.locator('.pg-source .pg-scroll').evaluate(s => s.scrollIntoView({ block: 'center' }));
  await pause(ide, 'unused_x', 3);
  const narrowHover = await ide.locator('[data-hover]').evaluate(b => { const r = b.getBoundingClientRect(); return [r.left, r.right, r.top, r.bottom, b.scrollWidth <= b.clientWidth]; });
  assert.ok(narrowHover[0] >= 0 && narrowHover[1] <= 390 && narrowHover[2] >= 0 && narrowHover[3] <= 800 && narrowHover[4], `the hover outside the window at 390 pixels: ${narrowHover}`);
  await ide.mouse.move(2, 2);
  await ide.setViewportSize({ width: 1440, height: 900 });
  await rebuilt(ide, () => ide.locator('.pg-input').fill(unflawed));

  // The completion: after `.` and by Ctrl+Space only, a list under the word, as the language
  // server proposes it, filtered as the word is typed; up and down choose, Enter and Tab write the
  // item, which one Ctrl+Z takes back; Esc closes it, and Esc then Tab still leaves the editor.
  const listedNow = page => page.evaluate(() => { const b = document.querySelector('[data-complete]'); return b.matches(':popover-open') ? [...b.querySelectorAll('[role=option]')].map(o => `${o.getAttribute('aria-selected') === 'true' ? '> ' : ''}${o.querySelector('.pg-complete__label').textContent} · ${o.querySelector('.pg-complete__detail').textContent}`) : null; });
  const lineNow = page => page.evaluate(() => { const i = document.querySelector('.pg-input'), at = i.selectionStart, from = i.value.lastIndexOf('\n', at - 1) + 1; return i.value.slice(from, i.value.indexOf('\n', at)); });
  await caretOn(ide, 'return mints[who] ?? 0;', 'return mints[who] ?? 0;'.length);
  await ide.keyboard.press('Enter');
  await ide.keyboard.type('let s');
  assert.equal(await listedNow(ide), null, 'a letter opens the list');
  await ide.keyboard.type(' = tx.');
  assert.deepEqual(await listedNow(ide), ['> sender · tx.sender', 'sponsor · tx.sponsor']);
  assert.equal(await ide.locator('[data-complete]').getAttribute('role'), 'listbox');
  assert.deepEqual(await ide.locator('.pg-input').evaluate(i => ['aria-activedescendant', 'aria-controls', 'aria-autocomplete'].map(a => i.getAttribute(a))), ['pg-complete-0', 'pg-complete', 'list']);
  assert.equal(await ide.locator('[data-editor-said]').textContent(), '2 completions; up and down to choose, Enter or Tab to write it, Escape to close.');
  await ide.keyboard.press('ArrowDown');
  assert.deepEqual(await listedNow(ide), ['sender · tx.sender', '> sponsor · tx.sponsor']);
  assert.equal(await ide.locator('.pg-input').getAttribute('aria-activedescendant'), 'pg-complete-1');
  await ide.keyboard.type('se');
  assert.deepEqual(await listedNow(ide), ['> sender · tx.sender']);
  await ide.keyboard.press('Enter');
  assert.equal(await lineNow(ide), '        let s = tx.sender');
  assert.equal(await listedNow(ide), null);
  assert.equal(await ide.locator('.pg-input').getAttribute('aria-activedescendant'), null);
  await ide.keyboard.press('Control+z');
  assert.equal(await lineNow(ide), '        let s = tx.se', 'Ctrl+Z does not take the item back');
  await ide.keyboard.type('nder;');
  await ide.keyboard.press('Enter');
  await ide.keyboard.type('let t = MI');
  await ide.keyboard.press('Control+Space');
  assert.deepEqual(await listedNow(ide), ['> mints · map mints: Map<principal, uint>', 'mint · public fn mint(to: principal, amount: uint): Result<bool, uint>']);
  await ide.keyboard.press('Escape');
  assert.equal(await listedNow(ide), null, 'Esc does not close the list');
  await ide.keyboard.press('Control+Space');
  await ide.keyboard.press('ArrowUp');
  await ide.keyboard.press('Tab');
  assert.equal(await lineNow(ide), '        let t = mint', 'Tab does not write the item, over a word of another case');
  await ide.keyboard.type(' ');
  await ide.keyboard.press('Control+Space');
  assert.ok((await listedNow(ide)).length > 10, 'Ctrl+Space proposes the names in scope');
  await ide.keyboard.type('(');
  assert.equal(await listedNow(ide), null, 'the list stays once the word ends');
  await ide.keyboard.press('Control+Space');
  await ide.keyboard.press('Escape');
  await ide.keyboard.press('Tab');
  assert.notEqual(await ide.evaluate(() => document.activeElement.className), 'pg-code pg-input', 'Esc, then Tab, does not leave the editor');
  // The list and the hover within a narrow window, over its scrollers.
  await ide.setViewportSize({ width: 390, height: 800 });
  await caretOn(ide, 'let t = mint', 'let t = mint'.length);
  await ide.keyboard.press('Control+Space');
  for (const box of ['[data-complete]']) {
    const r = await ide.locator(box).evaluate(b => { const r = b.getBoundingClientRect(); return [r.left, r.right, r.top, r.bottom]; });
    assert.ok(r[0] >= 0 && r[1] <= 390 && r[2] >= 0 && r[3] <= 800, `${box} outside the window: ${r}`);
  }
  await ide.keyboard.press('Escape');
  await ide.close();
  // In a Clarity dependency, where Clarinet's error stands at its line: the problem alone, by its
  // origin, with no `?`.
  const notes = { 'lucid.json': `${JSON.stringify({ contracts: [{ name: 'token', source: 'src/Token.luc' }], dependencies: [{ name: 'notes', source: 'deps/notes.clar' }] }, null, 2)}\n`, 'deps/notes.clar': ';; Notes.\n(define-read-only (get-x)\n  (+ u1 true))\n' };
  const clarityHover = await fresh(`#example=token&edits=${packed(notes)}&file=deps/notes.clar`);
  await clarityHover.locator('[data-clarinet][data-state="error"]').waitFor({ timeout: 120000 });
  assert.deepEqual((await problemsListed(clarityHover)).map(p => [p.file, p.origin, p.at]), [['deps/notes.clar', 'clarinet', '3:3']]);
  await pause(clarityHover, '(+ u1 true)', 3);
  assert.deepEqual(await hoverParts(clarityHover), [[{ severity: 'pg-hover__problem pg-prule--error', icon: true, said: 'error: Clarinet expecting expression of type \'uint\', found \'bool\'', code: [], help: [] }]]);
  await clarityHover.close();

  // A jump to a place (a problem clicked or reached by the keyboard, Format's first error): its
  // line centred when it is out of view, as an editor goes to a problem, left where it is when it is
  // well inside, its start in view across; typing scrolls the least.
  const jumps = await fresh('#example=token');
  const filler = Array.from({ length: 120 }, (_, i) => `    // ${i}`).join('\n');
  const chain = Array.from({ length: 40 }, (_, i) => `let x${i} = ${i ? `x${i - 1}` : '1'};`).join(' ');
  const long = `contract Token {\n    readonly fn first(): uint {\n        let unused_top = 1;\n        return 0;\n    }\n${filler}\n    readonly fn wide(): uint {\n        ${chain} let unused_far = x39;\n        return 0;\n    }\n${filler}\n    readonly fn last(): uint {\n        let unused_bottom = 1;\n        return 0;\n    }\n}\n`;
  await rebuilt(jumps, () => jumps.locator('.pg-input').fill(long));
  await jumps.click('[data-bottom="problems"]');
  const placed = () => jumps.evaluate(() => {
    const input = document.querySelector('.pg-input'), s = document.querySelector('.pg-source .pg-scroll');
    const style = getComputedStyle(input), line = parseFloat(style.lineHeight), char = document.querySelector('.pg-probe').getBoundingClientRect().width / 64, side = document.querySelector('.pg-gutter').offsetWidth;
    const before = input.value.slice(0, input.selectionStart), row = before.split('\n').length - 1, col = before.length - before.lastIndexOf('\n') - 1;
    const y = parseFloat(style.paddingTop) + row * line, x = side + parseFloat(style.paddingLeft) + col * char;
    return { at: (y + line / 2 - s.scrollTop) / s.clientHeight, across: x >= s.scrollLeft + side && x + 10 * char <= s.scrollLeft + s.clientWidth, top: s.scrollTop, selected: input.value.slice(input.selectionStart, input.selectionEnd), focused: document.activeElement === input };
  });
  const scrollTo = (top, left = 0) => jumps.evaluate(([top, left]) => { const s = document.querySelector('.pg-source .pg-scroll'); s.scrollTop = top; s.scrollLeft = left; }, [top, left]);
  const problemRows = jumps.locator('[data-problems] [data-problem]');
  assert.equal(await problemRows.count(), 3);
  for (const start of [0, 1e6]) {
    await scrollTo(start);
    await problemRows.nth(1).click();
    const far = await placed();
    assert.ok(Math.abs(far.at - 0.5) < 0.05 && far.across && far.selected === 'unused_far' && far.focused, `the far problem is not centred and in view across: ${JSON.stringify(far)}`);
    await scrollTo(start);
    await problemRows.nth(2).click();
    const bottom = await placed();
    assert.ok(bottom.at > 0.5 && bottom.at < 0.95 && bottom.across && bottom.selected === 'unused_bottom', `the last problem is not in view: ${JSON.stringify(bottom)}`);
    await scrollTo(start, 2000);
    await problemRows.nth(0).focus();
    await jumps.keyboard.press('Enter');
    const top = await placed();
    assert.ok(top.at < 0.5 && top.top === 0 && top.across && top.selected === 'unused_top', `the first problem is not in view: ${JSON.stringify(top)}`);
  }
  const inside = await jumps.evaluate(() => { const s = document.querySelector('.pg-source .pg-scroll'), line = parseFloat(getComputedStyle(document.querySelector('.pg-input')).lineHeight); s.scrollTop = 12 + 126 * line - 0.35 * s.clientHeight; return s.scrollTop; });
  await problemRows.nth(1).click();
  assert.equal((await placed()).top, inside, 'a problem well inside the view scrolls it');
  await jumps.evaluate(() => { const i = document.querySelector('.pg-input'); i.setSelectionRange(i.value.length, i.value.length); document.querySelector('.pg-source .pg-scroll').scrollTop = 0; });
  await jumps.keyboard.type('x');
  assert.ok((await placed()).at > 0.9, 'typing at the end does not keep the least scroll');
  // Format's first error, centred too.
  const unformatted = long.replace('        let unused_bottom = 1;', '        let unused_bottom = 1 +;');
  await jumps.locator('.pg-input').fill(unformatted);
  await scrollTo(0);
  await jumps.click('[data-format]');
  const formatError = await placed();
  assert.ok(formatError.at > 0.5 && formatError.at < 0.95 && formatError.focused, `Format's first error is not in view: ${JSON.stringify(formatError)}`);
  await jumps.close();

  // The hover and the completion on Esbee (corpus/esbee-bond-staker), its contracts in src/: from
  // the key to the next frame, the box drawn, and in the module.
  const esbee = JSON.parse(read('corpus/esbee-bond-staker/lucid.json'));
  const esbeeEdits = { 'src/Token.luc': null, 'lucid.json': `${JSON.stringify({ contracts: esbee.contracts.map(c => ({ name: c.name, source: `src/${c.source}` })), dependencies: [{ name: esbee.dependencies[0].name, source: 'deps/sbtc-withdrawal.clar' }] }, null, 2)}\n` };
  for (const c of esbee.contracts) esbeeEdits[`src/${c.source}`] = read(`corpus/esbee-bond-staker/${c.source}`);
  for (const ext of ['clar', 'json']) esbeeEdits[`deps/sbtc-withdrawal.${ext}`] = read(`corpus/deps/sbtc-withdrawal.${ext}`);
  const staker = await fresh(`#example=token&edits=${packed(esbeeEdits)}&file=src/BondStaker.luc`);
  assert.deepEqual(await built(staker).then(o => o.diagnostics), []);
  const stakerText = await textOf(staker);
  const ideTimes = { hover: [], complete: [], hoverModule: [], completeModule: [] };
  for (const m of [...stakerText.matchAll(/\b(get_[a-z_]+|ERR_[A-Z_]+|tx\.sender|block\.height)\b/g)].slice(0, 40)) {
    for (const [what, keys] of [['hover', [{ key: 'k', code: 'KeyK' }, { key: 'i', code: 'KeyI' }]], ['complete', [{ key: ' ', code: 'Space' }]]]) {
      ideTimes[what].push(await staker.evaluate(async ([at, keys]) => {
        const input = document.querySelector('.pg-input');
        input.focus();
        input.setSelectionRange(at, at);
        const started = performance.now();
        for (const k of keys) input.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ctrlKey: true, ...k }));
        await new Promise(done => requestAnimationFrame(() => done()));
        return performance.now() - started;
      }, [m.index + 1, keys]));
      ideTimes[`${what}Module`].push(await staker.evaluate(what => window.__playground.timings[what], what));
      await staker.keyboard.press('Escape');
    }
  }
  assert.ok(ideTimes.hoverModule.every(Boolean) && ideTimes.completeModule.every(Boolean), 'a hover or a completion on Esbee gave nothing');
  const median = values => [...values].sort((a, b) => a - b)[values.length >> 1];
  await staker.close();

  const timings = await page.evaluate(() => window.__playground.timings);
  assert.deepEqual(errors, [], 'errors in the page');
  assert.deepEqual(outside, [], 'requests outside the site');
  const t = v => `${Math.round(v)} ms`;
  const token1 = timings.validations.find(v => v.accepted && v.contracts === 1);
  console.log(`playground: ${keys.length} entries in ${groups.length} groups (2 new projects, Empty and From a Clarity contract…, 4 templates of lucidc new, without deny_warnings, and 4 examples of one contract) built to the 10 contracts of examples/clarity/, the select within a narrow screen; errors underlined and listed with their file in a contract (src/Token.luc:${line}:${column}), a module and lucid.json, a missing dependency at its source; ` +
    `a warning listed with the Clarity built (${warningAt}), refused once lucid.json denies warnings; ` +
    `New contract and Add to lucid.json in the manifest's layout, a rename and a deletion with it, undone, and so for a test file, said the tests of its contract; a project's link and 3 links of the old playground opened; a link of ${length.toLocaleString('en')} characters given up for a .zip built by lucidc build to the page's Clarity; a draft kept, a link of other changes opened as a project, once, the draft's link as the draft, reset and undone, and one that denies warnings kept; ` +
    `Clarinet's check loaded by itself while they compiled, then the token validated with no click and the SDK loaded, mint, balance and a refused mint called, its error named by its constant, the marketplace validated (3 contracts) and collectible called, an error named with its doc in Lucid and in Clarity and a native error alone, a recursion refused by lucidc at its call (${recursionAt}); a failed load of each retried; nothing loaded under save-data until the button; ` +
    `a lint of Clarinet at its Lucid line (${lintAt}), silenced by @allow, an error of a clarity block at its line (${blockAt}), two contracts refused at once; ` +
    `Problems by file and by rule, the errors first, a count, each place with its line, selected by a click, code for the backquotes, ? to each section of Warnings, folded by the keyboard and kept so, within 390 pixels; ` +
    `a dependency added with the contract that it calls (${fetchTimings.contracts} contracts in ${t(fetchTimings.took)}, routed) as lucidc deps add adds it, called from Lucid, validated and called, undone and added again, carried by a link, another fetched from its error into the source that lucid.json gives, a known contract refused, a 404 on testnet, the network gone, a 429 and a cancel leaving the project as it was; ` +
    `the run panel in Lucid, a call with an argument of each kind (uint, int, a checkbox, a principal from the list and one typed, a string, a buffer, an optional, a list, a struct), its result in Lucid then in Clarity, the switch kept after a reload, arguments refused at their field in Clarity and in Lucid, an STX transfer by wallet_1 with its cost and the balances it changed, 10 blocks advanced, a call refused, 4 calls and an advance replayed after a change, the chain reset (the project deployed again in ${t(resetTook)}) and the call made since replayed alone; ` +
    `a new empty project built with no warning and validated with no lint, its link and its download built by lucidc build; From a Clarity contract…, one form in a view of its own, one field and two ways, Convert it to Lucid first, an empty field refused by each, Cancel and Esc giving the project back as it was; a new project from a deployed contract in one step by Call it from Lucid, reached by Tab, and called at once, apart from the empty one, and from a link #deployed=…, the focus on Call it from Lucid, which asks nothing of Hiro's API before the reader fetches, that link the address of the form while the field holds an id, #deployed= for Clarity pasted, the project's link back on Cancel and Esc; ` +
    `Convert to Lucid to a new project on the deployed contract fetched, with no request more, the project of lucidc import and the original beside it at its id, validated, both called, its link and Back (${t(oracleTimings.took)}, by the module loaded with the page), the same after a reload, its contracts fetched again; Convert it to Lucid by its id, cancelled, then by Enter the same project, its interface the original's on its tab until a function is added, its dependency converted by Convert all to Lucid as lucidc import --into converts it (${t(dependenciesTook.took)}), undone, its links #convert= converting the same in another browser, once, another lucidc said; a contract that a dependency calls back converted by its link, its original kept, validated as lucidc build validates it, the dependencies deployed by their height, and called, then Convert all to Lucid converting the original at its id with the others as lucidc import --into converts them, in deps/, validated and called, the original's Lucid told apart from the visitor's in the list by its id, and an owner's function of a contract at its id called by the address that deploys it, among the senders; from Clarity pasted, Call it from Lucid unavailable and said so, Shift+Enter a new line, its version asked by Enter and given by the keyboard, its code run at deployment in init and its migrations under their comments, both called, its warnings lints on the original until it is edited, its download built by lucidc build (${t(fileTimings.took)}), a .clar opened and dropped, at-block and a contract not given refused under the field, and at its line from the head of a file, the project untouched; a trap of lucidc in the import and in a build said where each says its failures, lucidc started again from its module, not downloaded, then a build, a format and the conversion; ` +
    `an example saved as a project, renamed, a name taken refused, deleted and undone, a storage full said and the change kept until there is room, its link a new project once in another browser; Convert in this project as lucidc import --into converts it, a Clarity file under its name, undone, and a deployed dependency at its id, refused while an older one calls it, the oracle then the feed converted at their ids, validated and called in the run panel, its download built by lucidc build; Convert all to Lucid on the project of Call it from Lucid, counted, cancelled while it fetches and by a change, then the oracle and the feed as lucidc import --into converts them in that order (${t(convertAllTook.took)}), validated, marked, called, undone, refused, its count following a conversion by hand; Make it mine on the feed alone, on the oracle alone, its note at its line in the editor and in Problems, moved by an edit above and gone with one of its line, then on the feed and the oracle, both originals gone, as lucidc own writes them, validated, called by their names and undone, refused when the project does not compile and when the name is taken; ` +
    `the life of a project, ${kinds.length + 1} kinds opened again ${cellCount} times as they were, by the select, after another, reloaded, by their link, through the history, by an unknown id, in another browser, with a storage full and in two tabs, edited in each, a caret kept (${t(matrixTook)}); ` +
    `a contract formatted as lucidc fmt formats it by the button (${formatModule.toFixed(1)} ms in the module, ${t(formatTook)} for the click), the caret at its token, carried by the draft and a link, undone by Ctrl+Z and by Undo, formatted by Shift+Alt+F, a formatted file left as it is, a syntax error refused as lucidc fmt refuses it, no Format for lucid.json and a Clarity file · ` +
    `ready in ${t(ready)} (compiler and data ${t(timings.load)}, first build ${t(timings.firstCompile)} after the navigation), a build ${timings.compile.toFixed(1)} ms, a keystroke highlighted in ${strokes[strokes.length >> 1].toFixed(1)} ms (median, ${strokes.at(-1).toFixed(1)} at most, Collectible), ` +
    `Clarinet's check loaded in ${t(checkLoad)}, then the SDK in ${t(sdkLoad)} while the check validates (on the button, nothing held back), a validation ${t(token1.took)} (the SIP traits and the token checked, then given to lucidc), ${t(market.took)} for the marketplace, ` +
    `the token validated ${t(firstValidated)} after the navigation (the session of the check prepared in ${t(preparedIn)} while Clarinet loaded, the first validation ${shownFirst.took.toFixed(1)} ms) · ` +
    `the hover of a function with its errors, an error constant with its value and the standard library with its link in a new tab, by the pointer and by Ctrl+K Ctrl+I, a doc comment's HTML as text, Ctrl+K the search outside the editor and twice in it; the problems at a place first, a warning with its ? opening Warnings in a new tab, an error on a literal before a warning, Clarinet's error in a Clarity dependency, by the pointer and by Ctrl+K Ctrl+I, within 390 pixels; the completion after . and by Ctrl+Space, filtered, chosen by the arrows, written by Enter and Tab and taken back by one Ctrl+Z, closed by Esc, Esc then Tab leaving the editor, within 390 pixels; a problem out of view centred, one well inside left where it is, the far right in view, by a click, by Enter and Format's first error, typing scrolling the least; ` +
    `on Esbee, a hover in ${median(ideTimes.hover).toFixed(1)} ms from the keys to the next frame (${median(ideTimes.hoverModule).toFixed(1)} in the module), a completion in ${median(ideTimes.complete).toFixed(1)} ms (${median(ideTimes.completeModule).toFixed(1)} in the module), medians of ${ideTimes.hover.length}`);
} finally {
  await browser.close();
  server.close();
  rmSync(scratch, { recursive: true, force: true });
}
