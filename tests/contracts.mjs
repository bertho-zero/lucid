// The contracts that Clarinet resolves without any declaration (v0.15, step 15a-2): the 14 boot
// contracts, at the mainnet and at the testnet boot address, and the 3 sBTC contracts it embeds.
// src/contracts.json holds their interfaces as the Clarinet SDK of package.json gives them, and
// the compiler reads them when a source calls one: the public and read-only functions with their
// parameters and results, the tokens, the traits (read from `define-trait`, in the same grammar),
// the epoch and the version of Clarity. Names and types only: no code and no comment of the
// contracts, whose sources are under the GPL-3.0.
//
// Usage: node contracts.mjs            compares src/contracts.json with what the SDK gives
//        node contracts.mjs --write    writes it
// The SDK answers offline: its simnet embeds these contracts.
import assert from 'node:assert/strict';
import {mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {initSimnet} from '@stacks/clarinet-sdk';

const here = dirname(fileURLToPath(import.meta.url));
const table = resolve(here, '..', 'src', 'contracts.json');
const BOOT = ['SP000000000000000000002Q6VF78', 'ST000000000000000000002AMW42H'];
const SBTC = 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4';
const BOOT_NAMES = ['bns', 'cost-voting', 'costs', 'costs-2', 'costs-3', 'costs-4', 'lockup', 'pox',
  'pox-2', 'pox-3', 'pox-4', 'pox-5', 'signers', 'signers-voting'];
const SBTC_NAMES = ['sbtc-deposit', 'sbtc-registry', 'sbtc-token'];
const sdk = JSON.parse(readFileSync(join(here, 'node_modules', '@stacks', 'clarinet-sdk', 'package.json'), 'utf8')).version;

// The S-expressions of a Clarity source, comments and strings left out.
function forms(source) {
  const tokens = [];
  const re = /;;[^\n]*|"(?:\\.|[^"\\])*"|u"(?:\\.|[^"\\])*"|[()]|[^\s()";]+/g;
  for (const [t] of source.matchAll(re)) if (!t.startsWith(';;')) tokens.push(t);
  let i = 0;
  const read = () => {
    const t = tokens[i++];
    if (t !== '(') return t;
    const items = [];
    while (tokens[i] !== ')') {
      assert.ok(i < tokens.length, 'unbalanced source');
      items.push(read());
    }
    i++;
    return items;
  };
  const out = [];
  while (i < tokens.length) out.push(read());
  return out;
}
// A Clarity type in the grammar of a contract interface.
function type(t) {
  if (typeof t === 'string') {
    const atom = {int: 'int128', uint: 'uint128', bool: 'bool', principal: 'principal'}[t];
    if (atom) return atom;
    assert.match(t, /^<[^<>]+>$/, `type ${t}`);
    return 'trait_reference';
  }
  const [head, ...args] = t;
  switch (head) {
    case 'buff': return {buffer: {length: Number(args[0])}};
    case 'string-ascii': return {'string-ascii': {length: Number(args[0])}};
    case 'string-utf8': return {'string-utf8': {length: Number(args[0])}};
    case 'optional': return {optional: type(args[0])};
    case 'response': return {response: {ok: type(args[0]), error: type(args[1])}};
    case 'list': return {list: {type: type(args[1]), length: Number(args[0])}};
    case 'tuple': return {tuple: args.map(([name, t]) => ({name, type: type(t)})).sort((a, b) => a.name < b.name ? -1 : 1)};
  }
  assert.fail(`type ${JSON.stringify(t)}`);
}
// The traits a source defines, each method with its parameters, unnamed as Clarity has them, and
// its result.
function traits(source) {
  return forms(source).filter(f => Array.isArray(f) && f[0] === 'define-trait').map(([, name, methods]) => ({
    name,
    functions: methods.map(([method, args, result]) => ({
      name: method,
      args: args.map(a => ({type: type(a)})),
      outputs: {type: type(result)},
    })),
  }));
}
// What the compiler keeps of an interface: the functions a caller can call, and the rest of what
// the interface says of the contract but its variables and maps.
function kept(face, source) {
  return {
    epoch: face.epoch,
    clarity_version: face.clarity_version,
    fungible_tokens: face.fungible_tokens,
    non_fungible_tokens: face.non_fungible_tokens,
    traits: traits(source),
    functions: face.functions.filter(f => f.access !== 'private'),
  };
}

const project = mkdtempSync(join(tmpdir(), 'lucid known contracts '));
let generated;
try {
  writeFileSync(join(project, 'Clarinet.toml'), '[project]\nname = "known-contracts"\n');
  mkdirSync(join(project, 'settings'));
  // The simnet wants a deployer: the accounts of the devnet, which the corpus uses too.
  writeFileSync(join(project, 'settings', 'Devnet.toml'), readFileSync(resolve(here, '..', 'corpus', 'Devnet.toml'), 'utf8'));
  const simnet = await initSimnet(join(project, 'Clarinet.toml'), true);
  const faces = simnet.getContractsInterfaces();
  const ids = [...faces.keys()].sort();
  assert.deepEqual(ids, [...BOOT.flatMap(a => BOOT_NAMES.map(n => `${a}.${n}`)), ...SBTC_NAMES.map(n => `${SBTC}.${n}`)].sort(),
    'the contracts that the simnet of an empty project knows');
  const lines = [
    '{',
    `"generator": ${JSON.stringify(`tests/contracts.mjs, from @stacks/clarinet-sdk ${sdk}`)},`,
    `"boot": ${JSON.stringify(BOOT)},`,
    '"contracts": {',
  ];
  const entries = [];
  for (const name of BOOT_NAMES) {
    const [main, test] = BOOT.map(a => kept(faces.get(`${a}.${name}`), simnet.getContractSource(`${a}.${name}`)));
    // A boot contract has one interface at both addresses: one entry serves both.
    assert.deepEqual(test, main, name);
    entries.push([name, main]);
  }
  for (const name of SBTC_NAMES) {
    const id = `${SBTC}.${name}`;
    entries.push([id, kept(faces.get(id), simnet.getContractSource(id))]);
  }
  // One contract per line: the compiler finds a line by its name and reads that line only.
  entries.forEach(([key, value], i) => lines.push(`${JSON.stringify(key)}: ${JSON.stringify(value)}${i + 1 < entries.length ? ',' : ''}`));
  lines.push('}', '}', '');
  generated = lines.join('\n');
  const functions = entries.reduce((n, [, v]) => n + v.functions.length, 0);
  const traitCount = entries.reduce((n, [, v]) => n + v.traits.length, 0);
  if (process.argv[2] === '--write') writeFileSync(table, generated);
  else assert.equal(readFileSync(table, 'utf8'), generated, 'src/contracts.json is not what the SDK gives: node tests/contracts.mjs --write');
  console.log(`contracts known to the compiler: ${BOOT_NAMES.length} boot contracts at ${BOOT.length} addresses and ${SBTC_NAMES.length} sBTC contracts · ${functions} functions, ${traitCount} trait${traitCount === 1 ? "" : "s"} · @stacks/clarinet-sdk ${sdk} · ${generated.length} bytes`);
} finally {
  rmSync(project, {recursive: true, force: true});
}
