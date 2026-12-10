// Concordance oracle of the type checker: for each Lucid contract validated by Clarinet, the
// types the type checker inferred for the interface (public, readonly and private functions,
// constants, state variables, maps, tokens) are compared with those of Clarinet's
// `contract interface`.
//
//   LUCID_ORACLE=FOLDER lucidc …      each successful compilation leaves in FOLDER its validated
//                                     Clarinet workspace and lucid-interfaces.json (src/main.rs)
//   node oracle.mjs FOLDER            compares all the records of FOLDER
//   node oracle.mjs --run [FOLDER] -- command…
//                                     runs the command with LUCID_ORACLE (FOLDER emptied, or a
//                                     temporary folder), compares, and requires that every
//                                     compilable .luc of the repository has been seen
//
// `npm test` uses the second form around all the suites: every Lucid program the suites
// compile (examples/, tests/**/*.luc, cases written in the suites, coverage matrix, corpus/)
// goes through the oracle. Any mismatch is a failure.
//
// A type that the type checker leaves to Clarinet is written {"unknown": bound}: it must stay
// compatible with its bound, and it is counted apart ("bounded").
//
// The simnet cannot deploy a function body nested beyond its limit (`Failed to deserialize
// vm.Value`, docs/control-flow.md, "Depth of the produced Clarity"), which `clarinet check`
// accepts: such a workspace is not compared, and it is accepted only when the compiler
// reported those functions (`deep` in the record, warning `deep-nesting`); it is counted apart.
//
// `initSimnet` computes its own plan of deployment, and a dependency may deploy only in the chain
// of the check (v0.18), whose publishers lucidc funds and whose order it edits: a workspace that
// `initSimnet` cannot deploy is deployed by the plan that lucidc kept, replayed in an empty
// session.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync} from 'node:fs';
import {dirname, join, relative, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {getSDK, initSimnet} from '@stacks/clarinet-sdk';
import {temporaryFolder} from './temporary.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
let folder;
const running = args[0] === '--run';
if (running) {
  // node oracle.mjs --run [FOLDER] -- command…; without FOLDER, a temporary folder.
  const split = args.indexOf('--');
  assert.ok((split === 1 || split === 2) && args.length > split + 1, 'Usage: node oracle.mjs --run [FOLDER] -- command…');
  if (split === 2) {
    folder = resolve(args[1]);
    rmSync(folder, {recursive: true, force: true});
    mkdirSync(folder, {recursive: true});
  } else {
    folder = temporaryFolder('lucid-oracle-');  // removed at exit, a failed run included
  }
  const run = spawnSync(args[split + 1], args.slice(split + 2), {stdio: 'inherit', env: {...process.env, LUCID_ORACLE: folder}});
  if (run.status !== 0) process.exit(run.status ?? 1);
} else {
  assert.equal(args.length, 1, 'Usage: node oracle.mjs FOLDER | node oracle.mjs --run [FOLDER] -- command…');
  folder = resolve(args[0]);
}

const show = type => JSON.stringify(type);
const sorted = fields => [...fields].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
// Exact equality, except where the type checker wrote {"unknown": …}. Returns the number of bounded types.
function same(mine, real, where) {
  if (mine !== null && typeof mine === 'object' && 'unknown' in mine) {
    assert.ok(mine.unknown === null || within(real, mine.unknown),
      `${where}: ${show(real)} is outside the bound ${show(mine.unknown)}`);
    return 1;
  }
  const differs = () => assert.fail(`${where}: type checker ${show(mine)}, Clarinet ${show(real)}`);
  if (typeof mine === 'string' || typeof real === 'string') {
    if (mine !== real) differs();
    return 0;
  }
  const [kind] = Object.keys(mine);
  if (Object.keys(real)[0] !== kind) differs();
  const a = mine[kind], b = real[kind];
  switch (kind) {
    case 'buffer': case 'string-ascii': case 'string-utf8':
      if (a.length !== b.length) differs();
      return 0;
    case 'list':
      if (a.length !== b.length) differs();
      return same(a.type, b.type, where);
    case 'optional':
      return same(a, b, where);
    case 'response':
      return same(a.ok, b.ok, where) + same(a.error, b.error, where);
    case 'tuple': {
      const x = sorted(a), y = sorted(b);
      if (x.length !== y.length || x.some((f, i) => f.name !== y[i].name)) differs();
      return x.reduce((n, f, i) => n + same(f.type, y[i].type, `${where}.${f.name}`), 0);
    }
    default:
      return differs();
  }
}
// The actual type is admitted by the bound: same shapes, lengths at most equal, undetermined sides free.
function within(real, bound) {
  if (bound === null || real === 'none') return true;
  if (typeof bound === 'object' && 'unknown' in bound) return within(real, bound.unknown);
  const principal = t => t === 'principal' || t === 'trait_reference';
  if (typeof bound === 'string' || typeof real === 'string') return bound === real || (principal(bound) && principal(real));
  const [kind] = Object.keys(bound);
  if (Object.keys(real)[0] !== kind) return false;
  const a = bound[kind], b = real[kind];
  switch (kind) {
    case 'buffer': case 'string-ascii': case 'string-utf8': return b.length <= a.length;
    case 'list': return b.length <= a.length && within(b.type, a.type);
    case 'optional': return within(b, a);
    case 'response': return within(b.ok, a.ok) && within(b.error, a.error);
    case 'tuple': {
      const x = sorted(a), y = sorted(b);
      return x.length === y.length && x.every((f, i) => f.name === y[i].name && within(y[i].type, f.type));
    }
    default: return false;
  }
}

// The plan of the check, `text`, in `dir`, deployed publish by publish in an empty session: each
// wallet of its genesis funded, then each batch in its epoch, reached in its order. A publish
// refused throws.
const EPOCHS = ['2.0', '2.05', '2.1', '2.2', '2.3', '2.4', '2.5', '3.0', '3.1', '3.2', '3.3', '3.4', '4.0', '4.1'];
async function replay(dir, text) {
  const simnet = await getSDK();
  await simnet.initEmptySession({enabled: false, api_url: '', initial_height: null});
  const lines = text.split('\n');
  const field = (line, key) => (line?.startsWith(key) ? line.slice(key.length).replace(/^"(.*)"$/, '$1') : null);
  let epoch = '2.05';
  const batch = [];
  for (const [i, line] of lines.entries()) {
    const address = field(line, '    address: ');
    if (address) simnet.mintSTX(address, BigInt(field(lines[i + 1], '    balance: ')));
    if (line.startsWith('    - transaction-type: ')) batch.push({});
    for (const key of ['contract-name', 'emulated-sender', 'path', 'clarity-version']) {
      const value = field(line, `      ${key}: `);
      if (value !== null) batch.at(-1)[key] = value === '>-' ? lines[i + 1].trim() : value;
    }
    const at = field(line, '    epoch: ');
    if (at === null) continue;
    if (EPOCHS.indexOf(at) > EPOCHS.indexOf(epoch)) simnet.setEpoch(epoch = at);
    for (const p of batch.splice(0)) {
      const source = readFileSync(join(dir, p.path), 'utf8');
      simnet.deployContract(p['contract-name'], source, {clarityVersion: Number(p['clarity-version'])}, p['emulated-sender']);
    }
  }
  return simnet;
}

const byName = list => new Map(list.map(item => [item.name, item]));
function compare(label, mine, real, totals) {
  const check = (kind, ours, theirs, each) => {
    const a = byName(ours), b = byName(theirs);
    assert.deepEqual([...a.keys()].sort(), [...b.keys()].sort(), `${label}: ${kind}`);
    for (const [name, item] of a) each(item, b.get(name), `${label} · ${kind} ${name}`);
  };
  const count = (key, bounded) => { totals[key] += 1; if (bounded > 0) totals.bounded += 1; totals.types += 1; };
  check('functions', mine.functions, real.functions, (f, g, where) => {
    assert.equal(f.access, g.access, where);
    assert.deepEqual(f.args.map(a => a.name), g.args.map(a => a.name), `${where}: parameters`);
    f.args.forEach((a, i) => count('parameters', same(a.type, g.args[i].type, `${where}(${a.name})`)));
    count('results', same(f.outputs.type, g.outputs.type, `${where} → result`));
    totals.functions += 1;
    totals[f.access] += 1;
  });
  check('state variables and constants', mine.variables, real.variables, (v, w, where) => {
    assert.equal(v.access, w.access, where);
    count(v.access === 'constant' ? 'constants' : 'variables', same(v.type, w.type, where));
  });
  check('maps', mine.maps, real.maps, (m, n, where) => {
    count('maps', same(m.key, n.key, `${where} (key)`) + same(m.value, n.value, `${where} (value)`));
  });
  check('fungible tokens', mine.fungible_tokens, real.fungible_tokens, () => { totals.tokens += 1; });
  check('non-fungible tokens', mine.non_fungible_tokens, real.non_fungible_tokens, (t, u, where) => {
    count('tokens', same(t.type, u.type, where));
  });
}

const totals = {records: 0, distinct: 0, contracts: 0, functions: 0, public: 0, read_only: 0, private: 0,
  parameters: 0, results: 0, constants: 0, variables: 0, maps: 0, tokens: 0, types: 0, bounded: 0, deep: 0, replayed: 0};
const sources = new Set();
const texts = new Set();
const seen = new Set();
const failures = [];
const digest = dir => {
  const hash = createHash('sha256');
  const walk = d => {
    for (const name of readdirSync(d).sort()) {
      const path = join(d, name);
      if (statSync(path).isDirectory()) walk(path);
      else if (name !== 'lucid-interfaces.json') hash.update(relative(dir, path)).update(readFileSync(path));
    }
  };
  walk(dir);
  return hash.digest('hex');
};
assert.ok(existsSync(folder), 'missing folder: ' + folder);
for (const run of readdirSync(folder).sort()) {
  const dir = join(folder, run);
  const file = join(dir, 'lucid-interfaces.json');
  if (!existsSync(file)) continue;
  totals.records += 1;
  const contracts = JSON.parse(readFileSync(file, 'utf8'));
  for (const c of contracts) { sources.add(c.source); texts.add(c.text); }
  const key = digest(dir) + show(contracts.map(c => [c.name, c.interface]));
  if (seen.has(key)) continue;
  seen.add(key);
  totals.distinct += 1;
  let simnet;
  // Read before `initSimnet`, which writes its own plan there.
  const plan = join(dir, 'deployments/default.simnet-plan.yaml');
  const kept = existsSync(plan) ? readFileSync(plan, 'utf8') : null;
  try {
    simnet = await initSimnet(join(dir, 'Clarinet.toml'), true);
  } catch (error) {
    const deep = contracts.flatMap(c => c.deep ?? []);
    if (deep.length === 0 || !/Failed to deserialize vm\.Value/.test(String(error.message ?? error))) {
      if (!kept) throw error;
      simnet = await replay(dir, kept);
      totals.replayed += 1;
    } else {
      totals.deep += 1;
      continue;
    }
  }
  const real = simnet.getContractsInterfaces();
  for (const c of contracts) {
    // A contract named by an id is deployed there (v0.17, step 17j); any other, by the deployer
    // of the project, which a dependency of the same name at another address does not change
    // (the original of an imported contract kept for the check, v0.19, step 19a).
    const mine = `${simnet.deployer}.${c.name}`;
    const id = real.has(c.name) ? c.name : real.has(mine) ? mine : [...real.keys()].find(k => k.endsWith('.' + c.name));
    assert.ok(id, `${c.source}: contract ${c.name} missing from the Clarinet interface`);
    totals.contracts += 1;
    try {
      compare(`${relative(root, c.source)} (${c.name})`, c.interface, real.get(id), totals);
    } catch (error) {
      if (error.code !== 'ERR_ASSERTION') throw error;
      failures.push(error.message.split('\n')[0]);
    }
  }
}

// Every Lucid program of the repository that compiles went through the oracle (except the
// corpus reproductions and the invalid programs, which do not compile by design, and the
// files without `contract`, which other files import and which are not compiled).
function lucidFiles(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (['node_modules', 'build', 'repro', 'invalid', 'deps', 'sim'].includes(name)) continue;
    if (statSync(path).isDirectory()) lucidFiles(path, out);
    else if (name.endsWith('.luc') && /^(@\S+\s+)*contract /m.test(readFileSync(path, 'utf8'))) out.push(path);
  }
  return out;
}
if (running && process.env.LUCID_ORACLE_PARTIAL !== '1') {
  const expected = ['examples', 'tests', 'corpus'].flatMap(d => lucidFiles(join(root, d)));
  // The suites sometimes compile a copy of the file: its text is what counts.
  const missing = expected.filter(path => !texts.has(readFileSync(path, 'utf8')));
  assert.deepEqual(missing.map(p => relative(root, p)), [], 'Lucid programs of the repository missing from the oracle');
}
assert.ok(totals.contracts > 0, 'no record in ' + folder);
if (failures.length) {
  console.error(`concordance oracle: ${failures.length} mismatch(es)`);
  for (const f of [...new Set(failures)]) console.error('  ' + f);
  process.exit(1);
}
console.log(`concordance oracle: ${totals.contracts} contracts (${totals.distinct} distinct projects out of ${totals.records} ` +
  `compilations, ${sources.size} sources) · ${totals.functions} functions (${totals.public} public, ${totals.read_only} ` +
  `readonly, ${totals.private} private) · ${totals.parameters} parameters, ${totals.results} results, ${totals.constants} constants, ` +
  `${totals.variables} state variables, ${totals.maps} maps, ${totals.tokens} tokens · ${totals.types} types compared, ` +
  `${totals.types - totals.bounded} identical, ${totals.bounded} bounded (left to Clarinet), 0 mismatches` +
  (totals.deep ? ` · ${totals.deep} projects too deep for the simnet, as the compiler reported (deep-nesting), not compared` : '') +
  (totals.replayed ? ` · ${totals.replayed} deployed by the plan of the check` : ''));
