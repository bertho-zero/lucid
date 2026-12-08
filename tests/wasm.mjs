// The playground (v0.15, step 15d-3a): the compiler built for WebAssembly (wasm/build.sh) gives
// what the native compiler gives, Clarinet apart, on every example of lucid.json with the files it
// imports and the contracts it calls, and on every Lucid program that tests/docs.mjs compiles
// (`docs.mjs --programs`), through `compile`; and through `build` (v0.16, step 16a), on every
// project: each manifest of the repository, with the files it reaches (`../deps` included), the
// templates of `lucidc new`, and manifests broken or unusual; and through `edit` (v0.16, step
// 16b-2), the manifests of `lucidc new` edited in place; and through `deps` (v0.16, step 16b-3),
// dependencies fetched from a node on disk as `lucidc deps add` fetches them.
//
// The native compiler runs each program with Clarinet and `--message-format json`, and builds
// each project, copied into a folder of its own, with `lucidc build`. The module must give, with
// `validated: false`:
//   - the same diagnostics, those of Clarinet aside (an error of the generated contract, a lint),
//     a path of a project relative to its manifest, as the module is given it; an error of a
//     manifest at the same place in it (v0.16, step 16b-1);
//   - the same Clarity, byte for byte, when Clarinet accepts it (for a project, what `lucidc
//     build` writes in `out_dir`, or in its generation without one); a program or a project that
//     only Clarinet refuses has its Clarity in the module, counted apart;
//   - no contract when a stage of Lucid refuses the program or the project.
// The Clarity of the examples is also that of examples/clarity, and the Clarity of a project of
// the repository that has an `out_dir`, its published files. The size of the module, raw and
// gzip, its instantiation and the compile and build times are printed.
//
// Usage: node tests/wasm.mjs   (LUCID_WASM: the module, target/wasm32-unknown-unknown/wasm/
// lucidc.wasm by default; LUCIDC and CLARINET as for the other suites)
import assert from 'node:assert/strict';
import {execFile, spawnSync} from 'node:child_process';
import {cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync} from 'node:fs';
import {dirname, isAbsolute, join, relative, resolve, sep} from 'node:path';
import {fileURLToPath} from 'node:url';
import {gzipSync} from 'node:zlib';
import {load} from '../wasm/lucidc.mjs';
import {temporaryFolder} from './temporary.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const wasm = resolve(process.env.LUCID_WASM || join(root, 'target/wasm32-unknown-unknown/wasm/lucidc.wasm'));
assert.ok(existsSync(wasm), `${wasm} is missing: build it with wasm/build.sh`);
const temporary = temporaryFolder('lucid-wasm-');

const bytes = readFileSync(wasm);
const started = performance.now();
const lucidc = await load(bytes);
const instantiation = performance.now() - started;
assert.deepEqual(WebAssembly.Module.imports(new WebAssembly.Module(bytes)), [], 'the module imports nothing');

// A program: the file compiled, the folder it is compiled in, the arguments after it, and the
// files the module is given, by the path the compiler reads them at.
const cases = [];
const text = path => readFileSync(path, 'utf8');

// The examples, each as lucid.json deploys it, with the contracts it imports by name.
const manifest = JSON.parse(text(join(root, 'lucid.json')));
const sources = (folder, prefix) => readdirSync(join(root, folder), {withFileTypes: true}).flatMap(e =>
  e.isDirectory() ? sources(join(folder, e.name)) : e.name.endsWith('.luc') ? [join(folder, e.name)] : []);
const examples = Object.fromEntries(sources('examples').map(f => [f, text(join(root, f))]));
for (const {name, source} of manifest.contracts) {
  const args = ['--contract-name', name];
  const seen = new Set([name]);
  const calls = file => {
    for (const [, called] of examples[file].matchAll(/\bfrom\s+\.([\w-]+)\s*;/g)) {
      const dep = manifest.contracts.find(c => c.name === called.replace(/_/g, '-'));
      if (!dep || seen.has(dep.name)) continue;
      seen.add(dep.name);
      args.push('--dep', `${dep.name}=${dep.source}`);
      calls(dep.source);
    }
  };
  calls(source);
  cases.push({where: source, cwd: root, name: source, args, files: examples, published: join(root, manifest.out_dir, `${name}.clar`)});
}

