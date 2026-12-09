// The core of `lucidc import` (v0.17, step 17d, src/import.rs), run through `lucidc __import`, a
// provisional entry that the command of step 17e replaces:
//
//   1. the hand-written cases of import/: each original deployed in a simnet, in the version of
//      Clarity its first line gives, and its interface given to the import; the Lucid checked
//      against what the case expects (`;; expect:`: converted with no `clarity` block, with one
//      and its reason, or refused and why; `;; lucid:`, a text the Lucid holds; `;; migration:`,
//      a migration reported), then imported again without the interface, the return types
//      inferred by the type checker (D5): the same Lucid; every case built by `lucidc build` with
//      Clarinet in one project, and deployed in a second simnet in Clarity 7: the interfaces
//      equal (the constants by their name up to case and separators, as the corpus compares
//      them), and each public and read-only function without parameters called in both, in the
//      order of the source, the same result and the same events. Every function and keyword of
//      primitives.json has a case that holds it: a case converted, or, for the three forms
//      refused, a case refused;
//   2. the originals of the corpus (corpus/SOURCES.md), imported with their interface, which the
//      simnet gives (corpus/equivalence.mjs, INTERFACES), and the contracts they name, then
//      replayed against the originals by corpus/equivalence.mjs (PORTS): ABI and scenarios.
//
// Usage: node import.mjs [cases|corpus]: both parts, or one.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {cpSync, mkdirSync, readFileSync, readdirSync, writeFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {initSimnet} from '@stacks/clarinet-sdk';
import {cvToString} from '@stacks/transactions';
import {temporaryFolder} from './temporary.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-import-');
const folder = join(root, 'tests', 'import');
const corpus = join(root, 'corpus');
const EPOCHS = {1: '2.0', 2: '2.1', 3: '3.0', 4: '3.3', 5: '3.4', 6: '4.0', 7: '4.1'};

const run = args => spawnSync(compiler, args, {encoding: 'utf8'});
// The import of `file`: its Lucid, its report, and the error of a refusal.
function imported(file, version, name, {iface, deps = [], keep = false} = {}) {
  const report = join(temporary, `${name}-${iface ? 'iface' : 'none'}.json`);
  const args = ['__import', file, '--clarity-version', String(version), '--name', name, '--report', report];
  if (iface) {
    const path = join(temporary, `${name}.interface.json`);
    writeFileSync(path, JSON.stringify(iface));
    args.push('--interface', path);
  }
  for (const [n, f] of deps) args.push('--dep', `${n}=${f}`);
  if (keep) args.push('--keep-names');
  const r = run(args);
  return {status: r.status, lucid: r.stdout, error: r.stderr, report: JSON.parse(readFileSync(report, 'utf8'))};
}
let failures = 0;
const fail = (what, message) => {
  failures++;
  console.log(`FAIL ${what}: ${message}`);
};

// ---- 1. The cases ----

