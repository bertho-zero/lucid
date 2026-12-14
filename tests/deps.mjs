// `lucidc deps add` and `lucidc deps check` (v0.15, step 15c-1), against a node copied on disk:
// the answers of `/v2/contracts/interface` and `/v2/contracts/source` as files under a
// `file://` URL, which curl reads as it reads HTTPS. No network.
//
//   - a contract alone: its source and its interface as served, an entry with its height, the
//     manifest otherwise unchanged, byte for byte; then the contract that the program of the
//     project calls, with what it calls (a closure): the contract of the same deployer that its
//     source names, with its epoch and its version only, and not those that the compiler knows;
//     the project built, Clarinet given the files only;
//   - refused, nothing written: a contract that the node does not have, a contract that the
//     compiler knows, a source that does not declare what its interface says, a dependency
//     already there;
//   - `deps check`: the same, then a source changed on the node, reported at its line, nothing
//     written;
//   - a contract that a source names as a value and that the node does not have (v0.17): recorded
//     as not deployed, the addition goes on, the project built, `deps check` reports it once
//     deployed; one that a source gives to a call too, the project built (step 17i); a dependency
//     that names back the contract being built, whose earlier version the node has: the project
//     built, Clarinet given the contract being built at that id, which the dependency recognises
//     in the simnet; the field `L` of an interface read as published;
//   - the chain of the check (v0.18), with dependencies written in the project: one whose code at
//     deployment pays from its deployer, built, the plan kept in the generation funding that
//     deployer; one that gives a constant contract to a trait parameter of a dependency that
//     Clarinet's own order publishes after it, built; one that does not deploy, named in the error;
//   - a dependency file missing: the build names `lucidc deps add`; curl missing: said so.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {existsSync, mkdirSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {initSimnet} from '@stacks/clarinet-sdk';
import {Cl} from '@stacks/transactions';
import {temporaryFolder} from './temporary.mjs';
import {dependency, outputs} from './jsonschema.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-deps-');
const api = join(temporary, 'node');
const url = pathToFileURL(api).href;

// A deployed contract on the node on disk: its source, its interface, its height.
const deployer = 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM';
const uint = {name: 'get-price', access: 'read_only', args: [], outputs: {type: {response: {ok: 'uint128', error: 'uint128'}}}};
function deploy(name, source, functions, height, epoch = 'Epoch33', version = 'Clarity3') {
  for (const kind of ['interface', 'source']) mkdirSync(join(api, 'v2/contracts', kind, deployer), {recursive: true});
  const iface = {functions, variables: [], maps: [], fungible_tokens: [], non_fungible_tokens: [], epoch, clarity_version: version};
  writeFileSync(join(api, 'v2/contracts/interface', deployer, name), JSON.stringify(iface));
  writeFileSync(join(api, 'v2/contracts/source', deployer, name), JSON.stringify({source, publish_height: height, proof: ''}));
  return JSON.stringify(iface);
}
const feedSource = '(define-data-var price uint u100)\n(define-read-only (get-price) (if (> (var-get price) u0) (ok (var-get price)) (err u1)))\n';
const feedInterface = deploy('price-feed', feedSource, [uint], 41);
const oracleSource = ";; Reads the feed of its deployer and the sBTC token.\n" +
  "(define-read-only (get-price) (contract-call? .price-feed get-price))\n" +
  "(define-read-only (supply) (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token get-total-supply))\n";
const oracleInterface = deploy('price-oracle', oracleSource, [uint, {name: 'supply', access: 'read_only', args: [], outputs: {type: {response: {ok: 'uint128', error: 'none'}}}}], 42, 'Epoch34', 'Clarity4');
deploy('liar', feedSource, [uint, {name: 'set-price', access: 'public', args: [{name: 'p', type: 'uint128'}], outputs: {type: {response: {ok: 'bool', error: 'uint128'}}}}], 43);
// A token that names, as values, a contract never deployed (its future pool) and its vault, which
// a project rebuilds; the earlier vault; a contract that gives one never deployed to a call (step
// 17i).
const named = {name: 'is-known', access: 'read_only', args: [{name: 'p', type: 'principal'}], outputs: {type: 'bool'}};
const flags = {name: 'get-flags', access: 'read_only', args: [], outputs: {type: {tuple: [{name: 'L', type: 'uint128'}, {name: 'MASK', type: 'uint128'}]}}};
const tokenSource = ';; Names its future pool and its vault as values.\n(define-constant POOL .token-pool)\n(define-constant VAULT .vault)\n' +
  '(define-read-only (is-known (p principal)) (or (is-eq p POOL) (is-eq p VAULT)))\n(define-read-only (get-flags) { L: u1, MASK: u6 })\n';