// The programs of the documentation, in a folder each, with the Clarity dependencies they name
// (tests/docs/deps) and the .json beside them.
const listed = spawnSync(process.execPath, [join(here, 'docs.mjs'), '--programs'], {encoding: 'utf8'});
assert.equal(listed.status, 0, listed.stderr);
for (const [index, line] of listed.stdout.trim().split('\n').entries()) {
  const program = JSON.parse(line);
  const cwd = join(temporary, String(index));
  for (const [file, content] of Object.entries(program.files)) {
    mkdirSync(dirname(join(cwd, file)), {recursive: true});
    writeFileSync(join(cwd, file), content);
  }
  const files = {...program.files};
  for (const [i, arg] of program.args.entries()) {
    const path = arg === '--dep' ? program.args[i + 1].split('=').slice(1).join('=') : null;
    if (!path || !isAbsolute(path)) continue;
    for (const file of [path, path.replace(/\.clar$/, '.json')]) if (existsSync(file)) files[file] = text(file);
  }
  cases.push({...program, cwd, files});
}

// The input of the module for a program.
function input({name, args, files}) {
  const {[name]: source, ...others} = files;
  const given = {file: name, source, files: others, dependencies: []};
  for (let i = 0; i < args.length; i += 2) {
    const [option, value] = [args[i], args[i + 1]];
    if (option === '--dep') {
      const [dep, ...path] = value.split('=');
      given.dependencies.push({name: dep, file: path.join('=')});
    } else if (option === '--contract-name') given.contract_name = value;
    else if (option === '--doc-comments') given.doc_comments = value;
    else throw new Error(`${option}: not an option of the playground`);
  }
  return given;
}

// The native compiler, two at a time.
const native = c => new Promise(done => {
  execFile(compiler, [c.name, '--clarinet', clarinet, '--message-format', 'json', ...c.args], {cwd: c.cwd, encoding: 'utf8', maxBuffer: 1 << 26}, (error, stdout, stderr) => {
    done({status: error ? error.code ?? 1 : 0, clarity: stdout, diagnostics: stderr.split('\n').filter(Boolean).map(l => JSON.parse(l))});
  });
});
const natives = [];
for (let i = 0; i < cases.length; i += 2) natives.push(...await Promise.all(cases.slice(i, i + 2).map(native)));

const failures = [];
const counts = {clarity: 0, refused: 0, clarinet: 0};
const times = [];
for (const [i, c] of cases.entries()) {
  const before = performance.now();
  const out = lucidc.compile(input(c));
  times.push(performance.now() - before);
  const made = natives[i];
  const problem = message => failures.push(`${c.where} (${c.name}): ${message}`);
  if (out.validated !== false) problem('`validated` is not false');
  const lucid = made.diagnostics.filter(d => d.origin !== 'clarinet');
  try {
    assert.deepEqual(out.diagnostics, lucid);
  } catch {
    problem(`the diagnostics differ:\n--- native:\n${lucid.map(d => d.rendered).join('\n')}\n--- wasm:\n${out.diagnostics.map(d => d.rendered).join('\n')}`);
  }
  const errors = made.diagnostics.filter(d => d.severity === 'error');
  if (made.status === 0) {
    counts.clarity++;
    if (out.contracts[0]?.clarity !== made.clarity) problem(`the Clarity differs:\n--- native:\n${made.clarity}--- wasm:\n${out.contracts[0]?.clarity}`);
  } else if (errors.length && errors.every(d => d.origin === 'clarinet')) {
    counts.clarinet++;
    if (!out.contracts.length) problem('refused by Clarinet only, natively, but the module gives no contract');
  } else {
    counts.refused++;
    if (out.contracts.length) problem('refused natively, but the module gives a contract');
  }
  if (c.published) {
    for (const contract of out.contracts) {
      const file = join(root, manifest.out_dir, `${contract.name}.clar`);
      if (contract.clarity !== text(file)) problem(`the Clarity of ${contract.name} is not ${file}`);
    }
  }
}

