// `lucidc import` (v0.17: the core, step 17d, src/import.rs; the command, step 17e,
// src/import/cli.rs), each import into a folder of its own, its report read as JSON:
//
//   1. the hand-written cases of import/: each original deployed in a simnet, in the version of
//      Clarity its first line gives, and its interface given to the import; the Lucid checked
//      against what the case expects (`;; expect:`: converted with no `clarity` block, with one
//      and its reason, or refused and why, nothing written, Clarinet's check of the import
//      included (step 23d); `;; at:`, the line of the original where the refusal stands;
//      `;; lucid:`, a text the Lucid holds; `;; migration:`, a migration reported), each note at its line in the Lucid, the interface
//      found the same by the import; then imported again without the interface, the return types
//      inferred by the type checker (D5): the same Lucid; every case built by `lucidc build` with
//      Clarinet in one project, and deployed in a second simnet in Clarity 7: the interfaces
//      equal (the constants by their name up to case and separators, as the corpus compares
//      them), the data variables after the deployment the same, what the code run at deployment
//      wrote (step 18d), and each public and read-only function without parameters called in
//      both, in the order of the source, the same result and the same events. Every function and keyword of
//      primitives.json has a case that holds it: a case converted, or, for the three forms
//      refused, a case refused;
//   2. the originals of the corpus (corpus/SOURCES.md), imported with their interface, which the
//      simnet gives (corpus/equivalence.mjs, INTERFACES), and the contracts they call, then
//      replayed against the originals by corpus/equivalence.mjs (PORTS): ABI and scenarios;
//   3. the command against a node copied on disk (`file://`, as tests/deps.mjs): a contract
//      imported with the contract of its deployer that it calls, its project built by `lucidc
//      build` with Clarinet and deployed, the interface and a call the same; `.name` written by
//      its id, the contract itself kept, a contract never deployed recorded; where it comes from
//      on the first line of the Lucid, each migration under a comment at its line, no file of
//      notes (step 17l), the code run at deployment in `init` (step 18d); the folder refused when it exists, `--keep-names`, a refusal at its line and a
//      contract not deployed, nothing written; the JSON; the address of its deployer that a
//      contract writes, noted at each place and in the report, and not at its id (step 22d); a
//      file whose `.feed` is given or missing;
//      an interface that differs, refused, then written with `--allow-abi-change`; a contract that
//      a dependency calls back, kept among the dependencies and built offline (step 19a); several
//      ids converted together with --into (step 23b), each after the contract deployed before
//      epoch 4.1 that uses it, the same files as one command after the other, nothing written
//      when one is refused, and the market and the launcher that calls it back, built with
//      Clarinet and called; the arguments refused and the help. `lucidc own` (step 22e): a contract converted at its id
//      made yours, what `lucidc import` writes in a new project but the lines of its address
//      notes, which it lists, the same Clarity built by Clarinet and called from the main
//      contract; the feed alone, a copy, its original kept for the vault at its id, which still
//      calls it, built and called; then the vault, whose copy calls the feed's, the two originals
//      gone, the feed's that no contract left at an id names then, built and called; the
//      launcher that calls back
//      the market of a new project, both converted at their ids, made yours: a copy that calls
//      the visitor's market, the two originals, which name each other only, gone, built and
//      called.
// Each report and diagnostic as JSON, each manifest written and each interface beside a
// dependency read is valid against its schema of schemas/ (step 23f).
//
// Usage: node import.mjs [cases|corpus|command]: the three parts, or one.
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {cpSync, existsSync, mkdirSync, readFileSync, readdirSync, symlinkSync, writeFileSync} from 'node:fs';
import {dirname, join, relative, resolve} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {initSimnet} from '@stacks/clarinet-sdk';
import {cvToString, principalCV} from '@stacks/transactions';
import {temporaryFolder} from './temporary.mjs';
import {dependency, manifest, output, outputs} from './jsonschema.mjs';

// What lucidc writes, valid against the schemas of schemas/ (step 23f): a report or a diagnostic,
// a manifest, the interface beside a dependency.
const outputOf = (text, label = 'lucidc import') => output(JSON.parse(text), label);
const manifestAt = path => manifest(JSON.parse(readFileSync(path, 'utf8')), path);
const dependencyAt = path => dependency(JSON.parse(readFileSync(path, 'utf8')), path);

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const temporary = temporaryFolder('lucid-import-');
const folder = join(root, 'tests', 'import');
const corpus = join(root, 'corpus');
const EPOCHS = {1: '2.0', 2: '2.1', 3: '3.0', 4: '3.3', 5: '3.4', 6: '4.0', 7: '4.1'};

const run = (args, cwd) => spawnSync(compiler, args, {cwd, encoding: 'utf8'});
// The files of a folder, by their path from it.
const treeOf = dir => Object.fromEntries(readdirSync(dir, {recursive: true, withFileTypes: true}).filter(e => e.isFile())
  .map(e => [relative(dir, join(e.parentPath, e.name)), readFileSync(join(e.parentPath, e.name), 'utf8')]));
// The import of `file` by `lucidc import`, into a folder of its own: its Lucid, its report (the
// JSON object of `--message-format json`), and the error of a refusal, which writes nothing.
let imports = 0;
function imported(file, version, name, {iface, deps = [], keep = false} = {}) {
  const out = join(temporary, 'imports', `${++imports}-${name}`);
  const args = ['import', file, '--clarity-version', String(version), '--name', name, '--out', out, '--message-format', 'json'];
  if (iface) {
    const path = join(temporary, `${name}.interface.json`);
    writeFileSync(path, JSON.stringify(iface));
    args.push('--interface', path);
  }
  for (const [n, f] of deps) args.push('--dep', `${n}=${f}`);
  if (keep) args.push('--keep-names');
  const r = run(args);
  if (r.status !== 0) {
    if (existsSync(out)) fail(name, `a refused import wrote ${out}`);
    const diagnostics = outputs(r.stderr, name);
    return {status: r.status, lucid: '', error: diagnostics.map(d => d.message).join('\n'), report: {}, diagnostics};
  }
  const report = outputOf(r.stdout, name);
  manifestAt(join(out, 'lucid.json'));
  return {status: 0, lucid: readFileSync(join(out, 'src', `${report.label}.luc`), 'utf8'), error: r.stderr, report, out};
}
let failures = 0;
const fail = (what, message) => {
  failures++;
  console.log(`FAIL ${what}: ${message}`);
};
// The line in the Lucid of each note, as the report gives it: a definition kept in Clarity at its
// `(define-…`, a form run at deployment at the same text as in the original, a migration at what
// it wrote, in Lucid or in Clarity 7; and, an interface given, the one of the Lucid the same.
let placed = 0, sameInterfaces = 0;
// A line of Clarity up to its layout and the spelling of its constants, renamed in the blocks.
const same = line => line.trim().replace(/\s+/g, ' ').toLowerCase().replace(/_/g, '-');
function checked(what, got, source, iface) {
  const lines = got.lucid.split('\n'), original = source.split('\n');
  for (const n of got.report.notes) {
    const at = (lines[n.lucid_line - 1] ?? '').trim();
    const written = /written `([^`]+)`/.exec(n.reason)?.[1];
    const ok = n.kind === 'clarity'
      ? (n.definition ? at.startsWith('(define-') : same(at) === same(original[n.line - 1]))
      : [written, 'tenure-height', 'current-contract', 'as-contract?'].some(m => m && at.includes(m));
    if (ok) placed++;
    else fail(what, `the note of line ${n.line} is not at line ${n.lucid_line} of the Lucid, \`${at}\`: ${JSON.stringify(n)}`);
  }
  if (iface) {
    if (got.report.interface?.same === true) sameInterfaces++;
    else fail(what, `the interface was not found the same: ${JSON.stringify(got.report.interface)}`);
  }
}

// ---- 1. The cases ----

