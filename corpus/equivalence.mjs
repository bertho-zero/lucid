// Behavioural equivalence of the Clarity original and the Lucid port, in simnet.
// For each project: one simnet for the original, in its original epoch and Clarity version
// (reference), and one for the port, compiled for the only target of Lucid (Clarity 7,
// epoch 4.1); same calls in the same order; the ABI, each result, each event and the final
// STX balances are compared.
// ABI compared: public and readonly functions (names, parameters, types), maps, state
// variables, tokens — identical; private functions of the original (the port may add some);
// constants — type and value identical, name up to case and separator
// (ERR-NOT-FOUND, err-not-found and ERR_NOT_FOUND are taken as the same name).
// A suite may declare Clarinet `requirements` (published contracts, offline: those that the
// simnet of Clarinet 4.3.0 does not embed are seeded in .cache/requirements from deps/), and
// `assets: 'all'` to compare the final balances of every asset (fungible tokens included), not
// only STX. The suites of the Esbee DAO system are in esbee-bond-staker/scenarios.mjs.
// Usage: node equivalence.mjs [suite]   (LUCIDC=… to choose the compiler;
//        target/release/lucidc by default)
// PORTS=DIR replays the ports whose manifests are DIR/<project>/lucid.json instead of the corpus's
// (tests/import.mjs, the originals imported by `lucidc import`, v0.17); INTERFACES=DIR only
// deploys the originals of each suite and writes the interface of each one, DIR/<name>.json.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { initSimnet } from '@stacks/clarinet-sdk';
import { Cl, cvToString } from '@stacks/transactions';
import { esbeeSuites } from './esbee-bond-staker/scenarios.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const lucidc = resolve(process.env.LUCIDC || join(here, '..', 'target', 'release', 'lucidc'));
const simRoot = join(here, 'sim');
const helper = name => join(here, 'sim-helpers', name + '.clar');
const dep = name => join(here, 'deps', name + '.clar');

// Simnet timestamps depend on the clock: they are masked.
const mask = text => text.replace(/u1[6-9]\d{8}\b/g, 'uTIME');
const show = value => mask(cvToString(value));

// `requirements`: published contract → name of its source in deps/ (seeded in the cache, with its
// .json), or null for a contract that the simnet embeds.
function project(dir, contracts, version, requirements = {}) {
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(join(dir, 'contracts'), { recursive: true });
  mkdirSync(join(dir, 'settings'), { recursive: true });
  let toml = '[project]\nname = "corpus"\ncache_dir = "./.cache"\n';
  const ids = Object.keys(requirements);
  if (ids.length) {
    toml += 'requirements = [' + ids.map(id => `{ contract_id = '${id}' }`).join(', ') + ']\n';
    mkdirSync(join(dir, '.cache', 'requirements'), { recursive: true });
    for (const [id, name] of Object.entries(requirements)) {
      if (!name) continue;
      cpSync(dep(name), join(dir, '.cache', 'requirements', id + '.clar'));
      cpSync(join(here, 'deps', name + '.json'), join(dir, '.cache', 'requirements', id + '.json'));
    }
  }
  for (const [name, source] of contracts) {
    cpSync(source, join(dir, 'contracts', name + '.clar'));
    toml += `\n[contracts.${name}]\npath = "contracts/${name}.clar"\n` +
      (version ? `clarity_version = ${version.clarity}\nepoch = "${version.epoch}"\n` : 'epoch = "4.1"\n');
  }
  writeFileSync(join(dir, 'Clarinet.toml'), toml);
  writeFileSync(join(dir, 'settings', 'Devnet.toml'), readFileSync(join(here, 'Devnet.toml'), 'utf8'));
  return join(dir, 'Clarinet.toml');
}