// The projects (v0.16, step 16a), each in a folder of its own, `project-N` in the temporary folder:
// the files it holds there, laid out as in the repository, and the folder of its manifest.
const projects = [];
const projectsFolder = realpathSync(temporary);
const projectFolder = () => join(projectsFolder, `project-${projects.length}`);
// The manifests of the repository, with the folders that their paths reach: the folder of each
// contract and dependency, whole (`examples/` for lucid.json, `../deps` for the corpus), but the
// generations of `build/`. The published files of `out_dir` are left out, so that the native
// build writes them again.
const manifests = [];
(function find(folder) {
  for (const e of readdirSync(join(root, folder), {withFileTypes: true})) {
    if (e.isDirectory() && !e.name.startsWith('.') && !['node_modules', 'target', 'build', 'site'].includes(e.name)) find(join(folder, e.name));
    else if (e.name === 'lucid.json') manifests.push(join(folder, e.name));
  }
})('');
for (const path of manifests.sort()) {
  const top = projectFolder();
  const home = dirname(path);
  const setup = JSON.parse(text(join(root, path)));
  const reached = new Set([path]);
  for (const {source} of [...setup.contracts, ...(setup.dependencies ?? [])]) {
    const file = relative(root, resolve(root, home, source));
    reached.add(dirname(file) === '.' ? file : dirname(file));
  }
  const kept = f => !relative(root, f).split(sep).some(part => part === 'build' || part === 'node_modules');
  for (const copied of reached) cpSync(join(root, copied), join(top, copied), {recursive: true, filter: kept});
  for (const {name} of setup.out_dir ? setup.contracts : []) rmSync(join(top, home, setup.out_dir, `${name}.clar`), {force: true});
  projects.push({where: path, top, dir: join(top, home), repository: join(root, home)});
}
// The templates of `lucidc new`, written by the native compiler.
for (const template of ['token', 'nft', 'marketplace', 'dao']) {
  const top = projectFolder();
  mkdirSync(top);
  const created = spawnSync(compiler, ['new', template, '--template', template], {cwd: top, encoding: 'utf8'});
  assert.equal(created.status, 0, created.stderr);
  projects.push({where: `lucidc new --template ${template}`, top, dir: join(top, template)});
}
// Manifests broken or unusual, and each step of a build that they reach.
const A = 'contract Alpha {\n    state count: uint = 0;\n    public fn bump(): Result<bool, uint> {\n        count += 1;\n        return ok(true);\n    }\n}\n';
const B = 'contract Beta {\n    readonly fn value(): uint {\n        return 1;\n    }\n}\n';
const WARN = 'contract Gamma {\n    readonly fn value(): uint {\n        let unused = 1;\n        return 2;\n    }\n    private fn idle(): uint {\n        return 3;\n    }\n}\n';
const SYNTAX = 'contract Delta {\n    readonly fn value(): uint {\n        return 1 +;\n    }\n}\n';
const TYPES = 'contract Epsilon {\n    readonly fn value(): uint {\n        return true;\n    }\n}\n';
const DOC = '/// Zeta, documented.\ncontract Zeta {\n    /// The value.\n    readonly fn value(): uint {\n        return 1;\n    }\n}\n';
const MODULE = 'const CAP = 5u;\nconst UNUSED_HERE = 6u;\n';
const USES = 'import { CAP } from "./lib/Caps.luc";\ncontract Eta {\n    readonly fn cap(): uint {\n        return CAP;\n    }\n}\n';
const LOST = 'import { CAP } from "./lib/Lost.luc";\ncontract Iota {\n    readonly fn cap(): uint {\n        return CAP;\n    }\n}\n';
const SERVICE = '(define-read-only (price) (ok u7))\n';
const CALLER = 'import service from .service;\ncontract Theta {\n    readonly fn price(): Result<uint, uint> {\n        return service.price();\n    }\n}\n';
const alpha = '{"name": "alpha", "source": "A.luc"}';
const made = {
  'a legacy key': {'lucid.json': `{"denyWarnings": true, "contracts": [${alpha}]}`, 'A.luc': A},
  'an unknown key': {'lucid.json': `{"contracts": [${alpha}], "colour": 1}`, 'A.luc': A},
  'not JSON': {'lucid.json': '{"contracts": [', 'A.luc': A},
  'no manifest': {'A.luc': A},
  'no contract': {'lucid.json': '{"contracts": []}'},
  'a Lucid dependency': {'lucid.json': `{"contracts": [${alpha}], "dependencies": [{"name": "beta", "source": "B.luc"}]}`, 'A.luc': A, 'B.luc': B},
  'a bad doc_comments': {'lucid.json': `{"contracts": [${alpha}], "doc_comments": "some"}`, 'A.luc': A},
  'a pin to 0.14.0': {'lucid.json': `{"lucidc": "0.14.0", "contracts": [${alpha}]}`, 'A.luc': A},
  'a pin that is no version': {'lucid.json': `{"lucidc": "latest", "contracts": [${alpha}]}`, 'A.luc': A},
  'epoch 4.0': {'lucid.json': `{"epoch": "4.0", "contracts": [${alpha}]}`, 'A.luc': A},
  'an unknown name in allow': {'lucid.json': `{"allow": ["no-such-warning"], "contracts": [${alpha}]}`, 'A.luc': A},
  'two contracts with one name': {'lucid.json': `{"contracts": [${alpha}, {"name": "alpha", "source": "B.luc"}]}`, 'A.luc': A, 'B.luc': B},
  'a source that the project lacks': {'lucid.json': `{"contracts": [${alpha}, {"name": "beta", "source": "src/Missing.luc"}]}`, 'A.luc': A},
  'a module that the project lacks': {'lucid.json': '{"contracts": [{"name": "iota", "source": "src/Iota.luc"}]}', 'src/Iota.luc': LOST},
  'a syntax error beside a type error': {'lucid.json': '{"contracts": [{"name": "delta", "source": "D.luc"}, {"name": "epsilon", "source": "E.luc"}]}', 'D.luc': SYNTAX, 'E.luc': TYPES},
  'warnings': {'lucid.json': `{"out_dir": "out", "contracts": [${alpha}, {"name": "gamma", "source": "G.luc"}]}`, 'A.luc': A, 'G.luc': WARN},
  'warnings under deny_warnings': {'lucid.json': '{"deny_warnings": true, "contracts": [{"name": "gamma", "source": "G.luc"}]}', 'G.luc': WARN},
  'allow silencing them': {'lucid.json': '{"out_dir": "out", "deny_warnings": true, "allow": ["unused-private", "unused-binding"], "contracts": [{"name": "gamma", "source": "G.luc"}]}', 'G.luc': WARN},
  'doc comments published': {'lucid.json': '{"out_dir": "out", "doc_comments": "full", "contracts": [{"name": "zeta", "source": "Z.luc"}]}', 'Z.luc': DOC},
  'a module imported from src/lib': {'lucid.json': '{"out_dir": "out", "contracts": [{"name": "eta", "source": "src/Eta.luc"}]}', 'src/Eta.luc': USES, 'src/lib/Caps.luc': MODULE},
  'a Clarity dependency': {'lucid.json': '{"out_dir": "out", "contracts": [{"name": "theta", "source": "T.luc"}], "dependencies": [{"name": "service", "source": "deps/service.clar"}]}', 'T.luc': CALLER, 'deps/service.clar': SERVICE},
  'a known contract declared': {'lucid.json': `{"contracts": [${alpha}], "dependencies": [{"name": "SP000000000000000000002Q6VF78.pox-5", "source": "deps/pox-5.clar"}]}`, 'A.luc': A, 'deps/pox-5.clar': SERVICE},
  // The errors of a manifest at their place in it (v0.16, step 16b-1), on several lines.
  'a syntax error on its line': {'lucid.json': `{\n  "contracts": [\n    ${alpha}\n  ];\n}\n`, 'A.luc': A},
  'an entry without source': {'lucid.json': '{\n  "contracts": [\n    {"name": "alpha"}\n  ]\n}\n', 'A.luc': A},
  'an unknown key in an entry': {'lucid.json': '{"contracts": [{"name": "alpha", "source": "A.luc", "path": "A.luc"}]}', 'A.luc': A},
  'a name of the wrong type': {'lucid.json': '{"contracts": [{"name": 7, "source": "A.luc"}]}', 'A.luc': A},
  'contracts as an object': {'lucid.json': `{"contracts": ${alpha}}`, 'A.luc': A},
  'an invalid deployment name': {'lucid.json': '{"contracts": [{"name": "Al pha", "source": "A.luc"}]}', 'A.luc': A},
  'a dependency named twice': {'lucid.json': `{"contracts": [${alpha}], "dependencies": [{"name": "service", "source": "deps/service.clar"}, {"name": "service", "source": "deps/service.clar"}]}`, 'A.luc': A, 'deps/service.clar': SERVICE},
  'a name with accents': {'lucid.json': '{\n  "contracts": [\n    {"name": "\u00e9t\u00e9", "source": "A.luc"}\n  ]\n}\n', 'A.luc': A},
  // A Clarity dependency that the project lacks, refused at its source in the manifest, in the
  // module as natively (v0.16, step 16b-2): its source, or the interface of a deployed contract.
  'a Clarity dependency that the project lacks': {'lucid.json': '{\n  "contracts": [\n    {"name": "theta", "source": "T.luc"}\n  ],\n  "dependencies": [\n    {"name": "service", "source": "deps/service.clar"}\n  ]\n}\n', 'T.luc': CALLER},
  'a deployed contract without its interface': {'lucid.json': `{"contracts": [${alpha}], "dependencies": [{"name": "SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.service", "source": "deps/service.clar"}]}`, 'A.luc': A, 'deps/service.clar': SERVICE},
};
for (const [where, given] of Object.entries(made)) {
  const top = projectFolder();
  mkdirSync(top);
  for (const [file, content] of Object.entries(given)) {
    mkdirSync(dirname(join(top, file)), {recursive: true});
    writeFileSync(join(top, file), content);
  }
  projects.push({where, top, dir: top});
}