deploy('token', tokenSource, [named, flags], 50);
deploy('vault', '(define-read-only (version) u1)\n', [{name: 'version', access: 'read_only', args: [], outputs: {type: 'uint128'}}], 49);
deploy('caller', '(define-private (pay (to principal)) (ok to))\n(define-public (go) (pay .vanished))\n', [{name: 'go', access: 'public', args: [], outputs: {type: {response: {ok: 'principal', error: 'none'}}}}], 51);

const run = (args, cwd, env = process.env) => spawnSync(compiler, args, {cwd, encoding: 'utf8', env});
const files = folder => (existsSync(folder) ? readdirSync(folder).sort() : []);
// A project whose manifest is written in the layout of the repository's.
function project(name) {
  const folder = join(temporary, name);
  mkdirSync(folder);
  const manifest = '{\n  "epoch": "4.1",\n  "contracts": [\n    { "name": "reader", "source": "Reader.luc" }\n  ]\n}\n';
  writeFileSync(join(folder, 'lucid.json'), manifest);
  writeFileSync(join(folder, 'Reader.luc'), 'contract Reader {\n    readonly fn one(): uint {\n        return 1;\n    }\n}\n');
  return {folder, manifest};
}
const entry = (name, height) => `    { "name": "${deployer}.${name}", "source": "deps/${deployer}.${name}.clar", "publish_height": ${height} }`;