// The header of a case: the `;; key: value` lines at its top.
function header(text) {
  const out = {version: null, expect: null, lucid: [], migration: [], deps: [], keep: false};
  for (const line of text.split('\n')) {
    const m = /^;; (clarity|expect|lucid|migration|dep|keep-names)(?:: (.*))?$/.exec(line);
    if (!m) break;
    const [, key, value] = m;
    if (key === 'clarity') out.version = Number(value);
    else if (key === 'expect') {
      const [kind, ...reason] = value.split(' ');
      out.expect = {kind, reason: reason.join(' ')};
    } else if (key === 'keep-names') out.keep = true;
    else if (key === 'dep') out.deps.push(value);
    else out[key].push(value);
  }
  return out;
}
// The atoms of a Clarity text, its comments and strings aside.
function atoms(text) {
  const bare = text.replace(/;;[^\n]*/g, '').replace(/u?"(?:[^"\\]|\\.)*"/g, '""');
  return new Set(bare.match(/[^\s(){}",:]+/g) ?? []);
}
// A Clarinet project of `contracts` ([name, file, version]), each in the epoch of its version.
function clarinetProject(dir, contracts) {
  mkdirSync(join(dir, 'contracts'), {recursive: true});
  mkdirSync(join(dir, 'settings'), {recursive: true});
  let toml = '[project]\nname = "import"\ncache_dir = "./.cache"\n';
  for (const [name, file, version] of contracts) {
    cpSync(file, join(dir, 'contracts', name + '.clar'));
    toml += `\n[contracts.${name}]\npath = "contracts/${name}.clar"\nclarity_version = ${version}\nepoch = "${EPOCHS[version]}"\n`;
  }
  writeFileSync(join(dir, 'Clarinet.toml'), toml);
  writeFileSync(join(dir, 'settings', 'Devnet.toml'), readFileSync(join(corpus, 'Devnet.toml'), 'utf8'));
  return join(dir, 'Clarinet.toml');
}
// An interface as compared: the constants by their name up to case and separators.
function compared(face) {
  const byName = (a, b) => (a.name < b.name ? -1 : 1);
  const constant = n => n.toUpperCase().replace(/-/g, '_');
  return JSON.stringify({
    functions: [...face.functions].sort(byName),
    maps: [...face.maps].sort(byName),
    variables: face.variables.map(v => (v.access === 'constant' ? {...v, name: constant(v.name)} : v)).sort(byName),
    fungible_tokens: face.fungible_tokens,
    non_fungible_tokens: face.non_fungible_tokens,
  }, null, 1);
}
// A call and what it gives: its result and its events, or the abort of the VM.
function called(simnet, contract, f) {
  try {
    const r = f.access === 'public'
      ? simnet.callPublicFn(contract, f.name, [], simnet.deployer)
      : simnet.callReadOnlyFn(contract, f.name, [], simnet.deployer);
    const events = JSON.stringify(r.events.map(e => [e.event, e.data]),
      (k, v) => (k === 'raw_value' ? undefined : typeof v === 'bigint' ? String(v) : v));
    return `${cvToString(r.result)} ${events}`;
  } catch (e) {
    return 'abort: ' + String(e.message ?? e).split('\n')[0];
  }
}

async function theCases() {
  const cases = readdirSync(folder).filter(f => f.endsWith('.clar')).sort().map(file => {
    const text = readFileSync(join(folder, file), 'utf8');
    const h = header(text);
    assert.ok(h.version >= 1 && h.version <= 7, `${file}: \`;; clarity: N\` on its first line`);
    assert.ok(['lucid', 'clarity', 'refused'].includes(h.expect?.kind), `${file}: \`;; expect: lucid|clarity|refused\``);
    return {file, name: file.replace(/\.clar$/, ''), text, ...h};
  });
  const helpers = readdirSync(join(folder, 'deps')).filter(f => f.endsWith('.clar')).map(f => f.replace(/\.clar$/, '')).sort();

  // Every function and keyword of the registry has a case that holds it.
  const registry = JSON.parse(readFileSync(join(root, 'src', 'primitives.json'), 'utf8')).entries
    .filter(e => e.kind === 'function' || e.kind === 'keyword');
  const refusedForms = new Set(['at-block', 'get-block-info?', 'with-stacking']);
  const held = refused => new Set(cases.filter(c => (c.expect.kind === 'refused') === refused).flatMap(c => [...atoms(c.text)]));
  const converted = held(false), refused = held(true);
  const missing = registry.filter(e => !(refusedForms.has(e.clarity_name) ? refused : converted).has(e.clarity_name));
  assert.deepEqual(missing.map(e => e.clarity_name), [], 'primitives without a case in tests/import');
  console.log(`import: the ${registry.length} functions and keywords of the registry, each held by a case (${refusedForms.size} by a case refused)`);

  // The originals, each in its version, the helpers first, then a contract in Clarity 7, so that
  // the chain stands in epoch 4.1 as the one of the imports.
  const marker = join(temporary, 'marker.clar');
  writeFileSync(marker, '(define-read-only (epoch) true)\n');
  const helperContracts = helpers.map(n => [n, join(folder, 'deps', n + '.clar'), 1]);
  const deployed = cases.filter(c => c.expect.kind !== 'refused');
  const originals = await initSimnet(clarinetProject(join(temporary, 'originals'), [
    ...helperContracts, ...deployed.map(c => [c.name, join(folder, c.file), c.version]), ['marker', marker, 7],
  ]), true, {trackCosts: false, trackCoverage: false});
  const faces = new Map([...originals.getContractsInterfaces()].map(([id, face]) => [id.split('.')[1], face]));

  // The imports.
  const project = join(temporary, 'project');
  mkdirSync(join(project, 'src'), {recursive: true});
  const entries = [];
  const counts = {lucid: 0, clarity: 0, refused: 0};
  // The helpers as `lucidc deps add` keeps a dependency: its source, its interface beside it.
  mkdirSync(join(temporary, 'helpers'));
  for (const n of helpers) {
    cpSync(join(folder, 'deps', n + '.clar'), join(temporary, 'helpers', n + '.clar'));
    writeFileSync(join(temporary, 'helpers', n + '.json'), JSON.stringify(faces.get(n)));
  }
  for (const c of cases) {
    const deps = c.deps.map(n => [n, join(temporary, 'helpers', n + '.clar')]);
    const got = imported(join(folder, c.file), c.version, c.name, {iface: faces.get(c.name), deps, keep: c.keep});
    const notes = got.report.notes ?? [];
    const blocks = notes.filter(n => n.kind === 'clarity');
    const kind = got.status !== 0 ? 'refused' : blocks.length ? 'clarity' : 'lucid';
    counts[kind]++;
    const reasons = kind === 'refused' ? got.report.refused?.reason ?? got.error : blocks.map(b => b.reason).join(' | ');
    if (kind !== c.expect.kind) {
      fail(c.file, `expected ${c.expect.kind}, got ${kind}: ${reasons}`);
      continue;
    }
    if (!reasons.includes(c.expect.reason)) fail(c.file, `the reason \`${c.expect.reason}\` is not in: ${reasons}`);
    if (kind === 'refused') continue;
    // The Lucid without the lines of the header, which it keeps as comments, and its layout.
    const flat = t => t.replace(/\s+/g, ' ');
    const body = flat(got.lucid.split('\n').filter(l => !/^\s*\/\/ (clarity|expect|lucid|migration|dep|keep-names)\b/.test(l)).join('\n'));
    for (const text of c.lucid) if (!body.includes(flat(text))) fail(c.file, `the Lucid does not hold \`${text}\`:\n${got.lucid}`);
    for (const text of c.migration) {
      if (!notes.some(n => n.kind === 'migration' && n.reason.includes(text))) fail(c.file, `no migration \`${text}\` in ${JSON.stringify(notes)}`);
    }
    // D5: without the interface, the return types inferred by the type checker, the same Lucid;
    // where a definition is kept in Clarity, whose result the type checker does not know, an
    // import still.
    const alone = imported(join(folder, c.file), c.version, c.name, {deps, keep: c.keep});
    if (kind === 'lucid' ? alone.lucid !== got.lucid : alone.status !== 0) {
      fail(c.file, `without the interface, another Lucid:\n${alone.lucid}${alone.error}`);
    }
    writeFileSync(join(project, 'src', `${got.report.label}.luc`), got.lucid);
    entries.push({name: c.name, source: `src/${got.report.label}.luc`});
  }
  console.log(`import: ${cases.length} cases, ${counts.lucid} converted with no \`clarity\` block, ${counts.clarity} with blocks, ${counts.refused} refused`);

  // Every case converted built with Clarinet, in one project, then deployed in Clarity 7.
  mkdirSync(join(project, 'deps'), {recursive: true});
  for (const n of helpers) cpSync(join(folder, 'deps', n + '.clar'), join(project, 'deps', n + '.clar'));
  writeFileSync(join(project, 'lucid.json'), JSON.stringify({
    epoch: '4.1', contracts: entries, dependencies: helpers.map(n => ({name: n, source: `deps/${n}.clar`})),
  }, null, 1));
  const built = run(['build', '--manifest', join(project, 'lucid.json'), '--clarinet', clarinet]);
  if (built.status !== 0) {
    console.log(built.stdout + built.stderr);
    throw new Error('import: the cases imported do not build');
  }
  const out = join(dirname(built.stdout.trim()), 'contracts');
  const ports = await initSimnet(clarinetProject(join(temporary, 'ports'), [
    ...helperContracts, ...deployed.map(c => [c.name, join(out, c.name + '.clar'), 7]), ['marker', marker, 7],
  ]), true, {trackCosts: false, trackCoverage: false});
  const portFaces = new Map([...ports.getContractsInterfaces()].map(([id, face]) => [id.split('.')[1], face]));
  let calls = 0;
  for (const c of deployed) {
    const a = compared(faces.get(c.name)), b = compared(portFaces.get(c.name));
    if (a !== b) fail(c.file, `the interface differs:\n${a}\n${b}`);
    for (const f of faces.get(c.name).functions.filter(f => f.access !== 'private' && f.args.length === 0)) {
      const x = called(originals, c.name, f), y = called(ports, c.name, f);
      calls++;
      if (x !== y) fail(c.file, `${f.name}:\n  original: ${x}\n  import:   ${y}`);
    }
  }
  console.log(`import: the ${deployed.length} cases converted built with Clarinet, their interfaces compared, ${calls} calls compared`);
}

// ---- 2. The corpus ----

function equivalence(env, label) {
  const r = spawnSync('node', [join(corpus, 'equivalence.mjs')], {cwd: corpus, encoding: 'utf8', env: {...process.env, LUCIDC: compiler, ...env}});
  if (r.status !== 0 && !env.PORTS) {
    console.log(r.stdout.split('\n').slice(-40).join('\n') + r.stderr);
    throw new Error(`import: corpus/equivalence.mjs failed (${label})`);
  }
  return r.stdout + r.stderr;
}
async function theCorpus() {
  const interfaces = join(temporary, 'corpus-interfaces');
  equivalence({INTERFACES: interfaces}, 'the interfaces of the originals');
  // The originals, in the projects of corpus/equivalence.mjs, each with the contracts it names.
  const dep = n => [n, join(corpus, 'deps', n + '.clar')];
  const zest = ['dao-traits', 'ft-trait', 'wstx'].map(dep);
  const esbee = n => [n, join(corpus, 'esbee-bond-staker', 'original', n + '.clar')];
  const withdrawal = ['SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-withdrawal', join(corpus, 'deps', 'sbtc-withdrawal.clar')];
  const projects = [
    {project: 'stx-defi', contracts: [['stx-defi', 'stx-defi/original.clar', 4, []]]},
    {project: 'send-many', contracts: [['send-many', 'send-many/original.clar', 4, []]]},
    {project: 'megapont-nft', deps: ['nft-trait', 'commission-trait'],
      contracts: [['megapont-ape-club-nft', 'megapont-nft/original.clar', 2, ['nft-trait', 'commission-trait'].map(dep)]]},
    {project: 'bns-zonefile-resolver', deps: ['BNS-V2'],
      contracts: [['zonefile-resolver', 'bns-zonefile-resolver/original.clar', 2, [dep('BNS-V2')]]]},
    {project: 'executor-dao', deps: ['proposal-trait', 'extension-trait'],
      contracts: [['executor-dao', 'executor-dao/original.clar', 1, ['proposal-trait', 'extension-trait'].map(dep)]]},
    {project: 'zest-dao', deps: ['dao-traits', 'ft-trait', 'wstx'], contracts: [
      ['dao-executor', 'zest-dao-executor/original.clar', 6, zest],
      ['dao-multisig', 'zest-dao-multisig/original.clar', 6, [...zest, ['dao-executor', join(corpus, 'zest-dao-executor/original.clar')]]],
      ['dao-treasury', 'zest-dao-treasury/original.clar', 6, zest],
    ]},
    {project: 'esbee-bond-staker', withdrawal: true, contracts: [
      ['iou-bond-btc-1', 'esbee-bond-staker/original/iou-bond-btc-1.clar', 6, []],
      ['iou-bond-stx-1', 'esbee-bond-staker/original/iou-bond-stx-1.clar', 6, []],
      ['bond-treasury-1', 'esbee-bond-staker/original/bond-treasury-1.clar', 6, [withdrawal, esbee('iou-bond-btc-1')]],
      ['esbee-dao-bond-staker-1', 'esbee-bond-staker/original/esbee-dao-bond-staker-1.clar', 6,
        [withdrawal, ...['iou-bond-btc-1', 'iou-bond-stx-1', 'bond-treasury-1'].map(esbee)]],
      ['bond-bridge-1', 'esbee-bond-staker/original/bond-bridge-1.clar', 6,
        [withdrawal, ...['bond-treasury-1', 'esbee-dao-bond-staker-1'].map(esbee)]],
      ['esbee-dao-1', 'esbee-bond-staker/original/esbee-dao-1.clar', 6, [esbee('esbee-dao-bond-staker-1')]],
    ]},
  ];
  const portsDir = join(temporary, 'corpus-ports');
  const tally = {lucid: [], clarity: [], refused: []};
  let kept = 0, comments = 0, migrations = 0;
  for (const p of projects) {
    const dir = join(portsDir, p.project);
    mkdirSync(dir, {recursive: true});
    const contracts = [];
    for (const [name, file, version, deps] of p.contracts) {
      const iface = JSON.parse(readFileSync(join(interfaces, name + '.json'), 'utf8'));
      const got = imported(join(corpus, file), version, name, {iface, deps});
      if (got.status !== 0) {
        tally.refused.push(name);
        fail(name, `refused: ${got.error.trim()}`);
        continue;
      }
      const blocks = got.report.notes.filter(n => n.kind === 'clarity');
      tally[blocks.length ? 'clarity' : 'lucid'].push(name);
      migrations += got.report.notes.length - blocks.length;
      kept += got.report.comments.kept;
      comments += got.report.comments.total;
      writeFileSync(join(dir, `${got.report.label}.luc`), got.lucid);
      contracts.push({name, source: `${got.report.label}.luc`});
    }
    const dependencies = (p.deps ?? []).map(n => ({name: n, source: join(corpus, 'deps', n + '.clar')}));
    if (p.withdrawal) dependencies.push({name: withdrawal[0], source: withdrawal[1]});
    writeFileSync(join(dir, 'lucid.json'), JSON.stringify({epoch: '4.1', contracts, dependencies}, null, 1));
  }
  const total = projects.reduce((n, p) => n + p.contracts.length, 0);
  console.log(`import: the ${total} originals of the corpus, ${tally.lucid.length} converted with no \`clarity\` block, ` +
    `${tally.clarity.length} with blocks${tally.clarity.length ? ` (${tally.clarity.join(', ')})` : ''}, ` +
    `${tally.refused.length} refused; ${migrations} migrations; ${kept} of ${comments} comments kept`);
  const replayed = equivalence({PORTS: portsDir}, 'the replay');
  const verdicts = replayed.split('\n').filter(l => /^(IDENTICAL|DIVERGENT)/.test(l));
  for (const v of verdicts) console.log('import: ' + v);
  if (verdicts.length !== 10 || !verdicts.every(v => v.startsWith('IDENTICAL'))) {
    fail('corpus', 'a replay of the originals imported diverges:\n' +
      replayed.split('\n').filter(l => /^( {2}step|ABI differs| {2}private| {4}|Error)/.test(l)).slice(0, 60).join('\n'));
  }
}

const part = process.argv[2];
if (part !== 'corpus') await theCases();
if (part !== 'cases') await theCorpus();
if (failures) {
  console.log(`import: ${failures} failures`);
  process.exit(1);
}
console.log('import: OK');