// The input of the module for a project: the files of its folder that a build may read, by their
// path from the folder of the manifest.
function project({top, dir}) {
  const files = {};
  for (const e of readdirSync(top, {recursive: true, withFileTypes: true})) {
    const path = join(e.parentPath, e.name);
    if (e.isFile() && /\.(luc|clar|json)$/.test(e.name)) files[relative(dir, path)] = text(path);
  }
  return {manifest: 'lucid.json', files};
}
const inputs = projects.map(project);
// The native build of a project, two at a time; the Clarity it wrote, by contract: the files of
// `out_dir`, or those of its generation.
const built = p => new Promise(done => {
  const manifest = join(p.dir, 'lucid.json');
  execFile(compiler, ['build', '--manifest', manifest, '--clarinet', clarinet, '--message-format', 'json'], {cwd: p.dir, encoding: 'utf8', maxBuffer: 1 << 26}, (error, stdout, stderr) => {
    const clarity = {};
    if (!error) {
      const setup = JSON.parse(text(manifest));
      const generation = join(p.dir, 'build', setup.epoch ?? '4.1');
      const folder = setup.out_dir ? join(p.dir, setup.out_dir) : join(generation, text(join(generation, 'CURRENT')).trim(), 'contracts');
      for (const {name} of setup.contracts) clarity[name] = text(join(folder, `${name}.clar`));
    }
    done({status: error ? error.code ?? 1 : 0, clarity, diagnostics: stderr.split('\n').filter(Boolean).map(l => JSON.parse(l))});
  });
});
const builds = [];
for (let i = 0; i < projects.length; i += 2) builds.push(...await Promise.all(projects.slice(i, i + 2).map(built)));

