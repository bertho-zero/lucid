// `lucidc mcp` (v0.22, step 22h), spoken to over its standard input and output as a client of the
// Model Context Protocol speaks to it, one JSON-RPC message per line, with no SDK: both
// handshakes, `initialize` (2025-11-25) and `server/discover` with the version in `_meta`
// (2026-07-28); `tools/list`, the table of src/tools.json; each tool called with a valid input,
// with an input that it cannot use (`isError`, a message that says what to give) and with code
// that does not compile (`ok: false`, a result); a malformed line, an unknown method, a request of
// neither era, an unsupported version and `ping`, answered while a call runs; a call cancelled,
// which gets no answer; the end of the input, after which the server answers what it read and
// exits. `lucid_from_clarity` by id against a node copied on disk (`api`, as tests/deps.mjs) and
// `lucid_new` give the files of `lucidc import ADDRESS.name` and of `lucidc new` but its
// AGENTS.md, byte for byte.
// Every line of its standard output is a message. `lucid_check` and `lucid_test` write
// nothing in the project but Rendezvous's regressions. With Clarinet (CLARINET, or clarinet in the
// PATH), `lucid_check` validates; without it (CLARINET naming nothing), it says so.
import assert from 'node:assert/strict';
import {spawn, spawnSync} from 'node:child_process';
import {existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {temporaryFolder} from './temporary.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const rv = join(here, 'node_modules/.bin/rv');
const table = JSON.parse(readFileSync(join(root, 'src/tools.json'), 'utf8'));
const temporary = temporaryFolder('lucid-mcp-');
const MODERN = '2026-07-28';
const meta = {'io.modelcontextprotocol/protocolVersion': MODERN, 'io.modelcontextprotocol/clientCapabilities': {}, 'io.modelcontextprotocol/clientInfo': {name: 'tests/mcp.mjs', version: '1'}};

// A server, its lines read as they come; `request` resolves with the response of its id.
class Server {
  constructor(env = {}) {
    this.child = spawn(compiler, ['mcp'], {env: {...process.env, ...env}, stdio: ['pipe', 'pipe', 'pipe']});
    this.waiting = new Map();
    this.lines = [];
    this.stderr = '';
    this.nextId = 1;
    let buffer = '';
    this.child.stdout.setEncoding('utf8');
    this.child.stdout.on('data', chunk => {
      buffer += chunk;
      let at;
      while ((at = buffer.indexOf('\n')) >= 0) {
        const line = buffer.slice(0, at);
        buffer = buffer.slice(at + 1);
        this.lines.push(line);
        const message = JSON.parse(line);
        const resolve = this.waiting.get(message.id);
        if (resolve) { this.waiting.delete(message.id); resolve(message); }
      }
    });
    this.child.stderr.setEncoding('utf8');
    this.child.stderr.on('data', chunk => { this.stderr += chunk; });
    this.exited = new Promise(resolve => this.child.on('exit', code => resolve(code)));
  }
  send(line) { this.child.stdin.write(typeof line === 'string' ? line + '\n' : JSON.stringify(line) + '\n'); }
  answer(id, timeout = 60_000) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error(`no answer to ${id}`)), timeout);
      this.waiting.set(id, message => { clearTimeout(timer); resolve(message); });
    });
  }
  request(method, params, modern = false) {
    const id = this.nextId++;
    const message = {jsonrpc: '2.0', id, method};
    if (params || modern) message.params = modern ? {...params, _meta: meta} : params;
    const answered = this.answer(id);
    this.send(message);
    return answered;
  }
  async close() {
    this.child.stdin.end();
    const code = await this.exited;
    assert.equal(code, 0, `lucidc mcp exits with ${code}: ${this.stderr}`);
    for (const line of this.lines) assert.doesNotThrow(() => JSON.parse(line), `not a message: ${line}`);
  }
}
const call = (server, name, args, modern = true) => server.request('tools/call', {name, arguments: args}, modern).then(m => m.result);
const structured = result => {
  assert.equal(result.isError, false, JSON.stringify(result));
  assert.deepEqual(JSON.parse(result.content[0].text), result.structuredContent, 'the text is the JSON of structuredContent');
  return result.structuredContent;
};
const refused = (result, pattern) => {
  assert.equal(result.isError, true, JSON.stringify(result));
  assert.equal(result.structuredContent, undefined);
  assert.match(result.content[0].text, pattern);
};
const tally = {calls: 0, refusals: 0};