// Constants of a Clarity source: name → text of the value, whitespace normalised.
function constants(file) {
  const text = readFileSync(file, 'utf8');
  const out = {};
  for (let i = 0; i < text.length; i++) {
    if (text[i] === '"') { for (i++; text[i] !== '"'; i++) if (text[i] === '\\') i++; continue; }
    if (text.startsWith(';;', i)) { i = text.indexOf('\n', i); if (i < 0) break; continue; }
    if (!text.startsWith('(define-constant', i)) continue;
    let depth = 0, j = i, body = '';
    for (; j < text.length; j++) {
      const c = text[j];
      if (c === '"') { const k = j; for (j++; text[j] !== '"'; j++) if (text[j] === '\\') j++; body += text.slice(k, j + 1); continue; }
      if (text.startsWith(';;', j)) { j = text.indexOf('\n', j) - 1; continue; }
      if (c === '(') depth++;
      if (c === ')' && --depth === 0) break;
      body += c;
    }
    const [, name, value] = /^\(define-constant\s+(\S+)\s+([^]*)$/.exec(body);
    out[name] = value.replace(/\s+/g, ' ').replace(/\( /g, '(').replace(/ \)/g, ')').trim();
    i = j;
  }
  return out;
}
const constName = name => name.toUpperCase().replace(/-/g, '_');

// `sources`: contract name → deployed Clarity file (for the value of the constants).
function abi(simnet, names, sources) {
  const interfaces = simnet.getContractsInterfaces();
  const out = {}, privates = {};
  for (const [id, face] of [...interfaces].sort()) {
    const name = id.split('.')[1];
    if (!names.includes(name)) continue;
    const byName = (a, b) => a.name < b.name ? -1 : 1;
    const values = constants(sources[name]);
    out[name] = {
      functions: face.functions.filter(f => f.access !== 'private').sort(byName),
      maps: [...face.maps].sort(byName),
      variables: face.variables.filter(v => v.access === 'variable').sort(byName),
      constants: face.variables.filter(v => v.access === 'constant')
        .map(v => { assert.ok(values[v.name], `value of the constant ${name}.${v.name} not found in ${sources[name]}`);
          return { name: constName(v.name), type: v.type, value: values[v.name] }; }).sort(byName),
      fts: face.fungible_tokens, nfts: face.non_fungible_tokens,
    };
    privates[name] = Object.fromEntries(face.functions.filter(f => f.access === 'private').map(f => [f.name, JSON.stringify(f)]));
  }
  return { text: JSON.stringify(out, null, 1), privates, count: Object.values(out).reduce((n, c) => n + c.constants.length, 0) };
}

async function play(manifest, scenario, assets) {
  const simnet = await initSimnet(manifest, true, { trackCosts: true, trackCoverage: false });
  const accounts = simnet.getAccounts();
  const who = name => accounts.get(name);
  const log = [];
  const cost = { runtime: 0, calls: 0 };
  const api = {
    who, deployer: simnet.deployer,
    contract: name => Cl.contractPrincipal(simnet.deployer, name),
    pub(contract, fn, args, sender) {
      const r = simnet.callPublicFn(contract, fn, args, who(sender) ?? sender);
      if (r.costs) { cost.runtime += Number(r.costs.total.runtime); cost.calls++; }
      log.push(`${sender} ${contract}.${fn} => ${show(r.result)} | ` +
        r.events.map(e => e.event + ':' + mask(JSON.stringify(e.data, (k, v) => k === 'raw_value' ? undefined : (v?.type !== undefined && k === 'value' ? show(v) : v)))).join(' ; '));
      return r;
    },
    ro(contract, fn, args, sender) {
      const r = simnet.callReadOnlyFn(contract, fn, args, who(sender) ?? sender);
      log.push(`${sender} ${contract}.${fn} -> ${show(r.result)}`);
      return r;
    },
    burn: n => { simnet.mineEmptyBurnBlocks(n); },
    burnTo: height => { if (height > simnet.burnBlockHeight) simnet.mineEmptyBurnBlocks(height - simnet.burnBlockHeight); },
    burnHeight: () => simnet.burnBlockHeight,
    blocks: n => { simnet.mineEmptyBlocks(n); },
    fund(amount, to, sender) { simnet.transferSTX(amount, to, who(sender)); },
    skip(label) { log.push('~ ' + label); },
  };
  scenario(api);
  const balances = asset => [...(simnet.getAssetsMap().get(asset) ?? new Map())].sort().map(([k, v]) => `${k}=${v}`).join(' ');
  for (const asset of assets === 'all' ? [...simnet.getAssetsMap().keys()].sort() : ['STX']) log.push(`${asset === 'STX' ? '' : 'ASSET '}${asset} ${balances(asset)}`);
  return { simnet, log, cost };
}

const u = Cl.uint, p = Cl.principal, none = Cl.none(), some = Cl.some, buff = Cl.bufferFromAscii;

const suites = [
  {
    name: 'stx-defi', ported: ['stx-defi'],
    original: { 'stx-defi': 'stx-defi/original.clar' }, version: { clarity: 4, epoch: '3.3' },
    scenario(t) {
      t.ro('stx-defi', 'get-balance', [], 'wallet_1');
      t.ro('stx-defi', 'get-balance-by-sender', [], 'wallet_1');
      t.pub('stx-defi', 'deposit', [u(1_000_000)], 'wallet_1');
      t.pub('stx-defi', 'deposit', [u(250_000)], 'wallet_1');
      t.pub('stx-defi', 'deposit', [u(3_000_000)], 'wallet_2');
      t.ro('stx-defi', 'get-balance', [], 'wallet_1');
      t.ro('stx-defi', 'get-balance-by-sender', [], 'wallet_1');
      t.ro('stx-defi', 'get-amount-owed', [], 'wallet_1');
      t.pub('stx-defi', 'borrow', [u(700_000)], 'wallet_1');   // > 50 %: u300
      t.pub('stx-defi', 'borrow', [u(600_000)], 'wallet_1');
      t.pub('stx-defi', 'borrow', [u(1)], 'wallet_3');          // no deposit: u300
      t.burn(25);
      t.ro('stx-defi', 'get-amount-owed', [], 'wallet_1');
      t.pub('stx-defi', 'repay', [u(9_999_999)], 'wallet_1');  // too much: u200
      t.pub('stx-defi', 'repay', [u(100_000)], 'wallet_1');
      t.burn(10);
      t.ro('stx-defi', 'get-amount-owed', [], 'wallet_1');
      t.pub('stx-defi', 'repay', [u(400_000)], 'wallet_1');
      t.pub('stx-defi', 'claim-yield', [], 'wallet_2');
      t.pub('stx-defi', 'claim-yield', [], 'wallet_1');
      t.pub('stx-defi', 'claim-yield', [], 'wallet_3');
      t.pub('stx-defi', 'repay', [u(0)], 'wallet_4');
      t.pub('stx-defi', 'deposit', [u(0)], 'wallet_4');         // zero transfer: STX error u3
      t.ro('stx-defi', 'get-amount-owed', [], 'wallet_1');
    },
  },
  {
    name: 'send-many', ported: ['send-many'],
    original: { 'send-many': 'send-many/original.clar' }, version: { clarity: 4, epoch: '3.3' },
    scenario(t) {
      const pay = (to, ustx) => Cl.tuple({ to: p(t.who(to)), ustx: u(ustx) });
      t.pub('send-many', 'send-many', [Cl.list([])], 'wallet_1');
      t.pub('send-many', 'send-many', [Cl.list([pay('wallet_2', 10), pay('wallet_3', 20), pay('wallet_2', 30)])], 'wallet_1');
      t.pub('send-many', 'send-many', [Cl.list([pay('wallet_2', 10), pay('wallet_3', 0), pay('wallet_4', 30)])], 'wallet_1'); // u3
      t.pub('send-many', 'send-many', [Cl.list([pay('wallet_1', 10)])], 'wallet_1');                                            // u2
    },
  },
  {
    name: 'megapont-nft', ported: ['megapont-ape-club-nft'],
    original: { 'megapont-ape-club-nft': 'megapont-nft/original.clar' }, version: { clarity: 2, epoch: '2.5' },
    deps: ['nft-trait', 'commission-trait'], helpers: ['commission-free', 'commission-other'],
    scenario(t) {
      const nft = 'megapont-ape-club-nft', free = t.contract('commission-free'), other = t.contract('commission-other');
      const w = n => p(t.who('wallet_' + n));
      t.pub(nft, 'mint', [w(2)], 'wallet_1');                   // no mint address declared: u401
      t.pub(nft, 'set-mint-address', [], 'wallet_1');
      t.pub(nft, 'set-mint-address', [], 'wallet_2');          // only once: u506
      t.pub(nft, 'mint', [w(2)], 'wallet_2');                   // u401
      t.pub(nft, 'mint', [w(2)], 'wallet_1');
      t.pub(nft, 'mint', [w(2)], 'wallet_1');
      t.pub(nft, 'mint', [w(3)], 'wallet_1');
      t.ro(nft, 'get-last-token-id', [], 'wallet_1');
      t.ro(nft, 'get-balance', [w(2)], 'wallet_1');
      t.ro(nft, 'get-owner', [u(1)], 'wallet_1');
      t.ro(nft, 'get-owner', [u(9)], 'wallet_1');
      t.ro(nft, 'get-token-uri', [u(1)], 'wallet_1');
      t.ro(nft, 'get-contract-uri', [], 'wallet_1');
      t.pub(nft, 'transfer', [u(1), w(2), w(4)], 'wallet_3');   // u401
      t.pub(nft, 'transfer', [u(1), w(2), w(4)], 'wallet_2');
      t.pub(nft, 'transfer', [u(3), w(2), w(4)], 'wallet_2');   // not the holder: NFT error u1
      t.pub(nft, 'list-in-ustx', [u(2), u(5_000_000), free], 'wallet_3'); // u401
      t.pub(nft, 'list-in-ustx', [u(2), u(5_000_000), free], 'wallet_2');
      t.ro(nft, 'get-listing-in-ustx', [u(2)], 'wallet_1');
      t.pub(nft, 'transfer', [u(2), w(2), w(4)], 'wallet_2');   // listed for sale: u507
      t.pub(nft, 'buy-in-ustx', [u(2), other], 'wallet_5');     // u301
      t.pub(nft, 'buy-in-ustx', [u(2), free], 'wallet_5');
      t.pub(nft, 'buy-in-ustx', [u(2), free], 'wallet_6');      // no longer for sale: u507
      t.pub(nft, 'buy-in-ustx', [u(77), free], 'wallet_6');     // u404
      t.pub(nft, 'list-in-ustx', [u(3), u(1), free], 'wallet_3');
      t.pub(nft, 'unlist-in-ustx', [u(3)], 'wallet_2');         // u401
      t.pub(nft, 'unlist-in-ustx', [u(3)], 'wallet_3');
      t.ro(nft, 'get-listing-in-ustx', [u(3)], 'wallet_1');
      t.pub(nft, 'set-base-uri', [Cl.stringAscii('ipfs://x/{id}')], 'wallet_1'); // u401
      t.pub(nft, 'set-base-uri', [Cl.stringAscii('ipfs://x/{id}')], 'deployer');
      t.pub(nft, 'freeze-metadata', [], 'wallet_1');            // u401
      t.pub(nft, 'freeze-metadata', [], 'deployer');
      t.pub(nft, 'set-base-uri', [Cl.stringAscii('ipfs://y/{id}')], 'deployer'); // u505
      t.ro(nft, 'get-token-uri', [u(1)], 'wallet_1');
      for (const n of [2, 3, 4, 5]) t.ro(nft, 'get-balance', [w(n)], 'wallet_1');
    },
  },
  {
    name: 'bns-zonefile-resolver', ported: ['zonefile-resolver'],
    original: { 'zonefile-resolver': 'bns-zonefile-resolver/original.clar' }, version: { clarity: 2, epoch: '2.5' },
    deps: ['BNS-V2'],
    scenario(t) {
      const r = 'zonefile-resolver', w = n => p(t.who('wallet_' + n));
      const open = buff('btc'), managed = buff('app'), alice = buff('alice'), bob = buff('bob');
      const zone = text => some(Cl.bufferFromAscii(text));
      t.pub(r, 'update-zonefile', [alice, open, zone('z0')], 'wallet_1');       // unknown namespace: u113 propagated
      t.pub('BNS-V2', 'stub-set-namespace', [open, none, w(7), u(1000)], 'deployer');
      t.pub('BNS-V2', 'stub-set-namespace', [managed, some(w(8)), w(7), u(0)], 'deployer');
      t.pub(r, 'update-zonefile', [alice, open, zone('z0')], 'wallet_1');       // unknown name: u102
      t.pub('BNS-V2', 'stub-set-name', [alice, open, w(1), u(100_000)], 'deployer');
      t.pub('BNS-V2', 'stub-set-name', [bob, managed, w(2), u(0)], 'deployer');
      t.ro(r, 'resolve-name', [alice, open], 'wallet_1');                       // no zonefile: u101
      t.pub(r, 'update-zonefile', [alice, open, zone('z1')], 'wallet_2');       // u100
      t.pub(r, 'update-zonefile', [alice, open, zone('z1')], 'wallet_1');
      t.ro(r, 'resolve-name', [alice, open], 'wallet_3');
      t.pub(r, 'update-zonefile', [bob, managed, zone('zb')], 'wallet_2');      // managed, not the manager: u100
      t.pub(r, 'update-zonefile', [bob, managed, zone('zb')], 'wallet_8');
      t.ro(r, 'resolve-name', [bob, managed], 'wallet_3');
      t.pub('BNS-V2', 'stub-set-name', [alice, open, w(4), u(100_000)], 'deployer'); // the name changes hands
      t.ro(r, 'resolve-name', [alice, open], 'wallet_3');                       // different owners: none
      t.pub(r, 'revoke-name', [alice, open], 'wallet_1');                       // u100
      t.pub(r, 'revoke-name', [alice, open], 'wallet_7');                       // import principal
      t.ro(r, 'resolve-name', [alice, open], 'wallet_3');                       // u104
      t.pub(r, 'update-zonefile', [alice, open, none], 'wallet_4');             // revoked: u104
      t.pub(r, 'revoke-name', [bob, managed], 'wallet_2');                      // u100
      t.pub(r, 'revoke-name', [bob, managed], 'wallet_8');
      t.pub('BNS-V2', 'stub-set-name', [buff('old'), open, w(5), u(1)], 'deployer');
      t.burn(5100);
      t.pub(r, 'update-zonefile', [buff('old'), open, zone('zo')], 'wallet_5'); // past the deadline: u106
      t.ro(r, 'resolve-name', [buff('nobody'), open], 'wallet_3');              // u102
    },
  },
  {
    name: 'executor-dao', ported: ['executor-dao'],
    original: { 'executor-dao': 'executor-dao/original.clar' }, version: { clarity: 2, epoch: '2.5' },
    deps: ['proposal-trait', 'extension-trait'], helpers: ['edp-bootstrap', 'edp-second', 'test-extension'],
    scenario(t) {
      const dao = 'executor-dao', boot = t.contract('edp-bootstrap'), second = t.contract('edp-second'), ext = t.contract('test-extension');
      const w = n => p(t.who('wallet_' + n));
      t.ro(dao, 'is-extension', [ext], 'wallet_1');
      t.ro(dao, 'executed-at', [boot], 'wallet_1');
      t.pub(dao, 'construct', [boot], 'wallet_1');                          // u1000
      t.pub(dao, 'execute', [boot, w(1)], 'wallet_1');                      // u1000
      t.pub(dao, 'set-extension', [w(1), Cl.bool(true)], 'wallet_1');       // u1000
      t.pub('test-extension', 'run', [second], 'wallet_1');                 // extension not enabled yet: u1000
      t.pub(dao, 'construct', [boot], 'deployer');
      t.pub(dao, 'construct', [boot], 'deployer');                          // the executive has changed: u1000
      t.ro(dao, 'is-extension', [ext], 'wallet_1');
      t.ro(dao, 'is-extension', [t.contract('extension-trait')], 'wallet_1');
      // The block height differs between epochs 2.5 and 4.1: only its presence is compared.
      const at = t.ro(dao, 'executed-at', [boot], 'wallet_1');
      t.pub('test-extension', 'run', [second], 'wallet_2');
      t.pub('test-extension', 'run', [second], 'wallet_2');                 // already executed: u1001
      t.pub('test-extension', 'run', [boot], 'wallet_2');                   // u1001
      t.pub('test-extension', 'request', [ext], 'wallet_3');
      t.pub(dao, 'request-extension-callback', [ext, Cl.bufferFromHex('00')], 'wallet_3'); // u1002
      t.pub(dao, 'set-extensions', [Cl.list([Cl.tuple({ extension: w(1), enabled: Cl.bool(true) })])], 'wallet_1'); // u1000
    },
    normalise: line => line.replace(/executed-at -> \(some u\d+\)/, 'executed-at -> (some uHEIGHT)'),
  },
  {
    name: 'zest-dao', ported: ['dao-executor', 'dao-multisig', 'dao-treasury'],
    original: {
      'dao-executor': 'zest-dao-executor/original.clar', 'dao-multisig': 'zest-dao-multisig/original.clar',
      'dao-treasury': 'zest-dao-treasury/original.clar',
    },
    version: { clarity: 6, epoch: '4.0' },
    deps: ['dao-traits', 'ft-trait', 'wstx'],
    helpers: ['proposal-add-signer', 'proposal-withdraw', 'proposal-governance', 'proposal-bad'],
    scenario(t) {
      const ms = 'dao-multisig', ex = 'dao-executor', w = n => p(t.who('wallet_' + n));
      const c = t.contract, yes = Cl.bool(true), no = Cl.bool(false);
      const signers = Cl.list([w(1), w(2), w(3)]);
      t.pub(ms, 'init', [signers, u(2)], 'wallet_1');                       // not the deployer: u100003
      t.pub(ms, 'init', [signers, u(4)], 'deployer');                       // threshold > signers: u100003
      t.pub(ms, 'init', [signers, u(2)], 'deployer');
      t.pub(ms, 'init', [signers, u(2)], 'deployer');                       // already done: u100003
      t.pub(ex, 'init', [c(ms)], 'wallet_1');                               // u200002
      t.pub(ex, 'init', [c(ms)], 'deployer');
      t.pub(ex, 'init', [c(ms)], 'deployer');                               // u200002
      t.ro(ex, 'get-impl', [], 'wallet_1');
      t.pub(ex, 'set-impl', [w(1)], 'wallet_1');                            // u200001
      t.pub(ex, 'execute-proposal', [c('proposal-add-signer')], 'wallet_1'); // u200001
      for (const fn of ['get-threshold', 'get-signer-count', 'get-nonce', 'get-pending-impl-update']) t.ro(ms, fn, [], 'wallet_1');
      t.ro(ms, 'is-signer', [w(1)], 'wallet_1');
      t.ro(ms, 'is-signer', [w(5)], 'wallet_1');
      t.pub(ms, 'add-signer', [w(5)], 'wallet_1');                          // u100001
      t.pub(ms, 'propose', [c('proposal-add-signer'), yes], 'wallet_5');    // u100002
      t.pub(ms, 'propose', [c('proposal-add-signer'), yes], 'wallet_1');    // id 0, urgent
      t.pub(ms, 'propose', [c('proposal-withdraw'), no], 'wallet_2');       // id 1, with a delay
      t.pub(ms, 'propose', [c('proposal-governance'), yes], 'wallet_3');    // id 2
      t.pub(ms, 'propose', [c('proposal-bad'), yes], 'wallet_3');           // id 3
      t.ro(ms, 'get-proposal', [u(0)], 'wallet_1');
      t.ro(ms, 'get-proposal', [u(9)], 'wallet_1');
      t.ro(ms, 'get-approval-count', [u(0)], 'wallet_1');
      t.ro(ms, 'get-approval-count', [u(9)], 'wallet_1');
      t.ro(ms, 'has-approved', [w(1), u(0)], 'wallet_1');
      t.ro(ms, 'has-approved', [w(2), u(0)], 'wallet_1');
      t.pub(ms, 'execute', [u(0), c('proposal-add-signer')], 'wallet_1');   // 1 approval < 2: u100004
      t.pub(ms, 'approve', [u(0)], 'wallet_1');                             // already approved: u100004
      t.pub(ms, 'approve', [u(0)], 'wallet_5');                             // u100002
      t.pub(ms, 'approve', [u(0)], 'wallet_2');
      t.ro(ms, 'get-approval-count', [u(0)], 'wallet_1');
      t.pub(ms, 'execute', [u(0), c('proposal-withdraw')], 'wallet_1');     // wrong script: u100004
      t.pub(ms, 'execute', [u(0), c('proposal-add-signer')], 'wallet_5');   // u100002
      t.pub(ms, 'execute', [u(0), c('proposal-add-signer')], 'wallet_1');
      t.pub(ms, 'execute', [u(0), c('proposal-add-signer')], 'wallet_1');   // already executed: u100004
      t.ro(ms, 'get-signer-count', [], 'wallet_1');
      t.ro(ms, 'is-signer', [c('wstx')], 'wallet_1');
      t.ro(ms, 'get-proposal', [u(0)], 'wallet_1');
      // Treasury: proposal with a delay, first too early, then after 1 day.
      t.fund(10_000, `${t.deployer}.dao-treasury`, 'wallet_7');
      t.pub('dao-treasury', 'withdraw', [c('wstx'), u(1), w(1)], 'wallet_1'); // u300001
      t.pub(ms, 'approve', [u(1)], 'wallet_3');
      t.pub(ms, 'execute', [u(1), c('proposal-withdraw')], 'wallet_2');     // not ripe: u100004
      t.pub(ms, 'approve', [u(2)], 'wallet_1');
      t.pub(ms, 'execute', [u(2), c('proposal-governance')], 'wallet_1');   // threshold 3, duration, schedule, signer removal, cancellation
      for (const fn of ['get-threshold', 'get-signer-count', 'get-pending-impl-update']) t.ro(ms, fn, [], 'wallet_1');
      t.pub(ms, 'approve', [u(3)], 'wallet_1');
      t.pub(ms, 'approve', [u(3)], 'wallet_2');
      t.pub(ms, 'execute', [u(3), c('proposal-bad')], 'wallet_1');          // threshold 99 refused: u100003, everything rolled back
      t.ro(ms, 'get-proposal', [u(3)], 'wallet_1');
      t.pub(ms, 'approve', [u(1)], 'wallet_1');
      t.blocks(900);
      t.pub(ms, 'execute', [u(1), c('proposal-withdraw')], 'wallet_2');
      t.pub(ms, 'execute-impl-update', [], 'wallet_1');                     // nothing scheduled: u100004
      t.pub(ms, 'cancel-impl-update', [], 'wallet_1');                      // u100001
      t.pub(ms, 'approve', [u(77)], 'wallet_1');                            // unknown proposal: VM abort
    },
  },
  ...esbeeSuites,
];

let failed = 0;
const builds = {};
const only = process.argv[2];
const ports = process.env.PORTS ? resolve(process.env.PORTS) : here;
const interfaces = process.env.INTERFACES ? resolve(process.env.INTERFACES) : null;
for (const suite of suites) {
  if (only && suite.name !== only) continue;
  const base = join(simRoot, suite.name);
  const extra = [...(suite.deps ?? []).map(n => [n, dep(n)]), ...(suite.helpers ?? []).map(n => [n, helper(n)])];
  const origFiles = Object.fromEntries(Object.entries(suite.original).map(([n, f]) => [n, join(here, f)]));
  const orig = project(join(base, 'orig'), [...extra, ...Object.entries(origFiles)], suite.version, suite.requirements);
  if (interfaces) {
    const simnet = await initSimnet(orig, true, { trackCosts: false, trackCoverage: false });
    mkdirSync(interfaces, { recursive: true });
    for (const [id, face] of simnet.getContractsInterfaces()) {
      const name = id.split('.')[1];
      if (id.startsWith(simnet.deployer + '.') && suite.ported.includes(name)) writeFileSync(join(interfaces, name + '.json'), JSON.stringify(face));
    }
    continue;
  }
  const safe = async manifest => {
    try { return await play(manifest, t => suite.scenario(new Proxy(t, { get: (o, k) => typeof o[k] !== 'function' ? o[k] : (...a) => {
      try { return o[k](...a); } catch (e) { o.skip('VM abort: ' + String(e.message ?? e).split('\n')[0].replace(/^.*?(Runtime|Unwrap|Arithmetic)/, '$1').slice(0, 80)); }
    } })), suite.assets); } catch (e) { console.error(e); throw e; }
  };
  const norm = lines => lines.map(suite.normalise ?? (x => x));
  const a = await safe(orig), la = norm(a.log);
  const abiA = abi(a.simnet, suite.ported, origFiles);
  writeFileSync(join(base, 'trace.txt'), la.join('\n') + '\n');
  const errs = la.filter(l => /=> \(err/.test(l)).length, oks = la.filter(l => /=> \(ok/.test(l)).length;
  // Port: compiled by lucidc build for Clarity 7 (epoch 4.1), then replayed with the same test contracts.
  {
    const epoch = '4.1';
    const manifestFile = join(ports, suite.project ?? suite.name, 'lucid.json');
    const built = builds[manifestFile] ??= execFileSync(lucidc, ['build', '--manifest', manifestFile, '--epoch', epoch], { encoding: 'utf8' }).trim();
    const portFiles = Object.fromEntries(suite.ported.map(n => [n, join(dirname(built), 'contracts', n + '.clar')]));
    const port = project(join(base, 'port-' + epoch), [...extra, ...Object.entries(portFiles)], { clarity: 7, epoch }, suite.requirements);
    const b = await safe(port), lb = norm(b.log);
    let ok = true;
    const abiB = abi(b.simnet, suite.ported, portFiles);
    const sameAbi = abiA.text === abiB.text;
    if (!sameAbi) { ok = false; console.log(`ABI differs for ${suite.name} (${epoch}): see sim/${suite.name}/abi-*.json`); writeFileSync(join(base, 'abi-orig.json'), abiA.text); writeFileSync(join(base, 'abi-port.json'), abiB.text); }
    // Private functions: those of the original must be found identical; the port may add some.
    let nPriv = 0; const added = [];
    for (const c of suite.ported) {
      for (const [fn, sig] of Object.entries(abiA.privates[c])) {
        nPriv++;
        if (abiB.privates[c][fn] !== sig) { ok = false; console.log(`  private function ${c}.${fn}: ${abiB.privates[c][fn] ?? 'missing from the port'}\n    original: ${sig}`); }
      }
      added.push(...Object.keys(abiB.privates[c]).filter(fn => !(fn in abiA.privates[c])));
    }
    for (let i = 0; i < Math.max(la.length, lb.length); i++) {
      if (la[i] !== lb[i]) { ok = false; console.log(`  step ${i}\n    original: ${la[i]}\n    port:     ${lb[i]}`); }
    }
    console.log(`${ok ? 'IDENTICAL' : 'DIVERGENT'}  ${suite.name} @ ${epoch}: ${la.filter(l => !/^(STX|ASSET) /.test(l)).length} steps (${oks} ok, ${errs} err), ABI ${sameAbi ? 'identical' : 'different'}` +
      ` (${abiA.count} constants, ${nPriv} original private functions${added.length ? ', added: ' + added.join(' ') : ''})`);
    if (a.cost.calls) console.log(`           cumulated runtime cost of the ${a.cost.calls} public calls: original ${a.cost.runtime}, port ${b.cost.runtime} (${((b.cost.runtime / a.cost.runtime - 1) * 100).toFixed(1)} %)`);
    if (!ok) failed++;
  }
}
process.exit(failed ? 1 : 0);