// A path of the native diagnostics, absolute, as the module is given it: from the manifest's folder.
const relativeTo = ({top, dir}, value) => {
  const folder = top.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const path = new RegExp(`${folder}/([^"\\s:]*)`, 'g');
  return JSON.parse(JSON.stringify(value).replace(path, (_, file) => relative(dir, join(top, file))));
};
const tally = {clarity: 0, contracts: 0, refused: 0, clarinet: 0, diagnostics: 0, published: 0, placed: 0};
const buildTimes = {};
for (const [i, p] of projects.entries()) {
  const before = performance.now();
  const out = lucidc.build(inputs[i]);
  buildTimes[p.where] = performance.now() - before;
  const native = builds[i];
  const problem = message => failures.push(`${p.where} (project): ${message}`);
  if (out.validated !== false) problem('`validated` is not false');
  const lucid = relativeTo(p, native.diagnostics.filter(d => d.origin !== 'clarinet'));
  tally.diagnostics += lucid.length;
  // The errors of the manifest at their place in it (v0.16, step 16b-1).
  tally.placed += lucid.filter(d => d.origin === 'project' && d.file === 'lucid.json').length;
  try {
    assert.deepEqual(out.diagnostics, lucid);
  } catch {
    problem(`the diagnostics differ:\n--- native:\n${lucid.map(d => d.rendered).join('\n')}\n--- wasm:\n${out.diagnostics.map(d => d.rendered).join('\n')}`);
  }
  const errors = native.diagnostics.filter(d => d.severity === 'error');
  if (native.status === 0) {
    tally.clarity++;
    const names = Object.keys(native.clarity);
    if (JSON.stringify(out.contracts.map(c => c.name)) !== JSON.stringify(names)) problem(`the contracts are ${out.contracts.map(c => c.name)}, not ${names}`);
    for (const contract of out.contracts) {
      tally.contracts++;
      if (contract.clarity !== native.clarity[contract.name]) problem(`the Clarity of ${contract.name} differs:\n--- native:\n${native.clarity[contract.name]}--- wasm:\n${contract.clarity}`);
    }
  } else if (errors.length && errors.every(d => d.origin === 'clarinet')) {
    tally.clarinet++;
    if (!out.contracts.length) problem('refused by Clarinet only, natively, but the module gives no contract');
  } else {
    tally.refused++;
    if (out.contracts.length) problem('refused natively, but the module gives a contract');
  }
  // A project of the repository: its published Clarity.
  const setup = p.repository && JSON.parse(text(join(p.repository, 'lucid.json')));
  for (const contract of setup?.out_dir ? out.contracts : []) {
    tally.published++;
    const file = join(p.repository, setup.out_dir, `${contract.name}.clar`);
    if (contract.clarity !== text(file)) problem(`the Clarity of ${contract.name} is not ${file}`);
  }
}