// A project of `lucidc new`, its files listed with their times, to show that a tool writes nothing.
const project = join(temporary, 'coin');
assert.equal(spawnSync(compiler, ['new', 'coin'], {cwd: temporary}).status, 0);
const listing = folder => readdirSync(folder, {recursive: true}).sort().map(f => `${f} ${statSync(join(folder, f)).mtimeMs}`);
const source = readFileSync(join(project, 'src/ClarityCoin.luc'), 'utf8');
const broken = source.replace('return ok(TOKEN_NAME);', 'return ok(TOKEN_NAMEE);');
assert.notEqual(broken, source);

const legacy = new Server();
{
  // A request of neither era, before `initialize`.
  const early = await legacy.request('tools/list');
  assert.equal(early.error.code, -32602);
  assert.match(early.error.message, /send `initialize`/);
  const init = await legacy.request('initialize', {protocolVersion: '2025-11-25', capabilities: {}, clientInfo: {name: 'tests/mcp.mjs', version: '1'}});
  assert.equal(init.result.protocolVersion, '2025-11-25');
  assert.deepEqual(init.result.capabilities, {tools: {listChanged: false}});
  assert.equal(init.result.serverInfo.name, 'lucidc');
  assert.equal(init.result.serverInfo.version, spawnSync(compiler, ['--version'], {encoding: 'utf8'}).stdout.trim().split(' ').at(-1));
  assert.equal(init.result.instructions, spawnSync(compiler, ['mcp', '--instructions'], {encoding: 'utf8'}).stdout.trimEnd());
  assert.ok(init.result.instructions.length <= 4096);
  legacy.send({jsonrpc: '2.0', method: 'notifications/initialized'});
  const listed = await legacy.request('tools/list');
  const mcpTools = table.tools.filter(t => t.hosts.includes('mcp'));
  assert.deepEqual(listed.result.tools.map(t => t.name), mcpTools.map(t => t.name));
  for (const [i, tool] of listed.result.tools.entries()) {
    assert.equal(tool.description, mcpTools[i].description);
    assert.equal(tool.title, mcpTools[i].title);
    assert.equal(tool.inputSchema.type, 'object');
    assert.equal(tool.outputSchema.type, 'object');
    assert.equal(tool.annotations.readOnlyHint, mcpTools[i].hints.read_only);
  }
  assert.equal(listed.result.resultType, undefined, 'a legacy result has no resultType');
  // A legacy call, then ping, an unknown method and a malformed line.
  const formatted = structured(await call(legacy, 'lucid_format', {source: 'contract  A {}'}, false));
  assert.deepEqual(formatted, {ok: true, formatted: 'contract A {}\n', changed: true, diagnostics: []});
  assert.deepEqual((await legacy.request('ping')).result, {});
  const unknown = await legacy.request('prompts/list');
  assert.equal(unknown.error.code, -32601);
  const malformed = legacy.answer(null);
  legacy.send('{"jsonrpc": "2.0", "id": 99, "method": ');
  assert.equal((await malformed).error.code, -32700);
  const notObject = legacy.answer(null);
  legacy.send('[1, 2]');
  assert.equal((await notObject).error.code, -32600);
  const unknownTool = await legacy.request('tools/call', {name: 'lucid_nothing', arguments: {}});
  assert.equal(unknownTool.error.code, -32602);
  await legacy.close();
}