try {
  // A contract alone.
  const alone = project('alone');
  const added = run(['deps', 'add', `${deployer}.price-feed`, '--api', url], alone.folder);
  assert.equal(added.status, 0, added.stderr);
  assert.equal(added.stdout, `deps/${deployer}.price-feed.clar: ${deployer}.price-feed, published at height 41\n`);
  assert.equal(readFileSync(join(alone.folder, `deps/${deployer}.price-feed.clar`), 'utf8'), feedSource);
  assert.equal(readFileSync(join(alone.folder, `deps/${deployer}.price-feed.json`), 'utf8'), feedInterface);
  assert.equal(readFileSync(join(alone.folder, 'lucid.json'), 'utf8'),
    alone.manifest.replace('  ]\n}', `  ],\n  "dependencies": [\n${entry('price-feed', 41)}\n  ]\n}`));

  // A closure: the oracle, the feed of its deployer, not the sBTC token, which the compiler knows.
  const closure = project('closure');
  const reader = `import oracle from '${deployer}.price-oracle;\n\ncontract Reader {\n    readonly fn price(): Result<uint, uint> {\n        return oracle.get_price();\n    }\n}\n`;
  writeFileSync(join(closure.folder, 'Reader.luc'), reader);
  const fetched = run(['deps', 'add', `${deployer}.price-oracle`, '--api', url], closure.folder);
  assert.equal(fetched.status, 0, fetched.stderr);
  assert.equal(fetched.stdout,
    `deps/${deployer}.price-oracle.clar: ${deployer}.price-oracle, published at height 42\n` +
    `deps/${deployer}.price-feed.clar: ${deployer}.price-feed, published at height 41, called by ${deployer}.price-oracle\n`);
  assert.deepEqual(files(join(closure.folder, 'deps')), [`${deployer}.price-feed.clar`, `${deployer}.price-feed.json`, `${deployer}.price-oracle.clar`, `${deployer}.price-oracle.json`]);
  assert.equal(readFileSync(join(closure.folder, `deps/${deployer}.price-oracle.json`), 'utf8'), oracleInterface);
  assert.deepEqual(dependency(JSON.parse(readFileSync(join(closure.folder, `deps/${deployer}.price-feed.json`), 'utf8')), 'price-feed'), {epoch: 'Epoch33', clarity_version: 'Clarity3'});
  const manifest = readFileSync(join(closure.folder, 'lucid.json'), 'utf8');
  assert.equal(manifest, closure.manifest.replace('  ]\n}', `  ],\n  "dependencies": [\n${entry('price-oracle', 42)},\n${entry('price-feed', 41)}\n  ]\n}`));
  // Built with the files alone: the result of the oracle typed by its interface.
  const built = run(['check', '--clarinet', clarinet], closure.folder);
  assert.equal(built.status, 0, built.stderr);
  writeFileSync(join(closure.folder, 'Reader.luc'), reader.replace('Result<uint, uint>', 'bool'));
  assert.match(run(['check', '--clarinet', clarinet], closure.folder).stderr, /`price` is declared to return bool, but this value is of type Result<uint, uint>/);
  writeFileSync(join(closure.folder, 'Reader.luc'), reader);

  // Refused, nothing written.
  const refused = project('refused');
  for (const [id, message] of [
    [`${deployer}.nowhere`, `\`${deployer}.nowhere\` is not deployed: ${url} does not have it`],
    ['SP000000000000000000002Q6VF78.pox-5', '`SP000000000000000000002Q6VF78.pox-5` is known to the compiler, and Clarinet provides it: a source imports it with no dependency'],
    ['SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait', 'is known to the compiler, and the compiler gives Clarinet its source'],
    [`${deployer}.liar`, `the source of \`${deployer}.liar\` from ${url} does not match its interface: the interface has a function that the source lacks, \`set-price\``],
    ['SP000000000000000000002Q6VF78', 'is not the id of a deployed contract, ADDRESS.name'],
  ]) {
    const result = run(['deps', 'add', id, '--api', url], refused.folder);
    assert.equal(result.status, 1, id);
    assert.ok(result.stderr.includes(message), result.stderr);
    assert.equal(readFileSync(join(refused.folder, 'lucid.json'), 'utf8'), refused.manifest);
    assert.deepEqual(files(join(refused.folder, 'deps')), []);
  }
  const again = run(['deps', 'add', `${deployer}.price-oracle`, '--api', url], closure.folder);
  assert.match(again.stderr, /is already a dependency; `lucidc deps check` compares it with the deployed contract/);
  assert.equal(readFileSync(join(closure.folder, 'lucid.json'), 'utf8'), manifest);
  // At its entry in the manifest (v0.16): the name of the dependency already there.
  const at = manifest.indexOf(`"${deployer}.price-oracle"`);
  const line = manifest.slice(0, at).split('\n').length, column = at - manifest.lastIndexOf('\n', at);
  assert.ok(again.stderr.startsWith(`lucid.json:${line}:${column}: error: \`${deployer}.price-oracle\` is already a dependency`), again.stderr);

  // `deps check`: the same, then a source changed on the node, reported, nothing written.
  const same = run(['deps', 'check', '--api', url], closure.folder);
  assert.equal(same.status, 0, same.stderr);
  assert.equal(same.stdout, '2 dependencies of lucid.json, as deployed\n');
  const one = run(['deps', 'check', '--api', url], alone.folder);
  assert.equal(one.status, 0, one.stderr);
  assert.equal(one.stdout, '1 dependency of lucid.json, as deployed\n');
  deploy('price-feed', feedSource.replace('u100', 'u200'), [uint], 41);
  const changed = run(['deps', 'check', '--api', url], closure.folder);
  assert.equal(changed.status, 1);
  assert.equal(changed.stderr, `lucidc: error: deps/${deployer}.price-feed.clar: not the source deployed as \`${deployer}.price-feed\`, from line 1\n`);
  assert.equal(readFileSync(join(closure.folder, `deps/${deployer}.price-feed.clar`), 'utf8'), feedSource);
  assert.equal(readFileSync(join(closure.folder, 'lucid.json'), 'utf8'), manifest);
  // Deployed again at another height: the height of the manifest, at its place in it (v0.16).
  deploy('price-feed', feedSource, [uint], 44);
  const moved = run(['deps', 'check', '--api', url, '--message-format', 'json'], closure.folder);
  assert.equal(moved.status, 1);
  const heights = outputs(moved.stderr, 'moved');
  assert.deepEqual(heights.map(d => [d.origin, d.file, d.message]), [['project', 'lucid.json', `\`${deployer}.price-feed\` was published at height 44, not 41`]]);
  const height = heights[0].range;
  assert.equal(manifest.slice(height.start.offset, height.end.offset), '41');
  assert.equal(manifest.slice(0, height.start.offset).split('\n').length, height.start.line);
  deploy('price-feed', feedSource, [uint], 41);

  // A contract never deployed, named as a value (v0.17): recorded, the addition goes on, the
  // contract that names it and the earlier vault fetched.
  const pool = project('pool');
  const poolReader = `import token from '${deployer}.token;\n\ncontract Reader {\n    readonly fn known(): bool {\n        return token.is_known(contract.self);\n    }\n` +
    '    readonly fn flags(): uint {\n        return token.get_flags().L + token.get_flags().MASK;\n    }\n}\n';
  writeFileSync(join(pool.folder, 'Reader.luc'), poolReader);
  const recorded = run(['deps', 'add', `${deployer}.token`, '--api', url], pool.folder);
  assert.equal(recorded.status, 0, recorded.stderr);
  assert.equal(recorded.stdout,
    `deps/${deployer}.token.clar: ${deployer}.token, published at height 50\n` +
    `deps/${deployer}.vault.clar: ${deployer}.vault, published at height 49, named by ${deployer}.token\n` +
    `${deployer}.token-pool: not deployed, named by ${deployer}.token: recorded in \`dependencies\`, not fetched\n`);
  assert.deepEqual(files(join(pool.folder, 'deps')), [`${deployer}.token.clar`, `${deployer}.token.json`, `${deployer}.vault.clar`, `${deployer}.vault.json`]);
  const poolManifest = readFileSync(join(pool.folder, 'lucid.json'), 'utf8');
  assert.equal(poolManifest, pool.manifest.replace('  ]\n}', `  ],\n  "dependencies": [\n${entry('token', 50)},\n${entry('vault', 49)},\n` +
    `    { "name": "${deployer}.token-pool", "deployed": false }\n  ]\n}`));
  // Built: Clarinet is not given the contract recorded, and the field `L` of the interface is read.
  const poolBuilt = run(['check', '--clarinet', clarinet], pool.folder);
  assert.equal(poolBuilt.status, 0, poolBuilt.stderr);
  // `deps check`: still not deployed; then deployed, reported at its entry, nothing written.
  const still = run(['deps', 'check', '--api', url], pool.folder);
  assert.equal(still.status, 0, still.stderr);
  assert.equal(still.stdout, '2 dependencies of lucid.json, as deployed; 1 contract recorded as not deployed, still not deployed\n');
  deploy('token-pool', '(define-read-only (fee) u3)\n', [{name: 'fee', access: 'read_only', args: [], outputs: {type: 'uint128'}}], 52);
  const since = run(['deps', 'check', '--api', url, '--message-format', 'json'], pool.folder);
  assert.equal(since.status, 1);
  const deployedSince = outputs(since.stderr, 'since');
  assert.deepEqual(deployedSince.map(d => [d.file, d.message]), [['lucid.json',
    `\`${deployer}.token-pool\` is recorded as not deployed, and the node has it, published at height 52: remove its entry, then \`lucidc deps add ${deployer}.token-pool\` fetches it`]]);
  assert.equal(poolManifest.slice(deployedSince[0].range.start.offset, deployedSince[0].range.end.offset), 'false');
  assert.equal(readFileSync(join(pool.folder, 'lucid.json'), 'utf8'), poolManifest);
  for (const kind of ['interface', 'source']) rmSync(join(api, 'v2/contracts', kind, deployer, 'token-pool'));
  // Given to a call and not deployed (step 17i): the chain deployed the caller without it,
  // recorded as a value is, and the project built.
  const calling = project('calling');
  const callingAdded = run(['deps', 'add', `${deployer}.caller`, '--api', url], calling.folder);
  assert.equal(callingAdded.status, 0, callingAdded.stderr);
  assert.equal(callingAdded.stdout,
    `deps/${deployer}.caller.clar: ${deployer}.caller, published at height 51\n` +
    `${deployer}.vanished: not deployed, called by ${deployer}.caller: recorded in \`dependencies\`, not fetched\n`);
  assert.equal(readFileSync(join(calling.folder, 'lucid.json'), 'utf8'), calling.manifest.replace('  ]\n}', `  ],\n  "dependencies": [\n${entry('caller', 51)},\n` +
    `    { "name": "${deployer}.vanished", "deployed": false }\n  ]\n}`));
  const callingBuilt = run(['check', '--clarinet', clarinet], calling.folder);
  assert.equal(callingBuilt.status, 0, callingBuilt.stderr);
  // A dependency that names back the contract being built: the project rebuilds the vault, which
  // the token names; Clarinet is given the vault being built at its id, not the earlier one.
  const rebuilt = join(temporary, 'rebuilt');
  mkdirSync(rebuilt);
  const rebuiltManifest = '{\n  "epoch": "4.1",\n  "contracts": [\n    { "name": "vault", "source": "Vault.luc" }\n  ]\n}\n';
  writeFileSync(join(rebuilt, 'lucid.json'), rebuiltManifest);
  writeFileSync(join(rebuilt, 'Vault.luc'), `import token from '${deployer}.token;\n\ncontract Vault {\n    readonly fn known(): bool {\n        return token.is_known(contract.self);\n    }\n}\n`);
  const namedBack = run(['deps', 'add', `${deployer}.token`, '--api', url], rebuilt);
  assert.equal(namedBack.status, 0, namedBack.stderr);
  assert.match(readFileSync(join(rebuilt, 'lucid.json'), 'utf8'), new RegExp(`"name": "${deployer}\\.vault", "source"`));
  const vaultBuilt = run(['build', '--clarinet', clarinet], rebuilt);
  assert.equal(vaultBuilt.status, 0, vaultBuilt.stderr);
  const vm = await initSimnet(vaultBuilt.stdout.trim(), true);
  assert.deepEqual(vm.callReadOnlyFn('vault', 'known', [], vm.deployer).result, Cl.bool(true));
  assert.deepEqual(vm.callReadOnlyFn(`${deployer}.token`, 'is-known', [Cl.contractPrincipal(deployer, 'vault')], vm.deployer).result, Cl.bool(true));

  // The chain of the check (v0.18): each address that publishes funded as Clarinet's deployer, the
  // dependencies in the order of their heights. Dependencies written for this test, at addresses
  // that nobody holds (hashes of sentences), each in its own project: a vault whose code at
  // deployment pays 1 STX of its deployer into it; a pool that holds its token in a constant and
  // gives it to a trait parameter, which Clarinet's own order publishes before the token; a gate
  // that only its owner may deploy, which does not deploy, named in the error.
  const [payer, other, owner] = ['SP2DP6AHTRJD4JGPYYRDGWCACN4D3EV6SHWA94XCQ', 'SPHE524BZRASHMEBTJ2GE9127W930QAW3E0VTNAJ', 'SPW4P7SBWTYR7Q1C0KSWX3DGQ5WVRGZYJ4D0KGXZ'];
  const sip10 = "'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait";
  const offline = (name, dependencies, lucid) => {
    const folder = join(temporary, name);
    mkdirSync(join(folder, 'deps'), {recursive: true});
    const entries = dependencies.map(([id, , height]) => `    { "name": "${id}", "source": "deps/${id}.clar", "publish_height": ${height} }`);
    writeFileSync(join(folder, 'lucid.json'), `{\n  "epoch": "4.1",\n  "contracts": [\n    { "name": "reader", "source": "Reader.luc" }\n  ],\n  "dependencies": [\n${entries.join(',\n')}\n  ]\n}\n`);
    for (const [id, source] of dependencies) {
      writeFileSync(join(folder, `deps/${id}.clar`), source);
      writeFileSync(join(folder, `deps/${id}.json`), '{"epoch":"Epoch33","clarity_version":"Clarity3"}');
    }
    writeFileSync(join(folder, 'Reader.luc'), lucid);
    return run(['build', '--clarinet', clarinet], folder);
  };
  const vault = `${payer}.vault`;
  const paid = offline('paid', [[vault, ';; Seeds itself with 1 STX of its deployer at deployment.\n(define-read-only (reserve) (stx-get-balance (as-contract tx-sender)))\n(try! (stx-transfer? u1000000 tx-sender (as-contract tx-sender)))\n', 7]],
    `import vault from '${vault};\n\ncontract Reader {\n    readonly fn reserve(): uint {\n        return vault.reserve();\n    }\n}\n`);
  assert.equal(paid.status, 0, paid.stderr);
  // The generation keeps the plan of the check: the deployer of the vault holds what Clarinet's
  // deployer holds.
  const plan = readFileSync(join(dirname(paid.stdout.trim()), 'deployments/default.simnet-plan.yaml'), 'utf8');
  const wallet = (address, text) => text.match(new RegExp(`  - name: \\S+\\n    address: ${address}\\n    balance: "(\\d+)"\\n`))?.[1];
  assert.equal(wallet(payer, plan), wallet(deployer, plan));
  assert.equal(wallet(payer, plan), '100000000000000');
  const [assets, coin] = [`${other}.pool`, `${other}.token`];
  const coinSource = `;; A token that the pool takes as its asset.\n(impl-trait ${sip10})\n(define-fungible-token coin)\n` +
    '(define-public (transfer (amount uint) (from principal) (to principal) (memo (optional (buff 34)))) (ft-transfer? coin amount from to))\n' +
    '(define-read-only (get-name) (ok "Coin"))\n(define-read-only (get-symbol) (ok "C"))\n(define-read-only (get-decimals) (ok u0))\n' +
    '(define-read-only (get-balance (who principal)) (ok (ft-get-balance coin who)))\n(define-read-only (get-total-supply) (ok (ft-get-supply coin)))\n(define-read-only (get-token-uri) (ok none))\n';
  const poolSource = `;; Holds its asset in a constant, given to a trait parameter.\n(use-trait ft ${sip10})\n(define-constant ASSET '${coin})\n` +
    '(define-private (symbol-of (asset <ft>)) (contract-call? asset get-symbol))\n(define-public (symbol) (symbol-of ASSET))\n';
  const ordered = offline('ordered', [[assets, poolSource, 20], [coin, coinSource, 10]],
    `import pool from '${assets};\n\ncontract Reader {\n    public fn symbol(): Result<Ascii<32>, uint> {\n        return pool.symbol();\n    }\n}\n`);
  assert.equal(ordered.status, 0, ordered.stderr);
  const gate = `${payer}.gate`;
  const closed = offline('closed', [[gate, `;; Only its owner may deploy it.\n(define-read-only (open) true)\n(asserts! (is-eq tx-sender '${owner}) (err u7))\n`, 9]],
    `import gate from '${gate};\n\ncontract Reader {\n    readonly fn open(): bool {\n        return gate.open();\n    }\n}\n`);
  assert.equal(closed.status, 1);
  assert.ok(closed.stderr.includes(`deps/${gate}.clar:1:1: error: the dependency \`${gate}\` does not deploy in the chain of the check: its code at deployment exits with (err u7)\n`), closed.stderr);

  // A dependency file missing; curl missing.
  rmSync(join(closure.folder, `deps/${deployer}.price-feed.clar`));
  const missing = run(['check', '--clarinet', clarinet], closure.folder);
  assert.equal(missing.status, 1);
  assert.match(missing.stderr, new RegExp(`deps/${deployer}\\.price-feed\\.clar: missing; \`lucidc deps add ${deployer}\\.price-feed\` fetches the source and the interface of the deployed contract`));
  // A PATH with the tools that LUCIDC may be a script of (`bash`, `flock`), and no curl.
  const tools = join(temporary, 'tools');
  mkdirSync(tools);
  for (const tool of ['bash', 'flock']) {
    const found = spawnSync('sh', ['-c', `command -v ${tool}`], {encoding: 'utf8'}).stdout.trim();
    if (found) symlinkSync(found, join(tools, tool));
  }
  const noCurl = run(['deps', 'add', `${deployer}.price-feed`, '--api', url], refused.folder, {...process.env, PATH: tools});
  assert.equal(noCurl.stderr, 'lucidc: error: lucidc fetches with curl, which is not in the PATH: install it (macOS and Windows 10 or later ship it)\n');
  console.log('deps: a contract, a closure of 2 (the sBTC token left to the compiler), built offline · 5 refusals, nothing written · deps check: the same, then a source changed, then a height, at its place in the manifest · ' +
    'a contract never deployed recorded and built, reported once deployed; one given to a call recorded and built; a dependency that names back the contract built, built and run · ' +
    'the chain of the check: a dependency that pays at deployment built, its deployer funded in the plan kept; one published after a constant that names it, built; one that does not deploy, named · a missing file, curl missing');
} finally {
  rmSync(temporary, {recursive: true, force: true});
}