// The manifests of `lucid new` edited as the playground edits them (v0.16, step 16b-2), their
// layout kept: a contract added after the others, its source renamed, then removed again; and
// `deny_warnings` removed, as the site removes it from the examples of the playground.
let edits = 0;
for (const p of projects.filter(p => p.where.startsWith('lucidc new'))) {
  const text = readFileSync(join(p.dir, 'lucid.json'), 'utf8');
  const problem = message => failures.push(`${p.where} (edit): ${message}`);
  const count = JSON.parse(text).contracts.length;
  const entry = '{ "name": "vault", "source": "src/Vault.luc" }';
  const added = lucidc.edit({manifest: text, add: ['contracts', {name: 'vault', source: 'src/Vault.luc'}]}).manifest;
  if (added !== text.replace(/ \}\n  \]\n\}\n$/, ` },\n    ${entry}\n  ]\n}\n`)) problem(`the contract is not added after the others:\n${added}`);
  const renamed = lucidc.edit({manifest: added, set: [['contracts', count, 'source'], 'src/Safe.luc']}).manifest;
  if (renamed !== added.replace('src/Vault.luc', 'src/Safe.luc')) problem(`the source is not renamed in place:\n${renamed}`);
  const removed = lucidc.edit({manifest: renamed, remove: ['contracts', count]}).manifest;
  if (removed !== text) problem(`the contract removed does not give the manifest back:\n${removed}`);
  const allowing = lucidc.edit({manifest: text, remove: ['deny_warnings']}).manifest;
  if (allowing === text || allowing !== text.replace('  "deny_warnings": true,\n', '')) problem(`deny_warnings is not removed in place:\n${allowing}`);
  edits += 4;
}
if (lucidc.edit({manifest: '{"contracts": [', remove: ['contracts', 0]}).error === undefined) failures.push('a manifest that is not JSON is edited');