const modern = new Server();
{
  const discovered = await modern.request('server/discover', {}, true);
  assert.deepEqual(discovered.result.supportedVersions, [MODERN, '2025-11-25']);
  assert.deepEqual(discovered.result.capabilities, {tools: {}});
  assert.equal(discovered.result.resultType, 'complete');
  assert.equal(discovered.result.cacheScope, 'public');
  assert.ok(discovered.result.ttlMs > 0);
  assert.equal(discovered.result._meta['io.modelcontextprotocol/serverInfo'].name, 'lucidc');
  const listed = await modern.request('tools/list', {}, true);
  assert.equal(listed.result.resultType, 'complete');
  assert.ok(listed.result.ttlMs > 0 && listed.result.cacheScope === 'public');
  const old = await modern.request('tools/list', {_meta: {...meta, 'io.modelcontextprotocol/protocolVersion': '1900-01-01'}});
  assert.equal(old.error.code, -32022);
  assert.deepEqual(old.error.data, {supported: [MODERN, '2025-11-25'], requested: '1900-01-01'});
  const noCapabilities = await modern.request('tools/list', {_meta: {'io.modelcontextprotocol/protocolVersion': MODERN}});
  assert.equal(noCapabilities.error.code, -32602);

  // lucid_docs_search and lucid_docs_read: the JSON of `lucidc docs`.
  const native = args => JSON.parse(spawnSync(compiler, ['docs', ...args, '--message-format', 'json'], {encoding: 'utf8', maxBuffer: 1 << 26}).stdout);
  assert.deepEqual(structured(await call(modern, 'lucid_docs_search', {query: 'unwrap!'})), native(['search', 'unwrap!']));
  refused(await call(modern, 'lucid_docs_search', {query: 'map', limit: 99}), /`limit` is a whole number from 1 to 15/);
  refused(await call(modern, 'lucid_docs_search', {}), /needs `query`/);
  assert.deepEqual(structured(await call(modern, 'lucid_docs_read', {id: 'storage#maps'})), native(['read', 'storage#maps']));
  assert.equal(structured(await call(modern, 'lucid_docs_read', {id: 'https://bertho-zero.github.io/lucid/docs/warnings/#unused-binding'})).id, 'warnings#unused-binding');
  refused(await call(modern, 'lucid_docs_read', {id: 'nowhere'}), /lucid_docs_search finds a section/);
  tally.calls += 6; tally.refusals += 3;

  // lucid_check: inline files, a contract and a project, and the folder of a project.
  const before = listing(project);
  const manifest = readFileSync(join(project, 'lucid.json'), 'utf8');
  const files = {'lucid.json': manifest, 'src/ClarityCoin.luc': source, 'src/ClarityCoin.test.luc': readFileSync(join(project, 'src/ClarityCoin.test.luc'), 'utf8')};
  const good = structured(await call(modern, 'lucid_check', {files, clarity: true}));
  assert.equal(good.ok, true, JSON.stringify(good.diagnostics));
  assert.equal(typeof good.clarinet, 'boolean');
  assert.equal(good.contracts[0].name, 'clarity-coin');
  assert.match(good.contracts[0].clarity, /define-fungible-token/);
  const bad = structured(await call(modern, 'lucid_check', {files: {...files, 'src/ClarityCoin.luc': broken}}));
  assert.equal(bad.ok, false);
  assert.equal(bad.errors, 1);
  assert.equal(bad.diagnostics[0].file, 'src/ClarityCoin.luc');
  assert.match(bad.diagnostics[0].message, /unknown value `TOKEN_NAMEE`/);
  const alone = structured(await call(modern, 'lucid_check', {files: {'Coin.luc': broken}}));
  assert.equal(alone.diagnostics[0].file, 'Coin.luc');
  const disk = structured(await call(modern, 'lucid_check', {dir: project}));
  assert.equal(disk.ok, true, JSON.stringify(disk.diagnostics));
  assert.equal(disk.clarinet, good.clarinet);
  refused(await call(modern, 'lucid_check', {files: {'A.luc': source, 'B.luc': source}}), /name the one that holds the contract in `file`/);
  refused(await call(modern, 'lucid_check', {dir: join(temporary, 'nothing')}), /no lucid.json in/);
  refused(await call(modern, 'lucid_check', {files, nothing: 1}), /takes no `nothing`/);
  assert.deepEqual(listing(project), before, 'lucid_check wrote in the project');
  tally.calls += 7; tally.refusals += 3;

  // lucid_format: a source formatted, one that does not parse, an argument of the wrong type.
  assert.equal(structured(await call(modern, 'lucid_format', {source, file: 'src/ClarityCoin.luc'})).changed, false);
  const unparsed = structured(await call(modern, 'lucid_format', {source: 'contract A {'}));
  assert.equal(unparsed.ok, false);
  assert.equal(unparsed.diagnostics[0].severity, 'error');
  refused(await call(modern, 'lucid_format', {source: 3}), /`source` is a string/);
  tally.calls += 3; tally.refusals += 1;

  // lucid_from_clarity: a contract converted, one that does not parse, a version out of range.
  const counter = '(define-data-var n uint u0)\n(define-public (bump) (begin (var-set n (+ (var-get n) u1)) (ok (var-get n))))\n';
  const converted = structured(await call(modern, 'lucid_from_clarity', {source: counter, name: 'counter', clarity_version: 2}));
  assert.equal(converted.ok, true);
  assert.match(converted.files['src/Counter.luc'], /contract Counter/);
  writeFileSync(join(temporary, 'counter.clar'), counter);
  const cli = spawnSync(compiler, ['import', 'counter.clar', '--clarity-version', '2', '--out', 'imported-counter'], {cwd: temporary, encoding: 'utf8'});
  assert.equal(cli.status, 0, cli.stderr);
  for (const [path, text] of Object.entries(converted.files)) assert.equal(text, readFileSync(join(temporary, 'imported-counter', path), 'utf8'), path);
  const unreadable = structured(await call(modern, 'lucid_from_clarity', {source: '(define-public (f)', name: 'f', clarity_version: 2}));
  assert.equal(unreadable.ok, false);
  refused(await call(modern, 'lucid_from_clarity', {source: counter, name: 'counter', clarity_version: 8}), /from 1 to 7/);
  refused(await call(modern, 'lucid_from_clarity', {source: counter, name: 'counter'}), /`clarity_version` is the Clarity version/);
  const tools = (await modern.request('tools/list', {}, true)).result.tools;
  assert.equal(tools.find(t => t.name === 'lucid_from_clarity').annotations.readOnlyHint, true);
  assert.equal(tools.find(t => t.name === 'lucid_from_clarity').annotations.openWorldHint, true);
  assert.equal(tools.find(t => t.name === 'lucid_check').annotations.openWorldHint, false);
  tally.calls += 3; tally.refusals += 2;

  // lucid_from_clarity by id: the contract and those it names fetched from a node copied on disk
  // (`api`, as tests/deps.mjs), the files those of `lucidc import ADDRESS.name` byte for byte; a
  // contract that the node does not have, an id that is none, a node that does not answer.
  const node = join(temporary, 'node');
  const deployer = 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM';
  const getPrice = {name: 'get-price', access: 'read_only', args: [], outputs: {type: {response: {ok: 'uint128', error: 'uint128'}}}};
  const deploy = (name, text, functions, variables = []) => {
    for (const kind of ['interface', 'source']) mkdirSync(join(node, 'v2/contracts', kind, deployer), {recursive: true});
    writeFileSync(join(node, 'v2/contracts/interface', deployer, name), JSON.stringify({functions, variables, maps: [], fungible_tokens: [], non_fungible_tokens: [], epoch: 'Epoch33', clarity_version: 'Clarity3'}));
    writeFileSync(join(node, 'v2/contracts/source', deployer, name), JSON.stringify({source: text, publish_height: 41, proof: ''}));
  };
  deploy('price-feed', '(define-data-var price uint u100)\n(define-read-only (get-price) (if (> (var-get price) u0) (ok (var-get price)) (err u1)))\n', [getPrice], [{name: 'price', type: 'uint128', access: 'variable'}]);
  deploy('price-oracle', ';; Reads the feed of its deployer.\n(define-read-only (get-price) (contract-call? .price-feed get-price))\n', [getPrice]);
  const api = pathToFileURL(node).href;
  const byId = structured(await call(modern, 'lucid_from_clarity', {id: `${deployer}.price-oracle`, api}));
  assert.equal(byId.ok, true, JSON.stringify(byId.diagnostics));
  assert.equal(byId.interface.same, true);
  assert.ok(Object.keys(byId.files).some(f => f.startsWith('deps/') && f.endsWith('price-feed.clar')), Object.keys(byId.files).join(' '));
  const fetched = spawnSync(compiler, ['import', `${deployer}.price-oracle`, '--api', api, '--out', 'imported-oracle'], {cwd: temporary, encoding: 'utf8'});
  assert.equal(fetched.status, 0, fetched.stderr);
  const written = readdirSync(join(temporary, 'imported-oracle'), {recursive: true, withFileTypes: true}).filter(f => f.isFile()).map(f => join(f.parentPath, f.name).slice(join(temporary, 'imported-oracle').length + 1)).sort();
  assert.deepEqual(Object.keys(byId.files).sort(), written);
  for (const [path, text] of Object.entries(byId.files)) assert.equal(text, readFileSync(join(temporary, 'imported-oracle', path), 'utf8'), path);
  refused(await call(modern, 'lucid_from_clarity', {id: `${deployer}.nothing`, api}), /is not deployed: .* check the contract's address and name, and its network/);
  refused(await call(modern, 'lucid_from_clarity', {id: 'nothing', api}), /is not the id of a deployed contract.*give `SP….name`/);
  refused(await call(modern, 'lucid_from_clarity', {id: `${deployer}.price-feed`, api: 'https://127.0.0.1:9'}), /the node did not answer; check that this machine reaches it, or give another node in `api`/);
  refused(await call(modern, 'lucid_from_clarity', {id: `${deployer}.price-feed`, api: 'http://example.com'}), /`api` is the URL of a node/);
  refused(await call(modern, 'lucid_from_clarity', {id: `${deployer}.price-feed`, source: counter}), /give `id` without `source`/);
  tally.calls += 1; tally.refusals += 5;

  // lucid_new: the files of `lucidc new` byte for byte, but AGENTS.md, for each template; an
  // unknown one.
  for (const template of ['token', 'nft', 'marketplace', 'dao']) {
    const made = structured(await call(modern, 'lucid_new', {name: `new-${template}`, template}));
    assert.equal(made.template, template);
    const folder = join(temporary, `new-${template}`);
    assert.equal(spawnSync(compiler, ['new', `new-${template}`, '--template', template], {cwd: temporary}).status, 0);
    const files = readdirSync(folder, {recursive: true, withFileTypes: true}).filter(f => f.isFile()).map(f => join(f.parentPath, f.name).slice(folder.length + 1)).filter(f => f !== 'AGENTS.md').sort();
    assert.deepEqual(Object.keys(made.files).sort(), files, template);
    for (const [path, text] of Object.entries(made.files)) assert.equal(text, readFileSync(join(folder, path), 'utf8'), `${template}: ${path}`);
  }
  refused(await call(modern, 'lucid_new', {name: 'x', template: 'nope'}), /unknown template `nope`: token, nft, marketplace, dao/);
  refused(await call(modern, 'lucid_new', {template: 'dao'}), /needs `name`/);
  tally.calls += 4; tally.refusals += 2;

  // lucid_test: the project's properties hold; a failure, at its line, kept by Rendezvous in
  // .rendezvous-regressions/ only; a project that does not compile; a folder without lucid.json.
  if (existsSync(rv)) {
    const env = {RV: rv};
    const tester = new Server(env);
    await tester.request('initialize', {protocolVersion: '2025-11-25', capabilities: {}, clientInfo: {name: 't', version: '1'}});
    const held = structured(await call(tester, 'lucid_test', {dir: project, runs: 10, seed: 1}, false));
    assert.equal(held.ok, true, JSON.stringify(held));
    assert.match(held.log, /PASS|PASSED/);
    assert.deepEqual(listing(project), before, 'lucid_test wrote in a project whose properties hold');
    const tests = join(project, 'src/ClarityCoin.test.luc');
    const kept = readFileSync(tests, 'utf8');
    writeFileSync(tests, kept.replace('assert(clarity_coin.total_supply() == supply);', 'assert(clarity_coin.total_supply() == supply + 1);'));
    // A ping while the call runs is answered first.
    const running = call(tester, 'lucid_test', {dir: project, runs: 10, seed: 1}, false);
    const pong = tester.request('ping');
    const order = [];
    pong.then(() => order.push('ping'));
    const failed = structured(await running.then(r => { order.push('call'); return r; }));
    await pong;
    assert.deepEqual(order, ['ping', 'call']);
    assert.equal(failed.ok, false);
    assert.equal(failed.diagnostics[0].file, tests);
    assert.match(failed.diagnostics[0].message, /the property `only_the_owner_mints` fails/);
    const written = readdirSync(project, {recursive: true}).filter(f => !before.some(b => b.startsWith(f + ' ')));
    assert.deepEqual(written.filter(f => !f.startsWith('.rendezvous-regressions')), [], `lucid_test wrote ${written}`);
    assert.ok(written.some(f => f.startsWith('.rendezvous-regressions/')), 'no regression kept');
    writeFileSync(join(project, 'src/ClarityCoin.luc'), broken);
    const uncompiled = structured(await call(tester, 'lucid_test', {dir: project, runs: 10}, false));
    assert.equal(uncompiled.ok, false);
    assert.match(uncompiled.diagnostics[0].message, /unknown value `TOKEN_NAMEE`/);
    writeFileSync(join(project, 'src/ClarityCoin.luc'), source);
    writeFileSync(tests, kept);
    refused(await call(tester, 'lucid_test', {dir: temporary}, false), /no lucid.json in/);
    refused(await call(tester, 'lucid_test', {dir: project, runs: 0}, false), /`runs` is a whole number from 1/);
    // A call cancelled gets no answer; the next one does.
    const cancelledId = tester.nextId++;
    tester.send({jsonrpc: '2.0', id: cancelledId, method: 'tools/call', params: {name: 'lucid_test', arguments: {dir: project, runs: 5}}});
    tester.send({jsonrpc: '2.0', method: 'notifications/cancelled', params: {requestId: cancelledId, reason: 'test'}});
    assert.deepEqual((await tester.request('ping')).result, {});
    await tester.close();
    assert.ok(!tester.lines.some(l => JSON.parse(l).id === cancelledId), 'a cancelled call was answered');
    tally.calls += 4; tally.refusals += 2;
  } else {
    console.log(`mcp: ${rv} not found (npm ci --prefix tests): lucid_test is not called`);
  }
  await modern.close();
}

// Without Clarinet, lucid_check says that Clarinet did not run, and checks with Lucid's stages; a
// module, a file without `contract`, checked alone as `lucidc check` checks it, with or without.
{
  const math = 'fn half(a: uint): uint {\n    return a / 2;\n}\n';
  const fees = 'import { half } from "./Math.luc";\n\nfn fee(a: uint): uint {\n    return half(a) + 1;\n}\n';
  const modules = (server, text) => call(server, 'lucid_check', {files: {'lib/Math.luc': text, 'lib/Fees.luc': fees}, file: 'lib/Fees.luc'});
  const native = text => {
    const folder = join(temporary, 'module');
    mkdirSync(join(folder, 'lib'), {recursive: true});
    writeFileSync(join(folder, 'lib/Math.luc'), text);
    writeFileSync(join(folder, 'lib/Fees.luc'), fees);
    const run = spawnSync(compiler, ['check', 'lib/Fees.luc', '--message-format', 'json'], {cwd: folder, encoding: 'utf8'});
    return run.stderr.trim().split('\n').filter(Boolean).map(l => JSON.parse(l)).map(d => d.rendered.replaceAll(folder + '/', ''));
  };
  const bare = new Server({CLARINET: join(temporary, 'no-clarinet')});
  const out = structured(await call(bare, 'lucid_check', {files: {'Coin.luc': source}}));
  assert.equal(out.clarinet, false);
  assert.equal(out.ok, true, JSON.stringify(out.diagnostics));
  const wrong = math.replace('a / 2', 'a > 2');
  const good = structured(await modules(bare, math));
  assert.equal(good.ok, true, JSON.stringify(good.diagnostics));
  const bad = structured(await modules(bare, wrong));
  assert.equal(bad.ok, false);
  assert.equal(bad.diagnostics[0].file, 'lib/Math.luc');
  assert.deepEqual(bad.diagnostics.map(d => d.rendered), native(wrong));
  await bare.close();
  const clarinet = spawnSync(process.env.CLARINET || 'clarinet', ['--version'], {encoding: 'utf8'});
  if (clarinet.stdout?.trim() === 'clarinet 4.3.0') {
    const full = new Server();
    const validated = structured(await call(full, 'lucid_check', {files: {'Coin.luc': source}}));
    assert.equal(validated.clarinet, true);
    assert.equal(structured(await modules(full, math)).ok, true);
    const checked = structured(await modules(full, wrong));
    assert.deepEqual(checked.diagnostics.map(d => d.rendered), native(wrong));
    await full.close();
  }
}

// The end of the input: the server answers what it read, then exits.
{
  const ended = spawnSync(compiler, ['mcp'], {encoding: 'utf8', input: [
    JSON.stringify({jsonrpc: '2.0', id: 1, method: 'tools/call', params: {_meta: meta, name: 'lucid_format', arguments: {source: 'contract  A {}'}}}),
    JSON.stringify({jsonrpc: '2.0', id: 2, method: 'ping'}),
  ].join('\n') + '\n'});
  assert.equal(ended.status, 0);
  const answers = ended.stdout.trim().split('\n').map(l => JSON.parse(l));
  // The ping may be answered while the call runs, before it.
  assert.deepEqual(answers.map(a => a.id).sort(), [1, 2]);
  assert.equal(answers.find(a => a.id === 1).result.resultType, 'complete');
  assert.equal(ended.stderr, '');
}

const help = spawnSync(compiler, ['mcp', '--help'], {encoding: 'utf8'});
assert.equal(help.status, 0);
for (const tool of table.tools.filter(t => t.hosts.includes('mcp'))) assert.ok(help.stdout.includes(tool.name), tool.name);
assert.equal(spawnSync(compiler, ['mcp', '--nothing']).status, 1);
console.log(`mcp: both handshakes, ${tally.calls} calls of the ${table.tools.filter(t => t.hosts.includes('mcp')).length} tools with their results, ${tally.refusals} inputs refused with isError, ` +
  `a malformed line, an unknown method and tool, an unsupported version, ping during a call, a call cancelled, the end of the input; nothing written in the project but Rendezvous's regressions`);