// The header of a case: the `;; key: value` lines at its top.
function header(text) {
  const out = {version: null, expect: null, lucid: [], migration: [], deps: [], keep: false, at: null};
  for (const line of text.split('\n')) {
    const m = /^;; (clarity|expect|lucid|migration|dep|keep-names|at)(?:: (.*))?$/.exec(line);
    if (!m) break;
    const [, key, value] = m;
    if (key === 'clarity') out.version = Number(value);
    else if (key === 'at') out.at = Number(value);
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
// A call and what it gives: its result and its events, or the abort of the VM, without the frames
// of its stack, which follow the forms of the Clarity (a `let` that binds an exit value, step 19a).
function called(simnet, contract, f) {
  try {
    const r = f.access === 'public'
      ? simnet.callPublicFn(contract, f.name, [], simnet.deployer)
      : simnet.callReadOnlyFn(contract, f.name, [], simnet.deployer);
    const events = JSON.stringify(r.events.map(e => [e.event, e.data]),
      (k, v) => (k === 'raw_value' ? undefined : typeof v === 'bigint' ? String(v) : v));
    return `${cvToString(r.result)} ${events}`;
  } catch (e) {
    return 'abort: ' + String(e.message ?? e).split('\n')[0].replace(/, Some\(\[FunctionIdentifier [^\]]*\]\)/, '');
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
    const reasons = kind === 'refused' ? got.error : blocks.map(b => b.reason).join(' | ');
    if (kind !== c.expect.kind) {
      fail(c.file, `expected ${c.expect.kind}, got ${kind}: ${reasons}`);
      continue;
    }
    if (!reasons.includes(c.expect.reason)) fail(c.file, `the reason \`${c.expect.reason}\` is not in: ${reasons}`);
    // `;; at: N`: the refusal stands at that line of the original.
    const where = got.diagnostics?.[0];
    if (c.at && !(where?.file === join(folder, c.file) && where.range?.start.line === c.at)) {
      fail(c.file, `the refusal is not at line ${c.at} of the original: ${JSON.stringify(where)}`);
    }
    if (kind === 'refused') continue;
    checked(c.file, got, c.text, true);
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
  console.log(`import: ${cases.length} cases, ${counts.lucid} converted with no \`clarity\` block, ${counts.clarity} with blocks, ${counts.refused} refused; ` +
    `${placed} notes at their line in the Lucid, ${sameInterfaces} interfaces found the same by the import`);

  // Every case converted built with Clarinet, in one project, then deployed in Clarity 7.
  mkdirSync(join(project, 'deps'), {recursive: true});
  // Each with its interface beside it, as the import was given them: it types their results.
  cpSync(join(temporary, 'helpers'), join(project, 'deps'), {recursive: true});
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
  let calls = 0, variables = 0;
  for (const c of deployed) {
    const a = compared(faces.get(c.name)), b = compared(portFaces.get(c.name));
    if (a !== b) fail(c.file, `the interface differs:\n${a}\n${b}`);
    // The state after the deployment, before any call: what the code run at deployment wrote.
    for (const v of faces.get(c.name).variables.filter(v => v.access === 'variable')) {
      const x = cvToString(originals.getDataVar(c.name, v.name)), y = cvToString(ports.getDataVar(c.name, v.name));
      variables++;
      if (x !== y) fail(c.file, `the variable ${v.name} after the deployment:\n  original: ${x}\n  import:   ${y}`);
    }
    for (const f of faces.get(c.name).functions.filter(f => f.access !== 'private' && f.args.length === 0)) {
      const x = called(originals, c.name, f), y = called(ports, c.name, f);
      calls++;
      if (x !== y) fail(c.file, `${f.name}:\n  original: ${x}\n  import:   ${y}`);
    }
  }
  console.log(`import: the ${deployed.length} cases converted built with Clarinet, their interfaces compared, ${variables} variables after the deployment and ${calls} calls compared`);
}

// ---- 2. The corpus ----

function equivalence(env, label) {
  // corpus/equivalence.mjs takes the Clarinet SDK of tests/node_modules through a link, as corpus/check.sh makes it.
  if (!existsSync(join(corpus, 'node_modules'))) symlinkSync(join('..', 'tests', 'node_modules'), join(corpus, 'node_modules'));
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
  // What the staker calls, and what they call: a project that builds has each contract called.
  const staker = [withdrawal, ...['iou-bond-btc-1', 'iou-bond-stx-1', 'bond-treasury-1', 'esbee-dao-bond-staker-1'].map(esbee)];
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
      ['bond-bridge-1', 'esbee-bond-staker/original/bond-bridge-1.clar', 6, staker],
      ['esbee-dao-1', 'esbee-bond-staker/original/esbee-dao-1.clar', 6, staker],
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
      checked(name, got, readFileSync(join(corpus, file), 'utf8'), true);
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
    `${tally.refused.length} refused; ${migrations} migrations; ${kept} of ${comments} comments kept; ${placed} notes at their line, ${sameInterfaces} interfaces found the same by the import (both parts)`);
  const replayed = equivalence({PORTS: portsDir}, 'the replay');
  const verdicts = replayed.split('\n').filter(l => /^(IDENTICAL|DIVERGENT)/.test(l));
  for (const v of verdicts) console.log('import: ' + v);
  if (verdicts.length !== 10 || !verdicts.every(v => v.startsWith('IDENTICAL'))) {
    fail('corpus', 'a replay of the originals imported diverges:\n' +
      replayed.split('\n').filter(l => /^( {2}step|ABI differs| {2}private| {4}|Error)/.test(l)).slice(0, 60).join('\n'));
  }
}

// ---- 3. The command ----

// `lucidc import` against a node copied on disk, as tests/deps.mjs and tests/verify.mjs run their
// commands: the answers of `/v2/contracts/interface` and `/v2/contracts/source` as files under a
// `file://` URL, the interfaces those that the simnet gives of the originals, deployed by a
// deployer other than the simnet's, so that a `.name` kept as it is would name nothing.
const nodeDeployer = 'ST2CY5V39NHDPWSXMW9QDT3HC3GD6Q6XX4CFRK9AG';
const FEED = ';; The price of the deployer of the vault (Clarity 2).\n(define-data-var price uint u100)\n(define-read-only (get-price) (ok (var-get price)))\n';
const VAULT = `;; A vault that reads the feed of its deployer (Clarity 2).
(define-constant err-empty (err u100))
(define-data-var total uint u0)
(define-data-var opened uint u0)
(define-map deposits principal uint)
;; Code run at deployment.
(var-set opened block-height)
(define-public (deposit (amount uint))
  (begin
    (asserts! (> amount u0) err-empty)
    (map-set deposits tx-sender (+ (default-to u0 (map-get? deposits tx-sender)) amount))
    (var-set total (+ (var-get total) amount))
    (ok (var-get total))))
(define-read-only (price) (contract-call? .feed get-price))
(define-read-only (is-pool (who principal)) (is-eq who .pool))
(define-read-only (is-self (who principal)) (is-eq who .vault))
(define-read-only (age) (- block-height (var-get opened)))
`;
const OLD = ';; Reads the past (Clarity 2).\n(define-data-var n uint u0)\n(define-read-only (then) (at-block 0x0101010101010101010101010101010101010101010101010101010101010101 (var-get n)))\n';
// A market that its launcher, deployed after it, calls back (step 19a).
const MARKET = ';; A market that its launcher calls back (Clarity 2).\n(define-constant launcher .launcher)\n(define-data-var reserve uint u10)\n(define-read-only (get-reserve) (ok (var-get reserve)))\n(define-read-only (is-launcher (who principal)) (is-eq who launcher))\n';
const LAUNCHER = ';; Calls back the market that names it (Clarity 7).\n(define-read-only (reserve) (contract-call? .market get-reserve))\n';
// A contract that writes the address of its deployer (step 22d): an owner, a check of
// `tx-sender`, a contract of that address called, another as a value, and in a definition kept in
// Clarity; besides, another address, and `.feed`, which the import writes by its id.
const OTHER = 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5';
const OWNED = `;; Owned by its deployer, whose address it writes (Clarity 2).
(define-constant owner '${nodeDeployer})
(define-constant other '${OTHER})
(define-data-var fee uint u1)
(define-public (set-fee (value uint))
  (begin
    (asserts! (is-eq tx-sender '${nodeDeployer}) (err u401))
    (var-set fee value)
    (ok value)))
(define-read-only (price) (contract-call? '${nodeDeployer}.feed get-price))
(define-read-only (feed-price) (contract-call? .feed get-price))
(define-read-only (is-pool (who principal)) (is-eq who '${nodeDeployer}.pool))
(define-read-only (is-other (who principal)) (is-eq who other))
;; A \`let\` in an operation, which Lucid has no form for.
(define-read-only (owners) (list (let ((o '${nodeDeployer})) o) owner))
`;

async function theCommand() {
  const node = join(temporary, 'node');
  const api = pathToFileURL(node).href;
  const id = name => `${nodeDeployer}.${name}`;
  // The originals, deployed in a simnet for their interfaces, then on the node.
  const files = join(temporary, 'command');
  mkdirSync(files, {recursive: true});
  const served = [['feed', FEED], ['vault', VAULT], ['old', OLD], ['market', MARKET], ['launcher', LAUNCHER], ['owned', OWNED]];
  for (const [name, text] of served) writeFileSync(join(files, name + '.clar'), text);
  // The owned contract in the simnet of the originals, its feed that of the simnet's deployer: the
  // same interface.
  writeFileSync(join(files, 'owned-simnet.clar'), OWNED.replaceAll(nodeDeployer, 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM'));
  const marker = join(files, 'marker.clar');
  writeFileSync(marker, '(define-read-only (epoch) true)\n');
  const originals = await initSimnet(clarinetProject(join(temporary, 'command-originals'),
    [['feed', join(files, 'feed.clar'), 2], ['vault', join(files, 'vault.clar'), 2], ['old', join(files, 'old.clar'), 2],
      ['market', join(files, 'market.clar'), 2], ['launcher', join(files, 'launcher.clar'), 7], ['owned', join(files, 'owned-simnet.clar'), 2], ['marker', marker, 7]]),
  true, {trackCosts: false, trackCoverage: false});
  const faces = new Map([...originals.getContractsInterfaces()].map(([i, face]) => [i.split('.')[1], face]));
  const heights = {feed: 40, vault: 41, old: 42, market: 43, launcher: 44, owned: 45};
  for (const [name, text] of served) {
    for (const kind of ['interface', 'source']) mkdirSync(join(node, 'v2/contracts', kind, nodeDeployer), {recursive: true});
    writeFileSync(join(node, 'v2/contracts/interface', nodeDeployer, name), JSON.stringify(faces.get(name)));
    writeFileSync(join(node, 'v2/contracts/source', nodeDeployer, name), JSON.stringify({source: text, publish_height: heights[name], proof: ''}));
  }
  const here = join(temporary, 'command-out');
  mkdirSync(here);
  const lucidc = args => run(args, here);
  const lines = text => text.split('\n');

  // A deployed contract: the project written, the feed of its deployer fetched with its interface,
  // `.feed` and `.pool` written by their ids, `.vault`, itself, kept; the pool, never deployed,
  // recorded as such.
  const vault = lucidc(['import', id('vault'), '--api', api]);
  assert.equal(vault.status, 0, vault.stderr);
  assert.equal(vault.stderr, '');
  assert.deepEqual(readdirSync(join(here, 'vault')).sort(), ['.gitignore', 'deps', 'lucid.json', 'src']);
  assert.deepEqual(readdirSync(join(here, 'vault', 'deps')).sort(), [`${id('feed')}.clar`, `${id('feed')}.json`]);
  assert.equal(readFileSync(join(here, 'vault', 'deps', `${id('feed')}.clar`), 'utf8'), FEED);
  assert.deepEqual(dependencyAt(join(here, 'vault', 'deps', `${id('feed')}.json`)), faces.get('feed'));
  const version = run(['--version']).stdout.trim().replace(/^lucidc /, '');
  assert.equal(readFileSync(join(here, 'vault', 'lucid.json'), 'utf8'), `{
  "lucidc": "${version}",
  "epoch": "4.1",
  "out_dir": "contracts",
  "contracts": [
    { "name": "vault", "source": "src/Vault.luc" }
  ],
  "dependencies": [
    { "name": "${id('feed')}", "source": "deps/${id('feed')}.clar", "publish_height": 40 },
    { "name": "${id('pool')}", "deployed": false }
  ]
}
`);
  assert.equal(readFileSync(join(here, 'vault', '.gitignore'), 'utf8'), 'build/\n');
  const lucid = readFileSync(join(here, 'vault', 'src', 'Vault.luc'), 'utf8');
  for (const text of [`'${id('feed')}.get_price()`, `who == '${id('pool')}`, 'who == .vault', 'const ERR_EMPTY = err(100);', 'block.tenure_height - opened']) {
    assert.ok(lucid.includes(text), `the Lucid holds \`${text}\`:\n${lucid}`);
  }
  assert.equal(vault.stdout, `vault: imported ${id('vault')}, deployed in Clarity 2 at height 41
  lucid.json
  src/Vault.luc: 9 definitions in Lucid, 0 in \`clarity\` blocks, 1 form run at deployment in \`init\`, 2 migrations
  deps/${id('feed')}.clar: ${id('feed')}, published at height 40, called by ${id('vault')}
  ${id('pool')}: not deployed, named by ${id('vault')}: recorded in \`dependencies\`, not fetched
The type checker gives src/Vault.luc the interface of ${id('vault')}.
In vault, \`lucidc build\` compiles the project and has Clarinet validate it.
`);
  // Where it comes from, on the first line of the Lucid; the migrations under a comment at their
  // line, which says why (step 17l), the code run at deployment in `init` (step 18d). No file of
  // notes.
  assert.ok(lucid.startsWith(`// Imported from ${id('vault')}.\n\n`), lucid);
  const above = text => lines(lucid)[lines(lucid).findIndex(l => l.trim() === text) - 1].trim();
  assert.ok(above('return block.tenure_height - opened;').startsWith('// lucidc import: `block-height` (Clarity 1–2) written `block.tenure_height`'), lucid);
  assert.ok(above('opened = block.tenure_height;').startsWith('// lucidc import: `block-height` (Clarity 1–2) written `block.tenure_height`'), lucid);
  assert.ok(lucid.includes('    init {\n        // Code run at deployment.\n'), lucid);
  assert.equal(lines(lucid).filter(l => l.trim().startsWith('// lucidc import:')).length, 2, lucid);
  const at = n => lines(lucid)[n - 1].trim();
  // Built by `lucidc build`, Clarinet included, and deployed: the interface of the original, and
  // the feed of the deployer read through its id.
  const built = run(['build', '--clarinet', clarinet], join(here, 'vault'));
  assert.equal(built.status, 0, built.stdout + built.stderr);
  const vm = await initSimnet(built.stdout.trim(), true, {trackCosts: false, trackCoverage: false});
  const port = vm.getContractsInterfaces().get(`${vm.deployer}.vault`);
  assert.equal(compared(port), compared(faces.get('vault')));
  const read = (sim, name, f, args = []) => cvToString(sim.callReadOnlyFn(name, f, args, sim.deployer).result);
  assert.equal(read(vm, 'vault', 'price'), '(ok u100)');
  assert.equal(read(originals, 'vault', 'price'), '(ok u100)');

  // The same folder again: refused before any request, nothing changed.
  const again = lucidc(['import', id('vault'), '--api', 'file:///nowhere']);
  assert.equal(again.status, 1);
  assert.equal(again.stderr, 'lucidc: error: vault: the folder exists; `lucidc import` writes a new one, which --out names\n');
  assert.equal(readFileSync(join(here, 'vault', 'src', 'Vault.luc'), 'utf8'), lucid);

  // --keep-names, into another folder: the constants under their Clarity names.
  const kept = lucidc(['import', id('vault'), '--api', api, '--out', 'kept', '--keep-names']);
  assert.equal(kept.status, 0, kept.stderr);
  assert.ok(readFileSync(join(here, 'kept', 'src', 'Vault.luc'), 'utf8').includes('@name("err-empty") const ERR_EMPTY = err(100);'));

  // Refused: what has no exact form in Clarity 7, at its line; nothing written; and a contract
  // that the node does not have.
  const old = lucidc(['import', id('old'), '--api', api]);
  assert.equal(old.status, 1);
  assert.match(old.stderr, new RegExp(`^${id('old')}:3:1: error: the import is refused: \`at-block\``));
  assert.ok(!existsSync(join(here, 'old')));
  const absent = lucidc(['import', id('nowhere'), '--api', api]);
  assert.equal(absent.status, 1);
  assert.equal(absent.stderr, `lucidc: error: \`${id('nowhere')}\` is not deployed: ${api} does not have it\n`);
  assert.ok(!existsSync(join(here, 'nowhere')));

  // JSON: the report as one object on standard output; an error as the JSON diagnostics.
  const json = lucidc(['import', id('vault'), '--api', api, '--out', 'json', '--message-format', 'json']);
  assert.equal(json.status, 0, json.stderr);
  const report = outputOf(json.stdout);
  assert.deepEqual([report.schema, report.type, report.compiler, report.contract, report.label, report.out], [1, 'import', version, 'vault', 'Vault', 'json']);
  assert.deepEqual(report.original, {id: id('vault'), file: null, api, clarity_version: 2, publish_height: 41});
  assert.deepEqual(report.files, ['lucid.json', 'src/Vault.luc', `deps/${id('feed')}.clar`, `deps/${id('feed')}.json`, '.gitignore']);
  assert.deepEqual(report.dependencies, [{name: id('feed'), source: `deps/${id('feed')}.clar`, publish_height: 40}, {name: id('pool'), deployed: false}]);
  assert.deepEqual([report.definitions, report.migrations], [{lucid: 9, clarity: 0, deployment: 0, init: 1}, 2]);
  // Each note at its line in the Lucid: the migration of the code run at deployment in `init`,
  // that of `age`, each under the comment that says it.
  assert.deepEqual(report.notes.map(n => [n.kind, n.line, at(n.lucid_line), n.definition]), [
    ['migration', 7, 'opened = block.tenure_height;', null], ['migration', 17, 'return block.tenure_height - opened;', 'age'],
  ]);
  assert.deepEqual(report.comments, {kept: 2, total: 2});
  assert.deepEqual(report.interface, {compared: true, same: true, differences: []});
  const refusal = lucidc(['import', id('old'), '--api', api, '--message-format', 'json']);
  assert.equal(refusal.status, 1);
  assert.equal(refusal.stdout, '');
  const diagnostic = outputOf(refusal.stderr);
  assert.deepEqual([diagnostic.type, diagnostic.origin, diagnostic.file, diagnostic.range.start.line], ['diagnostic', 'import', id('old'), 3]);

  // The address of its deployer, which the original writes (step 22d): each place under a comment,
  // and in the report, the lines of the Lucid; the project built with Clarinet. Converted into a
  // project at its id, where it keeps its address: no note.
  const owned = lucidc(['import', id('owned'), '--api', api]);
  assert.equal(owned.status, 0, owned.stderr);
  const ownedLucid = readFileSync(join(here, 'owned', 'src', 'Owned.luc'), 'utf8');
  const addressNote = "// lucidc import: the address of the original's deployer: a copy deployed from another address still names it";
  assert.equal(owned.stdout, `owned: imported ${id('owned')}, deployed in Clarity 2 at height 45
  lucid.json
  src/Owned.luc: 8 definitions in Lucid, 1 in \`clarity\` blocks, 0 migrations
  src/Owned.luc: the address of the original's deployer, at lines 6, 12, 19, 28 and 39: a copy deployed from another address still names it
  deps/${id('feed')}.clar: ${id('feed')}, published at height 40, called by ${id('owned')}
  ${id('pool')}: not deployed, named by ${id('owned')}: recorded in \`dependencies\`, not fetched
The type checker gives src/Owned.luc the interface of ${id('owned')}.
In owned, \`lucidc build\` compiles the project and has Clarinet validate it.
`);
  const ownedAt = n => lines(ownedLucid)[n - 1].trim();
  const ownedJson = lucidc(['import', id('owned'), '--api', api, '--out', 'owned-json', '--message-format', 'json']);
  assert.equal(ownedJson.status, 0, ownedJson.stderr);
  const ownedBlock = `(define-read-only (owners) (list (let ((o '${nodeDeployer})) o) OWNER))`;
  assert.deepEqual(outputOf(ownedJson.stdout).notes.map(n => [n.kind, n.line, ownedAt(n.lucid_line), n.definition]), [
    ['address', 2, `const OWNER = '${nodeDeployer};`, 'owner'],
    ['address', 7, `require(tx.sender == '${nodeDeployer}, err(401));`, 'set-fee'],
    ['address', 10, `return '${nodeDeployer}.feed.get_price();`, 'price'],
    ['address', 12, `return who == '${nodeDeployer}.pool;`, 'is-pool'],
    ['clarity', 15, ownedBlock, 'owners'],
    ['address', 15, ownedBlock, null],
  ]);
  for (const [n, text] of [[5, `const OWNER = '${nodeDeployer};`], [11, `require(tx.sender == '${nodeDeployer}, err(401));`],
    [18, `return '${nodeDeployer}.feed.get_price();`], [27, `return who == '${nodeDeployer}.pool;`], [37, 'clarity {']]) {
    assert.deepEqual([ownedAt(n), ownedAt(n + 1)], [addressNote, text], ownedLucid);
  }
  assert.equal(lines(ownedLucid).filter(l => l.trim() === addressNote).length, 5, ownedLucid);
  assert.ok(ownedLucid.includes(`    const OTHER = '${OTHER};\n`) && ownedLucid.includes(`    readonly fn feed_price(): Result<uint, uint> {\n        return '${nodeDeployer}.feed.get_price();`), ownedLucid);
  const ownedBuilt = run(['build', '--clarinet', clarinet], join(here, 'owned'));
  assert.equal(ownedBuilt.status, 0, ownedBuilt.stdout + ownedBuilt.stderr);
  const ownedVm = await initSimnet(ownedBuilt.stdout.trim(), true, {trackCosts: false, trackCoverage: false});
  assert.equal(compared(ownedVm.getContractsInterfaces().get(`${ownedVm.deployer}.owned`)), compared(faces.get('owned')));
  assert.equal(read(ownedVm, 'owned', 'price'), '(ok u100)');
  const ownedInto = join(here, 'owned-into');
  mkdirSync(join(ownedInto, 'src'), {recursive: true});
  writeFileSync(join(ownedInto, 'lucid.json'), `{\n  "lucidc": "${version}",\n  "epoch": "4.1",\n  "out_dir": "contracts",\n  "contracts": [\n    { "name": "main", "source": "src/Main.luc" }\n  ]\n}\n`);
  writeFileSync(join(ownedInto, 'src', 'Main.luc'), `import owned from '${id('owned')};\n\ncontract Main {\n    readonly fn price(): Result<uint, uint> {\n        return owned.price();\n    }\n}\n`);
  assert.equal(run(['deps', 'add', id('owned'), '--api', api], ownedInto).status, 0);
  const ownedIn = run(['import', id('owned'), '--api', api, '--into', 'lucid.json', '--message-format', 'json'], ownedInto);
  assert.equal(ownedIn.status, 0, ownedIn.stderr);
  assert.deepEqual(outputOf(ownedIn.stdout).notes.map(n => n.kind), ['clarity']);
  assert.ok(!readFileSync(join(ownedInto, 'deps', 'Owned.luc'), 'utf8').includes(addressNote));
  // Then made yours (step 22e): what `lucidc import` writes in a new project, the Lucid without
  // the lines of its address notes, which `lucidc own` lists instead; the same dependencies, their
  // files byte for byte; the same Clarity published by `lucidc build`, Clarinet included; the
  // main contract calls the copy, whose interface is the original's.
  const ownedBuild = run(['build', '--clarinet', clarinet], ownedInto);
  assert.equal(ownedBuild.status, 0, ownedBuild.stdout + ownedBuild.stderr);
  assert.ok(existsSync(join(ownedInto, 'contracts', `${id('owned')}.clar`)));
  const ownedMine = run(['own', id('owned'), '--message-format', 'json'], ownedInto);
  assert.equal(ownedMine.status, 0, ownedMine.stderr);
  const mine = outputOf(ownedMine.stdout);
  assert.deepEqual([mine.schema, mine.type, mine.compiler, mine.manifest], [1, 'own', version, 'lucid.json']);
  assert.deepEqual(mine.contracts, [{id: id('owned'), name: 'owned', source: 'src/Owned.luc', copied_from: 'deps/Owned.luc', already: false, kept_for: []}]);
  assert.deepEqual(mine.files, ['lucid.json', 'src/Owned.luc', 'src/Main.luc']);
  assert.deepEqual(mine.removed, ['deps/Owned.luc', `contracts/${id('owned')}.clar`]);
  assert.deepEqual(mine.rewritten, [{file: 'src/Main.luc', id: id('owned'), lines: [1]}]);
  const mineLucid = readFileSync(join(ownedInto, 'src', 'Owned.luc'), 'utf8');
  assert.equal(mineLucid, lines(ownedLucid).filter(l => l.trim() !== addressNote).join('\n'));
  const mineAt = n => lines(mineLucid)[n - 1].trim();
  assert.deepEqual(mine.notes.map(n => [n.kind, n.principal, mineAt(n.line)]), [
    ['address', nodeDeployer, `const OWNER = '${nodeDeployer};`],
    ['address', nodeDeployer, `require(tx.sender == '${nodeDeployer}, err(401));`],
    ['contract', id('feed'), `return '${nodeDeployer}.feed.get_price();`],
    ['contract', id('feed'), `return '${nodeDeployer}.feed.get_price();`],
    ['contract', id('pool'), `return who == '${nodeDeployer}.pool;`],
    ['address', nodeDeployer, ownedBlock],
  ]);
  const manifestOf = folder => manifestAt(join(folder, 'lucid.json'));
  assert.deepEqual(manifestOf(ownedInto).contracts, [{name: 'main', source: 'src/Main.luc'}, ...manifestOf(join(here, 'owned')).contracts]);
  assert.deepEqual(manifestOf(ownedInto).dependencies, manifestOf(join(here, 'owned')).dependencies);
  for (const file of [`${id('feed')}.clar`, `${id('feed')}.json`]) {
    assert.equal(readFileSync(join(ownedInto, 'deps', file), 'utf8'), readFileSync(join(here, 'owned', 'deps', file), 'utf8'), file);
  }
  assert.deepEqual(readdirSync(join(ownedInto, 'deps')).sort(), [`${id('feed')}.clar`, `${id('feed')}.json`, `${id('owned')}.json`]);
  assert.equal(readFileSync(join(ownedInto, 'src', 'Main.luc'), 'utf8'), 'import owned from .owned;\n\ncontract Main {\n    readonly fn price(): Result<uint, uint> {\n        return owned.price();\n    }\n}\n');
  const mineBuilt = run(['build', '--clarinet', clarinet], ownedInto);
  assert.equal(mineBuilt.status, 0, mineBuilt.stdout + mineBuilt.stderr);
  assert.equal(readFileSync(join(ownedInto, 'contracts', 'owned.clar'), 'utf8'), readFileSync(join(here, 'owned', 'contracts', 'owned.clar'), 'utf8'));
  assert.deepEqual(readdirSync(join(ownedInto, 'contracts')).sort(), ['main.clar', 'owned.clar']);
  const mineVm = await initSimnet(mineBuilt.stdout.trim(), true, {trackCosts: false, trackCoverage: false});
  assert.equal(compared(mineVm.getContractsInterfaces().get(`${mineVm.deployer}.owned`)), compared(faces.get('owned')));
  assert.equal(read(mineVm, 'main', 'price'), '(ok u100)');
  assert.equal(read(mineVm, 'owned', 'price'), read(ownedVm, 'owned', 'price'));

  // A file: `.feed` stays a contract of the project, which must be given.
  const local = join(files, 'local');
  mkdirSync(local);
  cpSync(join(files, 'vault.clar'), join(local, 'vault.clar'));
  cpSync(join(files, 'feed.clar'), join(local, 'feed.clar'));
  writeFileSync(join(local, 'feed.json'), JSON.stringify(faces.get('feed')));
  writeFileSync(join(local, 'vault.json'), JSON.stringify(faces.get('vault')));
  const unnamed = lucidc(['import', join(local, 'vault.clar'), '--interface', join(local, 'vault.json'), '--out', 'local']);
  assert.equal(unnamed.status, 1);
  assert.equal(unnamed.stderr, `lucidc: error: contracts called and not given: \`.feed\`, called by ${join(local, 'vault.clar')}; ` +
    'give the source of each one with --dep NAME=FILE.clar, its interface beside it as FILE.json\n');
  assert.ok(!existsSync(join(here, 'local')));
  const given = lucidc(['import', join(local, 'vault.clar'), '--interface', join(local, 'vault.json'), '--dep', `feed=${join(local, 'feed.clar')}`, '--out', 'local']);
  assert.equal(given.status, 0, given.stderr);
  const localLucid = readFileSync(join(here, 'local', 'src', 'Vault.luc'), 'utf8');
  assert.ok(localLucid.includes('.feed.get_price()') && localLucid.includes('who == .pool'), localLucid);
  assert.ok(manifestAt(join(here, 'local', 'lucid.json')).dependencies.some(d => d.name === 'feed' && d.source === 'deps/feed.clar'));
  assert.ok(localLucid.startsWith('// Imported from vault.clar.\n\n'), localLucid);
  const localBuilt = run(['build', '--clarinet', clarinet], join(here, 'local'));
  assert.equal(localBuilt.status, 0, localBuilt.stdout + localBuilt.stderr);
  // Its version from the interface; without either, refused.
  const noVersion = lucidc(['import', join(local, 'feed.clar'), '--out', 'feed']);
  assert.equal(noVersion.status, 1);
  assert.match(noVersion.stderr, /its version of Clarity, which changes how it reads: --clarity-version N, 1 to 7, or an interface that gives it/);

  // An interface that the Lucid does not give: refused, nothing written; written with
  // --allow-abi-change, the difference listed.
  const other = {...faces.get('vault'), variables: faces.get('vault').variables.map(v => (v.name === 'total' ? {...v, type: 'int128'} : v))};
  writeFileSync(join(local, 'other.json'), JSON.stringify(other));
  const withOther = ['import', join(local, 'vault.clar'), '--interface', join(local, 'other.json'), '--dep', `feed=${join(local, 'feed.clar')}`, '--out', 'changed'];
  const changed = lucidc(withOther);
  assert.equal(changed.status, 1);
  assert.equal(changed.stderr, `lucidc: error: the interface of src/Vault.luc is not that of ${join(local, 'vault.clar')}: the variable \`total\`: \`uint\` in the Lucid, \`int\` in the original; ` +
    'nothing is written, and --allow-abi-change writes the project with these differences, which its report lists\n');
  assert.ok(!existsSync(join(here, 'changed')));
  const allowed = lucidc([...withOther, '--allow-abi-change', '--message-format', 'json']);
  assert.equal(allowed.status, 0, allowed.stderr);
  assert.deepEqual(outputOf(allowed.stdout).interface, {compared: true, same: false, differences: ['the variable `total`: `uint` in the Lucid, `int` in the original']});
  assert.ok(!existsSync(join(here, 'changed', 'IMPORT.md')));

  // --into (step 17j): a project that reads the vault, fetched by `lucidc deps add` with the feed
  // that it calls. The feed refused first, which the vault, deployed in epoch 2.1, calls; the vault
  // converted at its id, its Lucid in deps/, its source removed and its interface kept, listed by no entry (step 17m),
  // its entry moved to the contracts, the interface of the feed written as served, where it comes from on its first line, `.vault` written by its id; then the feed, the
  // dependencies left with the pool, never deployed. Built by `lucidc build`, Clarinet deploying
  // each Lucid at its id, and called: the results of the originals. Then a file of a project,
  // converted under the name that the manifest gives it, and the refusals.
  const into = join(here, 'into');
  mkdirSync(join(into, 'src'), {recursive: true});
  writeFileSync(join(into, 'lucid.json'), `{\n  "lucidc": "${version}",\n  "epoch": "4.1",\n  "out_dir": "contracts",\n  "contracts": [\n    { "name": "main", "source": "src/Main.luc" }\n  ]\n}\n`);
  writeFileSync(join(into, 'src', 'Main.luc'), `import vault from '${id('vault')};\n\ncontract Main {\n    readonly fn age(): uint {\n        return vault.age();\n    }\n}\n`);
  const inProject = args => run(args, into);
  assert.equal(inProject(['deps', 'add', id('vault'), '--api', api]).status, 0);
  const fetchedManifest = readFileSync(join(into, 'lucid.json'), 'utf8');
  const intoAll = join(here, 'into-all');
  cpSync(into, intoAll, {recursive: true});
  const intoRefused = join(here, 'into-refused');
  cpSync(into, intoRefused, {recursive: true});
  const fetchedTree = treeOf(into);
  const early = inProject(['import', id('feed'), '--api', api, '--into', 'lucid.json']);
  assert.equal(early.status, 1);
  assert.equal(early.stderr, `lucidc: error: \`${id('vault')}\` (epoch 2.1) uses \`${id('feed')}\`: convert \`${id('vault')}\` first\n`);
  assert.equal(readFileSync(join(into, 'lucid.json'), 'utf8'), fetchedManifest);
  const moved = inProject(['import', id('vault'), '--api', api, '--into', 'lucid.json', '--message-format', 'json']);
  assert.equal(moved.status, 0, moved.stderr);
  const movedReport = outputOf(moved.stdout);
  assert.deepEqual([movedReport.contract, movedReport.into, movedReport.out], [id('vault'), 'lucid.json', undefined]);
  assert.deepEqual(movedReport.files, ['lucid.json', 'deps/Vault.luc', `deps/${id('feed')}.json`, `deps/${id('vault')}.json`]);
  assert.deepEqual(movedReport.removed, [`deps/${id('vault')}.clar`]);
  assert.deepEqual(movedReport.dependencies, []);
  assert.deepEqual(movedReport.interface, {compared: true, same: true, differences: []});
  assert.equal(readFileSync(join(into, 'lucid.json'), 'utf8'), `{
  "lucidc": "${version}",
  "epoch": "4.1",
  "out_dir": "contracts",
  "contracts": [
    { "name": "main", "source": "src/Main.luc" },
    { "name": "${id('vault')}", "source": "deps/Vault.luc" }
  ],
  "dependencies": [
    { "name": "${id('feed')}", "source": "deps/${id('feed')}.clar", "publish_height": 40 },
    { "name": "${id('pool')}", "deployed": false }
  ]
}
`);
  assert.deepEqual(readdirSync(join(into, 'deps')).sort(), [`${id('feed')}.clar`, `${id('feed')}.json`, `${id('vault')}.json`, 'Vault.luc']);
  assert.deepEqual(dependencyAt(join(into, 'deps', `${id('feed')}.json`)), faces.get('feed'));
  assert.deepEqual(dependencyAt(join(into, 'deps', `${id('vault')}.json`)), faces.get('vault'));
  const movedLucid = readFileSync(join(into, 'deps', 'Vault.luc'), 'utf8');
  for (const text of [`'${id('feed')}.get_price()`, `who == '${id('pool')}`, `who == '${id('vault')}`]) {
    assert.ok(movedLucid.includes(text), `the Lucid holds \`${text}\`:\n${movedLucid}`);
  }
  assert.ok(movedLucid.startsWith(`// Imported from ${id('vault')}.\n\n`), movedLucid);
  const movedAt = n => lines(movedLucid)[n - 1].trim();
  assert.deepEqual(movedReport.notes.map(n => [n.line, movedAt(n.lucid_line)]), [[7, 'opened = block.tenure_height;'], [17, 'return block.tenure_height - opened;']]);
  const feedIn = inProject(['import', id('feed'), '--api', api, '--into', 'lucid.json']);
  assert.equal(feedIn.status, 0, feedIn.stderr);
  assert.equal(feedIn.stdout, `lucid.json: ${id('feed')}, deployed in Clarity 2 at height 40, converted into the project at its id
  lucid.json: \`${id('feed')}\` among the contracts, written in Lucid
  deps/Feed.luc: 2 definitions in Lucid, 0 in \`clarity\` blocks, 0 migrations
  removed: deps/${id('feed')}.clar; the original stays on chain
  deps/${id('feed')}.json: the interface of the original, kept to compare with; no dependency
The type checker gives deps/Feed.luc the interface of ${id('feed')}.
\`lucidc build\` deploys it at ${id('feed')} in Clarinet's simnet, in place of the original: the contracts that name it are unchanged. On chain, only the owner of ${nodeDeployer} can deploy a contract there.
`);
  assert.deepEqual(manifestAt(join(into, 'lucid.json')).dependencies, [{name: id('pool'), deployed: false}]);
  assert.deepEqual(readdirSync(join(into, 'deps')).sort(), ['Feed.luc', `${id('feed')}.json`, `${id('vault')}.json`, 'Vault.luc']);
  assert.deepEqual(readdirSync(join(into, 'src')), ['Main.luc']);
  // Several ids (step 23b), the feed given first: the vault, which calls it from epoch 2.1,
  // converts first, then the feed, in one command; the same files as the two commands above. With
  // a contract that the import refuses, the vault converted before it: nothing written.
  const all = run(['import', id('feed'), id('vault'), id('feed'), '--api', api, '--into', 'lucid.json'], intoAll);
  assert.equal(all.status, 0, all.stderr);
  assert.deepEqual(lines(all.stdout).filter(l => l.startsWith('lucid.json: ')), [
    `lucid.json: ${id('vault')}, deployed in Clarity 2 at height 41, converted into the project at its id`,
    `lucid.json: ${id('feed')}, deployed in Clarity 2 at height 40, converted into the project at its id`,
  ]);
  assert.ok(all.stdout.endsWith(`\n\`lucidc build\` deploys each at its id in Clarinet's simnet, in place of the original: the contracts that name them are unchanged. On chain, only the owner of ${nodeDeployer} can deploy a contract there.\n`), all.stdout);
  assert.deepEqual(treeOf(intoAll), treeOf(into));
  const refusedAll = run(['import', id('vault'), id('old'), '--api', api, '--into', 'lucid.json'], intoRefused);
  assert.equal(refusedAll.status, 1);
  assert.match(refusedAll.stderr, new RegExp(`^${id('old')}:3:1: error: the import is refused: \`at-block\``));
  assert.deepEqual(treeOf(intoRefused), fetchedTree);
  const intoBuilt = run(['build', '--clarinet', clarinet], into);
  assert.equal(intoBuilt.status, 0, intoBuilt.stdout + intoBuilt.stderr);
  // The interfaces kept are no dependency: Clarinet requires each id once, the Lucid's, in epoch
  // 4.1 and Clarity 7, not the original's of deps/.
  const workspace = intoBuilt.stdout.trim();
  assert.deepEqual([...readFileSync(workspace, 'utf8').matchAll(/contract_id = "([^"]+)"/g)].map(m => m[1]), [id('vault'), id('feed')]);
  for (const name of ['vault', 'feed']) {
    assert.deepEqual(JSON.parse(readFileSync(join(dirname(workspace), '.cache', 'requirements', `${id(name)}.json`), 'utf8')), {epoch: 'Epoch41', clarity_version: 'Clarity7'});
  }
  const both = await initSimnet(intoBuilt.stdout.trim(), true, {trackCosts: false, trackCoverage: false});
  assert.equal(read(both, id('vault'), 'price'), '(ok u100)');
  assert.equal(read(originals, 'vault', 'price'), '(ok u100)');
  assert.equal(read(both, id('vault'), 'is-self', [principalCV(id('vault'))]), 'true');
  assert.equal(read(both, 'main', 'age'), read(both, id('vault'), 'age'));
  // A contract of the project already, the options of a new project, a project that does not compile.
  for (const [args, message] of [
    [['import', id('vault'), '--api', api, '--into', 'lucid.json'], `\`${id('vault')}\` is a contract of lucid.json already, written in Lucid`],
    [['import', id('old'), id('feed'), '--api', api, '--into', 'lucid.json'], `\`${id('feed')}\` is a contract of lucid.json already, written in Lucid`],
    [['import', id('vault'), '--api', api, '--into', 'lucid.json', '--out', 'x'], '--out writes a new project; --into converts into one: give one of them'],
    [['import', 'feed.clar', '--into', 'lucid.json', '--dep', 'x=y.clar'], '--dep is for a new project: with --into, the project gives the contracts that the file calls'],
  ]) {
    const result = inProject(args);
    assert.equal(result.status, 1, args.join(' '));
    assert.equal(result.stderr, `lucidc: error: ${message}\n`);
  }
  // Made yours (step 22e): the feed alone, a copy in src/, which the vault, at its id, does not
  // call: it names the original, which stays, untouched; built with Clarinet, the copy and the
  // original called. Then the vault: its entry renamed, its source moved to src/, as no contract
  // left at its id names it, the copy of the feed written by its name in it, its id written by its
  // name in the main contract, the Clarity published for it removed, the pool of the original's
  // deployer noted; and the original of the feed, which no contract left at an id names then, its
  // copy in the project, removed with it. Built with Clarinet, both deployed from the simnet's
  // deployer, and called: the results of the originals.
  const intoTree = () => Object.fromEntries(readdirSync(into, {recursive: true, withFileTypes: true})
    .filter(e => e.isFile() && !join(e.parentPath, e.name).startsWith(join(into, 'build')))
    .map(e => [join(e.parentPath, e.name), readFileSync(join(e.parentPath, e.name), 'utf8')]));
  const beforeOwn = intoTree();
  const feedMine = inProject(['own', id('feed')]);
  assert.equal(feedMine.status, 0, feedMine.stderr);
  assert.equal(feedMine.stdout, `lucid.json: ${id('feed')} made yours
  lucid.json: \`feed\` added, a copy of \`${id('feed')}\`, its source src/Feed.luc
  src/Feed.luc: copied from deps/Feed.luc
  lucid.json: \`${id('feed')}\` stays at its id: \`${id('vault')}\` names it
\`lucidc build\` deploys \`feed\` from the address of the project's deployer, and the project's own contracts call it; on chain, the original stays as deployed.
`);
  const afterFeed = intoTree();
  for (const [path, text] of Object.entries(beforeOwn)) {
    if (path !== join(into, 'lucid.json')) assert.equal(afterFeed[path], text, path);
  }
  assert.equal(afterFeed[join(into, 'src', 'Feed.luc')], beforeOwn[join(into, 'deps', 'Feed.luc')]);
  assert.deepEqual(manifest(JSON.parse(afterFeed[join(into, 'lucid.json')]), 'after feed').contracts.map(c => c.name), ['main', id('vault'), id('feed'), 'feed']);
  const feedBuilt = run(['build', '--clarinet', clarinet], into);
  assert.equal(feedBuilt.status, 0, feedBuilt.stdout + feedBuilt.stderr);
  const withFeed = await initSimnet(feedBuilt.stdout.trim(), true, {trackCosts: false, trackCoverage: false});
  assert.equal(read(withFeed, 'feed', 'get-price'), read(originals, 'feed', 'get-price'));
  assert.equal(read(withFeed, id('vault'), 'price'), '(ok u100)');
  const vaultMine = inProject(['own', id('vault')]);
  assert.equal(vaultMine.status, 0, vaultMine.stderr);
  assert.equal(vaultMine.stdout, `lucid.json: ${id('vault')} made yours
  lucid.json: \`${id('vault')}\` renamed \`vault\`, its source src/Vault.luc
  src/Vault.luc: moved from deps/Vault.luc
  lucid.json: the entry of \`${id('feed')}\` removed: \`feed\` is its copy, and no contract left at an id names it
  src/Main.luc: \`'${id('vault')}\` written \`.vault\` at line 1
  src/Vault.luc: \`'${id('feed')}\` written \`.feed\` at line 24; \`'${id('vault')}\` written \`.vault\` at line 32
  removed: deps/Vault.luc, deps/Feed.luc, contracts/${id('vault')}.clar, contracts/${id('feed')}.clar
  src/Vault.luc: \`${id('pool')}\`, at line 28: a contract of the original's deployer: a copy deployed from another address still names the one deployed there
\`lucidc build\` deploys \`vault\` from the address of the project's deployer, and the project's own contracts call it; on chain, the original stays as deployed.
`);
  assert.equal(readFileSync(join(into, 'lucid.json'), 'utf8'), `{
  "lucidc": "${version}",
  "epoch": "4.1",
  "out_dir": "contracts",
  "contracts": [
    { "name": "main", "source": "src/Main.luc" },
    { "name": "vault", "source": "src/Vault.luc" },
    { "name": "feed", "source": "src/Feed.luc" }
  ],
  "dependencies": [
    { "name": "${id('pool')}", "deployed": false }
  ]
}
`);
  assert.deepEqual(readdirSync(join(into, 'deps')).sort(), [`${id('feed')}.json`, `${id('vault')}.json`]);
  assert.deepEqual(readdirSync(join(into, 'src')).sort(), ['Feed.luc', 'Main.luc', 'Vault.luc']);
  assert.equal(readFileSync(join(into, 'src', 'Vault.luc'), 'utf8'), movedLucid.replaceAll(`'${id('vault')}`, '.vault').replaceAll(`'${id('feed')}`, '.feed'));
  assert.deepEqual(readdirSync(join(into, 'contracts')).sort(), ['feed.clar', 'main.clar']);
  const mineBoth = run(['build', '--clarinet', clarinet], into);
  assert.equal(mineBoth.status, 0, mineBoth.stdout + mineBoth.stderr);
  const ours = await initSimnet(mineBoth.stdout.trim(), true, {trackCosts: false, trackCoverage: false});
  assert.equal(compared(ours.getContractsInterfaces().get(`${ours.deployer}.vault`)), compared(faces.get('vault')));
  assert.equal(read(ours, 'vault', 'price'), '(ok u100)');
  assert.equal(read(ours, 'vault', 'is-self', [principalCV(`${ours.deployer}.vault`)]), 'true');
  assert.equal(read(ours, 'main', 'age'), read(ours, 'vault', 'age'));
  // Refused: the ids that the project no longer holds, and the arguments.
  for (const [args, message] of [
    [['own', id('vault')], `\`${id('vault')}\` is not a contract of lucid.json: \`lucidc own\` makes yours a contract that the project holds in Lucid at its id; \`lucidc import ${id('vault')} --into lucid.json\` converts a dependency there`],
    [['own', id('feed')], `\`${id('feed')}\` is not a contract of lucid.json: \`lucidc own\` makes yours a contract that the project holds in Lucid at its id; \`lucidc import ${id('feed')} --into lucid.json\` converts a dependency there`],
    [['own'], '`lucidc own` takes the id of each contract to make yours, ADDRESS.name'],
    [['own', id('vault'), '--into', 'x'], 'unknown argument for own `--into`'],
  ]) {
    const result = inProject(args);
    assert.equal(result.status, 1, args.join(' '));
    assert.equal(result.stderr, `lucidc: error: ${message}\n`);
  }
  assert.match(inProject(['own', '--help']).stdout, /^Usage: lucidc own ADDRESS\.name… /);
  // A file of a project, a dependency under its name: converted under that name, its version from
  // the `.json` beside it, the file and its `.json` removed; it reads a contract written in Lucid.
  const fileInto = join(here, 'file-into');
  mkdirSync(join(fileInto, 'src'), {recursive: true});
  mkdirSync(join(fileInto, 'clarity'));
  writeFileSync(join(fileInto, 'lucid.json'), `{\n  "lucidc": "${version}",\n  "contracts": [\n    { "name": "main", "source": "src/Main.luc" }\n  ],\n  "dependencies": [\n    { "name": "tally", "source": "clarity/counter.clar" }\n  ]\n}\n`);
  writeFileSync(join(fileInto, 'src', 'Main.luc'), 'contract Main {\n    readonly fn base(): uint {\n        return 40;\n    }\n}\n');
  writeFileSync(join(fileInto, 'clarity', 'counter.clar'), ';; Counts from the base of main (Clarity 2).\n(define-data-var count uint u0)\n(define-public (bump) (begin (var-set count (+ (var-get count) u1)) (ok (var-get count))))\n(define-read-only (total) (+ (var-get count) (contract-call? .main base)))\n');
  writeFileSync(join(fileInto, 'clarity', 'counter.json'), '{"epoch":"Epoch21","clarity_version":"Clarity2"}\n');
  const fileIn = run(['import', 'clarity/counter.clar', '--into', 'lucid.json'], fileInto);
  assert.equal(fileIn.status, 0, fileIn.stderr);
  assert.ok(fileIn.stdout.startsWith('lucid.json: clarity/counter.clar, in Clarity 2, deployed as `tally`, converted into the project\n'), fileIn.stdout);
  assert.deepEqual(readdirSync(join(fileInto, 'clarity')), []);
  assert.equal(readFileSync(join(fileInto, 'lucid.json'), 'utf8'), `{\n  "lucidc": "${version}",\n  "contracts": [\n    { "name": "main", "source": "src/Main.luc" },\n    { "name": "tally", "source": "src/Tally.luc" }\n  ]\n}\n`);
  assert.ok(readFileSync(join(fileInto, 'src', 'Tally.luc'), 'utf8').includes('.main.base()'));
  // A file of the folder that the manifest does not list, from another folder: named after it,
  // removed.
  writeFileSync(join(fileInto, 'clarity', 'extra.clar'), '(define-read-only (two) u2)\n');
  const extra = lucidc(['import', join('file-into', 'clarity', 'extra.clar'), '--into', join('file-into', 'lucid.json'), '--clarity-version', '7']);
  assert.equal(extra.status, 0, extra.stderr);
  assert.deepEqual(readdirSync(join(fileInto, 'clarity')), []);
  assert.ok(readFileSync(join(fileInto, 'lucid.json'), 'utf8').includes('{ "name": "extra", "source": "src/Extra.luc" }'));
  const fileBuilt = run(['build', '--clarinet', clarinet], fileInto);
  assert.equal(fileBuilt.status, 0, fileBuilt.stdout + fileBuilt.stderr);

  // A contract that a contract it names calls back (step 19a): the original kept among the
  // dependencies at its height, as on chain, where that contract calls it, so that the project
  // builds with no request to a node, every request sent to a proxy that does not answer. Into a
  // project, the Lucid takes the original's id, and no dependency keeps it (the build of that
  // project is left: a contract of the project is published after the dependencies of its epoch,
  // PLAN.md, Later).
  const offline = {...process.env, HTTPS_PROXY: 'http://127.0.0.1:9', HTTP_PROXY: 'http://127.0.0.1:9'};
  const market = lucidc(['import', id('market'), '--api', api]);
  assert.equal(market.status, 0, market.stderr);
  assert.ok(market.stdout.includes(`\n  deps/${id('market')}.clar: ${id('market')}, published at height 43, called by ${id('launcher')}\n`), market.stdout);
  assert.deepEqual(manifestAt(join(here, 'market', 'lucid.json')).dependencies, [
    {name: id('market'), source: `deps/${id('market')}.clar`, publish_height: 43},
    {name: id('launcher'), source: `deps/${id('launcher')}.clar`, publish_height: 44},
  ]);
  assert.equal(readFileSync(join(here, 'market', 'deps', `${id('market')}.clar`), 'utf8'), MARKET);
  const marketBuilt = spawnSync(compiler, ['build', '--clarinet', clarinet], {cwd: join(here, 'market'), encoding: 'utf8', env: offline});
  assert.equal(marketBuilt.status, 0, marketBuilt.stdout + marketBuilt.stderr);
  const marketVm = await initSimnet(marketBuilt.stdout.trim(), true, {trackCosts: false, trackCoverage: false});
  assert.equal(compared(marketVm.getContractsInterfaces().get(`${marketVm.deployer}.market`)), compared(faces.get('market')));
  assert.equal(read(marketVm, id('launcher'), 'reserve'), '(ok u10)');
  assert.equal(read(originals, 'launcher', 'reserve'), '(ok u10)');
  const callBack = join(here, 'call-back');
  mkdirSync(join(callBack, 'src'), {recursive: true});
  writeFileSync(join(callBack, 'lucid.json'), `{\n  "lucidc": "${version}",\n  "epoch": "4.1",\n  "out_dir": "contracts",\n  "contracts": [\n    { "name": "main", "source": "src/Main.luc" }\n  ]\n}\n`);
  writeFileSync(join(callBack, 'src', 'Main.luc'), 'contract Main {\n    readonly fn base(): uint {\n        return 40;\n    }\n}\n');
  const marketIn = run(['import', id('market'), '--api', api, '--into', 'lucid.json'], callBack);
  assert.equal(marketIn.status, 0, marketIn.stderr);
  const callBackManifest = manifestAt(join(callBack, 'lucid.json'));
  assert.deepEqual([callBackManifest.contracts.map(c => c.name), callBackManifest.dependencies.map(d => d.name)], [['main', id('market')], [id('launcher')]]);
  assert.deepEqual(readdirSync(join(callBack, 'deps')).sort(), ['Market.luc', `${id('launcher')}.clar`, `${id('launcher')}.json`, `${id('market')}.json`]);
  // Made yours where its dependency calls the original back (step 22e): the project of the
  // market, its dependencies converted at their ids, the launcher then the market, as the
  // playground's Convert all to Lucid converts them; the launcher made yours: a copy, which calls
  // the market of the project, the copy already, of the same interface. The two originals name
  // each other and nothing else at an id names them: both go, their sources in deps/ with them.
  // Built with Clarinet and called: the copy, the results of the original.
  const marketOwn = join(here, 'market-own');
  cpSync(join(here, 'market'), marketOwn, {recursive: true});
  for (const name of ['launcher', 'market']) {
    const converted = run(['import', id(name), '--api', api, '--into', 'lucid.json'], marketOwn);
    assert.equal(converted.status, 0, converted.stderr);
  }
  // The same cycle in one command (step 23b): the market and the launcher given together, each
  // converted at its id, the same files as one command after the other in that order, the JSON
  // report of each in the order converted; built with Clarinet, each Lucid at its id, no
  // dependency left, and called: the launcher reads the market's reserve through it.
  const marketAll = join(here, 'market-all'), marketSeq = join(here, 'market-seq');
  cpSync(join(here, 'market'), marketAll, {recursive: true});
  cpSync(join(here, 'market'), marketSeq, {recursive: true});
  for (const name of ['market', 'launcher']) {
    const converted = run(['import', id(name), '--api', api, '--into', 'lucid.json'], marketSeq);
    assert.equal(converted.status, 0, converted.stderr);
  }
  const cycle = run(['import', id('market'), id('launcher'), '--api', api, '--into', 'lucid.json', '--message-format', 'json'], marketAll);
  assert.equal(cycle.status, 0, cycle.stderr);
  const cycleReport = outputOf(cycle.stdout);
  assert.deepEqual([cycleReport.type, cycleReport.into, cycleReport.imports.map(i => [i.contract, i.files[1], i.interface.same])],
    ['import', 'lucid.json', [[id('market'), 'deps/Market.luc', true], [id('launcher'), 'deps/Launcher.luc', true]]]);
  assert.deepEqual([cycleReport.files, cycleReport.removed], [
    ['lucid.json', 'deps/Market.luc', `deps/${id('market')}.json`, 'deps/Launcher.luc', `deps/${id('launcher')}.json`],
    [`deps/${id('market')}.clar`, `deps/${id('launcher')}.clar`],
  ]);
  assert.deepEqual(treeOf(marketAll), treeOf(marketSeq));
  assert.deepEqual([manifestOf(marketAll).contracts.map(c => c.name), manifestOf(marketAll).dependencies], [['market', id('market'), id('launcher')], undefined]);
  const cycleBuilt = run(['build', '--clarinet', clarinet], marketAll);
  assert.equal(cycleBuilt.status, 0, cycleBuilt.stdout + cycleBuilt.stderr);
  const cycleVm = await initSimnet(cycleBuilt.stdout.trim(), true, {trackCosts: false, trackCoverage: false});
  assert.equal(read(cycleVm, id('launcher'), 'reserve'), read(originals, 'launcher', 'reserve'));
  assert.equal(read(cycleVm, id('market'), 'is-launcher', [principalCV(id('launcher'))]), 'true');
  const atTheirIds = Object.fromEntries(['deps/Launcher.luc', 'deps/Market.luc', 'src/Market.luc'].map(p => [p, readFileSync(join(marketOwn, p), 'utf8')]));
  const launcherMine = run(['own', id('launcher'), '--message-format', 'json'], marketOwn);
  assert.equal(launcherMine.status, 0, launcherMine.stderr);
  const launcherReport = outputOf(launcherMine.stdout);
  assert.deepEqual(launcherReport.contracts, [{id: id('launcher'), name: 'launcher', source: 'src/Launcher.luc', copied_from: 'deps/Launcher.luc', already: false, kept_for: []}]);
  assert.deepEqual(launcherReport.originals_removed, [id('launcher'), id('market')]);
  assert.deepEqual([launcherReport.files, launcherReport.removed], [['lucid.json', 'src/Launcher.luc', 'src/Market.luc'], ['deps/Launcher.luc', 'deps/Market.luc']]);
  assert.deepEqual(manifestOf(marketOwn).contracts, [{name: 'market', source: 'src/Market.luc'}, {name: 'launcher', source: 'src/Launcher.luc'}]);
  assert.equal(readFileSync(join(marketOwn, 'src', 'Launcher.luc'), 'utf8'), atTheirIds['deps/Launcher.luc'].replaceAll(`'${id('market')}`, '.market'));
  assert.equal(readFileSync(join(marketOwn, 'src', 'Market.luc'), 'utf8'), atTheirIds['src/Market.luc'].replaceAll(`'${id('launcher')}`, '.launcher'));
  assert.deepEqual(readdirSync(join(marketOwn, 'deps')).sort(), [`${id('launcher')}.json`, `${id('market')}.json`]);
  const launcherBuilt = run(['build', '--clarinet', clarinet], marketOwn);
  assert.equal(launcherBuilt.status, 0, launcherBuilt.stdout + launcherBuilt.stderr);
  const launcherVm = await initSimnet(launcherBuilt.stdout.trim(), true, {trackCosts: false, trackCoverage: false});
  assert.equal(compared(launcherVm.getContractsInterfaces().get(`${launcherVm.deployer}.launcher`)), compared(faces.get('launcher')));
  assert.equal(read(launcherVm, 'launcher', 'reserve'), read(originals, 'launcher', 'reserve'));
  assert.equal(read(launcherVm, 'market', 'is-launcher', [principalCV(`${launcherVm.deployer}.launcher`)]), 'true');
  assert.ok(!launcherVm.getContractsInterfaces().has(id('launcher')) && !launcherVm.getContractsInterfaces().has(id('market')));

  // Arguments refused, and the help.
  for (const [args, message] of [
    [['import'], '`lucidc import` takes the id of a deployed contract, ADDRESS.name, or a Clarity file, FILE.clar'],
    [['import', id('vault'), '--name', 'x'], `--name is for a Clarity file: the node gives the source of \`${id('vault')}\`, its interface, its version and the contracts that it names`],
    [['import', join(local, 'vault.clar'), '--api', api], `--api is for a deployed contract, ADDRESS.name; \`${join(local, 'vault.clar')}\` is a file`],
    [['import', id('vault'), '--api', 'http://node'], '--api takes the URL of a node, https://…, not `http://node`'],
    [['import', id('vault'), id('feed'), '--api', api], `\`lucidc import\` writes one contract into a new project; --into lucid.json converts several deployed contracts into a project: \`${id('feed')}\` is one too many`],
    [['import', id('vault'), join(local, 'vault.clar'), '--into', 'lucid.json'], `--into converts one Clarity file, or deployed contracts by their ids, ADDRESS.name: \`${join(local, 'vault.clar')}\` is not an id`],
    [['import', join(local, 'vault.clar'), '--clarity-version', '8'], '--clarity-version takes 1 to 7, not `8`'],
    [['import', join(local, 'vault.clar'), '--clarity-version', '2', '--out', 'no-json', '--dep', `${id('feed')}=${join(files, 'feed.clar')}`],
      `--dep ${id('feed')}: ${join(files, 'feed.json')} is missing, which gives a deployed contract its Clarity version: its interface, or {"epoch":…,"clarity_version":…}`],
  ]) {
    const result = lucidc(args);
    assert.equal(result.status, 1, args.join(' '));
    assert.equal(result.stderr, `lucidc: error: ${message}\n`);
  }
  const help = run(['import', '--help']);
  assert.equal(help.status, 0);
  assert.match(help.stdout, /^Usage: lucidc import ADDRESS\.name /);
  assert.match(run(['--help']).stdout, /\n {7}lucidc import ADDRESS\.name \| FILE\.clar /);
  assert.match(run(['--help']).stdout, /\n {7}lucidc own ADDRESS\.name… /);
  console.log('import: the command against a node on disk: a contract and the feed of its deployer, its project built with Clarinet, the interface ' +
    'and a call the same; where it comes from on its first line, its code run at deployment in `init` and its migrations under comments at their lines; the folder refused; --keep-names; refused at its line and not deployed, nothing written; ' +
    'JSON; the address of its deployer that a contract writes, noted at each line, its project built with Clarinet, and none at its id; ' +
    'a file, its `.feed` given or missing; an interface that differs, refused, then written with --allow-abi-change; ' +
    '--into: the feed refused before the vault that calls it, the vault then the feed converted at their ids, their Lucid in deps/, their interfaces kept, built with Clarinet, which requires each id once, and called, ' +
    'the same given together, the feed first, in one command, the same files, and nothing written when one is refused, ' +
    'a file of a project converted under its name, one that it does not list from another folder, 4 refusals; ' +
    'a contract that its dependency calls back, kept among the dependencies and built offline, and converted into a project at its id, not kept; ' +
    'the market and the launcher that calls it back converted together at their ids, the same files as one after the other, built with Clarinet and called; 8 arguments refused; ' +
    'lucidc own: the contract converted at its id made what lucidc import writes in a new project, its address notes listed, the same Clarity built with Clarinet and called; ' +
    'the feed alone, a copy, its original kept for the vault at its id, built with Clarinet and both called; then the vault, its copy calling the feed\'s, both originals removed, built with Clarinet and called; ' +
    'the launcher that calls back the market of a new project made yours, a copy calling the visitor\'s market, the two originals removed, built with Clarinet and called; 4 refusals');
}

const part = process.argv[2];
if (!part || part === 'cases') await theCases();
if (!part || part === 'corpus') await theCorpus();
if (!part || part === 'command') await theCommand();
if (failures) {
  console.log(`import: ${failures} failures`);
  process.exit(1);
}
console.log('import: OK');