// A dependency fetched (v0.16, step 16b-3): the module, given the answers of a node on disk, decides
// what `lucidc deps add --api file://…` decides against it, the network apart: the same contracts
// fetched in the same order, the same files, the same manifest once edited with `edit`, and the
// same refusals.
const node = join(temporary, 'node');
const nodeUrl = `file://${node}`;
const issuer = 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE';
const price = {name: 'get-price', access: 'read_only', args: [], outputs: {type: {response: {ok: 'uint128', error: 'uint128'}}}};
function deploy(name, source, functions, height) {
  for (const kind of ['interface', 'source']) mkdirSync(join(node, 'v2/contracts', kind, issuer), {recursive: true});
  writeFileSync(join(node, 'v2/contracts/interface', issuer, name), JSON.stringify({functions, variables: [], maps: [], fungible_tokens: [], non_fungible_tokens: [], epoch: 'Epoch30', clarity_version: 'Clarity3'}));
  writeFileSync(join(node, 'v2/contracts/source', issuer, name), JSON.stringify({source, publish_height: height, proof: ''}));
}
deploy('price-feed', '(define-read-only (get-price) (ok u100))\n', [price], 41);
deploy('price-oracle', ";; The feed of its deployer, the SIP-010 trait and the sBTC token.\n(use-trait ft 'SP3FBR2AGK5H9QBDH3EEN6DF8EK8JY7RX8QJ5SVTE.sip-010-trait-ft-standard.sip-010-trait)\n" +
  "(define-read-only (get-price) (contract-call? .price-feed get-price))\n(define-read-only (supply) (contract-call? 'SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token get-total-supply))\n",
  [price, {name: 'supply', access: 'read_only', args: [], outputs: {type: {response: {ok: 'uint128', error: 'none'}}}}], 42);
deploy('price-index', '(define-read-only (get-price) (contract-call? .price-oracle get-price))\n(define-read-only (direct) (contract-call? .price-feed get-price))\n', [price, {...price, name: 'direct'}], 43);
deploy('liar', '(define-read-only (get-price) (ok u1))\n', [price, {...price, name: 'set-price', access: 'public'}], 44);
const reader = '{\n  "contracts": [\n    { "name": "reader", "source": "Reader.luc" }\n  ]\n}\n';
// The module, the node's answers read from its files: what to write, or a refusal, and the
// contracts asked for, in order.
function moduleAdds(manifest, id) {
  const answers = {}, asked = [];
  for (;;) {
    const out = lucidc.deps({add: id, manifest, answers, api: nodeUrl});
    if (!out.next) return {...out, asked};
    asked.push(out.next.id);
    const [address, name] = out.next.id.split('.');
    const body = kind => (existsSync(join(node, 'v2/contracts', kind, address, name)) ? text(join(node, 'v2/contracts', kind, address, name)) : null);
    if (out.next.interface !== `${nodeUrl}/v2/contracts/interface/${address}/${name}`) failures.push(`deps: the interface of ${out.next.id} at ${out.next.interface}`);
    answers[out.next.id] = {interface: body('interface'), source: body('source')};
  }
}
let fetchedCases = 0;
const fetchedTally = {added: 0, contracts: 0, refused: 0};
for (const [label, id, before] of [
  ['a contract alone', `${issuer}.price-feed`, reader],
  ['a closure, what the compiler knows left out', `${issuer}.price-oracle`, reader],
  ['a closure, a contract named twice fetched once', `${issuer}.price-index`, reader],
  ['a closure, what the manifest has left out', `${issuer}.price-index`, reader.replace('  ]\n}', `  ],\n  "dependencies": [{"name": "${issuer}.price-feed", "source": "feed.clar"}]\n}`)],
  ['a contract that the node does not have', `${issuer}.nowhere`, reader],
  ['a contract that the compiler knows', 'SP000000000000000000002Q6VF78.pox-4', reader],
  ['a trait that the compiler gives Clarinet', 'SP2PABAF9FTAJYNFZH93XENAJ8FVY99RRM50D2JG9.nft-trait', reader],
  ['a source that does not declare its interface', `${issuer}.liar`, reader],
  ['a dependency already there', `${issuer}.price-feed`, reader.replace('  ]\n}', `  ],\n  "dependencies": [{"name": "${issuer}.price-feed", "source": "feed.clar"}]\n}`)],
  ['an id that is none', 'SP000000000000000000002Q6VF78', reader],
  ['a manifest that is not JSON', `${issuer}.price-feed`, '{"contracts": ['],
]) {
  fetchedCases++;
  const folder = join(temporary, `deps-${fetchedCases}`);
  mkdirSync(folder);
  writeFileSync(join(folder, 'lucid.json'), before);
  const added = spawnSync(compiler, ['deps', 'add', id, '--api', nodeUrl, '--message-format', 'json'], {cwd: folder, encoding: 'utf8'});
  const out = moduleAdds(before, id);
  const problem = message => failures.push(`deps (${label}): ${message}`);
  if (added.status === 0) {
    const written = Object.fromEntries((existsSync(join(folder, 'deps')) ? readdirSync(join(folder, 'deps')) : []).map(f => [`deps/${f}`, text(join(folder, 'deps', f))]));
    if (out.error) { problem(`refused by the module: ${out.error}`); continue; }
    if (JSON.stringify([...out.files].sort()) !== JSON.stringify(Object.entries(written).sort())) problem(`the files differ:\n--- native: ${Object.keys(written)}\n--- wasm: ${out.files.map(([path]) => path)}`);
    const edited = lucidc.edit({manifest: before, add: out.add}).manifest;
    if (edited !== text(join(folder, 'lucid.json'))) problem(`the manifest differs:\n--- native:\n${text(join(folder, 'lucid.json'))}--- wasm:\n${edited}`);
    if (`${out.written.join('\n')}\n` !== added.stdout) problem(`the lines differ:\n--- native:\n${added.stdout}--- wasm:\n${out.written.join('\n')}`);
    fetchedTally.added++;
    fetchedTally.contracts += out.asked.length;
    const fetchedIds = out.written.map(l => l.split(': ')[1].split(',')[0]);
    if (JSON.stringify(fetchedIds) !== JSON.stringify(out.asked)) problem(`asked ${out.asked}, wrote ${fetchedIds}`);
  } else {
    fetchedTally.refused++;
    const [refusal] = added.stderr.trim().split('\n').map(l => JSON.parse(l));
    const expected = refusal.file === 'lucid.json' ? `lucid.json: ${refusal.message}` : refusal.message;
    if (out.error !== expected) problem(`the refusal differs:\n--- native: ${expected}\n--- wasm: ${out.error ?? JSON.stringify(out)}`);
    if (text(join(folder, 'lucid.json')) !== before || existsSync(join(folder, 'deps'))) problem('natively, a refusal wrote something');
  }
}

if (failures.length) {
  console.error(failures.join('\n\n'));
  process.exit(1);
}
const examplesCount = cases.filter(c => c.published).length;
const sorted = [...times].sort((a, b) => a - b);
const ms = t => `${t.toFixed(1)} ms`;
console.log(`wasm: ${cases.length} programs (${examplesCount} examples, ${cases.length - examplesCount} of the documentation), ` +
  `the diagnostics of the native compiler, Clarinet apart · ${counts.clarity} with the same Clarity, ${counts.refused} refused, ` +
  `${counts.clarinet} refused by Clarinet only · module: ${bytes.length} bytes, ${gzipSync(bytes, {level: 9}).length} gzip · ` +
  `instantiation ${ms(instantiation)} · compile: first ${ms(times[0])}, median ${ms(sorted[Math.floor(sorted.length / 2)])}, ` +
  `max ${ms(sorted.at(-1))}`);
console.log(`wasm: ${projects.length} projects (${manifests.length} manifests of the repository, 4 templates of lucidc new, ` +
  `${Object.keys(made).length} made here), the diagnostics of lucidc build, Clarinet apart, ${tally.diagnostics} in all, ` +
  `${tally.placed} errors of a manifest at their place in it · ` +
  `${tally.clarity} built, ${tally.contracts} contracts with the same Clarity (${tally.published} published in the repository), ` +
  `${tally.refused} refused, ${tally.clarinet} refused by Clarinet only · build: lucid.json ${ms(buildTimes['lucid.json'])}, ` +
  `Esbee ${ms(buildTimes[join('corpus', 'esbee-bond-staker', 'lucid.json')])} · ${edits} edits of the manifests of lucidc new, their layout kept · ` +
  `${fetchedCases} dependencies asked of a node on disk as lucidc deps add asks them: ${fetchedTally.added} added (${fetchedTally.contracts} contracts fetched), ` +
  `the same files, lucid.json and lines, and ${fetchedTally.refused} refusals with the same message`);
