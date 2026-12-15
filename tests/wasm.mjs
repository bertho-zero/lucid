// The playground (v0.15, step 15d-3a): the compiler built for WebAssembly (wasm/build.sh) gives
// what the native compiler gives, Clarinet apart, on every example of lucid.json with the files it
// imports and the contracts it calls, and on every Lucid program that tests/docs.mjs compiles
// (`docs.mjs --programs`), through `compile`; and through `build` (v0.16, step 16a), on every
// project: each manifest of the repository, with the files it reaches (`../deps` included), the
// templates of `lucidc new`, and manifests broken or unusual; and through `edit` (v0.16, step
// 16b-2), the manifests of `lucidc new` edited in place; and through `deps` (v0.16, step 16b-3),
// dependencies fetched from a node on disk as `lucidc deps add` fetches them; and with what
// Clarinet found (v0.16, step 16f), `build` given in its field `clarinet` the report of the native
// `clarinet check` on each project, and, once wasm/clarinet/build.sh has built it, Clarinet's
// check for the playground compared with `clarinet check`; and through `format` (v0.16, step 16d),
// every source of the repository and variants of them formatted as `lucidc fmt` formats them, or
// refused as it refuses them; and through `import` (v0.17, step 17g), the cases of tests/import
// and contracts of a node on disk imported as `lucidc import` imports them: the same files, report
// and refusals; and through `docsSearch` and `docsRead` (v0.22, step 22g), once given the
// documentation that `lucidc docs export` writes, every query of the evaluation of `lucidc docs
// search` (tests/docsearch/eval.mjs) and the table of contents, a page, a section and the
// continuation of a long page: the same JSON as `lucidc docs`, the same sections in the same order;
// and through `tools` and `call` (v0.22, step 22h), the tools of an agent: the same definitions as
// `lucidc mcp`, and for each tool that runs in a page the same result or error on the same inputs.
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
//   - no contract when a stage of Lucid refuses the program or the project;
//   - for each contract of a project that the native build builds, the error catalogue of `lucidc
//     doc` (v0.21, step 21e), by which the run panel names the error that a call returns.
// The Clarity of the examples is also that of examples/clarity, and the Clarity of a project of
// the repository that has an `out_dir`, its published files. The size of the module, raw and
// gzip, its instantiation and the compile and build times are printed.
//
// With Clarinet (v0.16, step 16f): each project that the native build gives Clarinet, its report
// of `clarinet check --output json` kept (and that of the annotated copies), then given to the
// module (`clarinet`, `clarinet_annotated`): the module must give every diagnostic of `lucidc
// build`, those of Clarinet included, its lints relayed at their Lucid source, `@allow` and
// `unused-allow` with them, its errors at their place, and `validated` when the build succeeds.
// Then, if Clarinet's check for the playground is built (wasm/clarinet/build.sh), it checks each
// such project as the page does (wasm/clarinet/clarinet.mjs): the same diagnostics as `clarinet
// check` for each contract and dependency, and, given to the module, those of `lucidc build`.
//
// Usage: node tests/wasm.mjs   (LUCID_WASM: the module, target/wasm32-unknown-unknown/wasm/
// lucidc.wasm by default; CLARINET_PKG: the folder of Clarinet's check, target/clarinet/pkg by
// default, left out when it is not built; LUCIDC and CLARINET as for the other suites)
import assert from 'node:assert/strict';
import {execFile, spawn, spawnSync} from 'node:child_process';
import {chmodSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync} from 'node:fs';
import {basename, dirname, isAbsolute, join, relative, resolve, sep} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {isDeepStrictEqual} from 'node:util';
import {gzipSync} from 'node:zlib';
import {checkProject, deployments, epochOf, EPOCHS, prepare} from '../wasm/clarinet/clarinet.mjs';
import {load} from '../wasm/lucidc.mjs';
import {evaluation} from './docsearch/eval.mjs';
import {temporaryFolder} from './temporary.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, '..');
const bin = v => (v.includes('/') ? resolve(v) : v);
const compiler = bin(process.env.LUCIDC || join(root, 'target/release/lucidc'));
const clarinet = bin(process.env.CLARINET || 'clarinet');
const wasm = resolve(process.env.LUCID_WASM || join(root, 'target/wasm32-unknown-unknown/wasm/lucidc.wasm'));
assert.ok(existsSync(wasm), `${wasm} is missing: build it with wasm/build.sh`);
const clarinetPkg = resolve(process.env.CLARINET_PKG || join(root, 'target/clarinet/pkg'));
const temporary = temporaryFolder('lucid-wasm-');
// Clarinet for the native builds of the projects: each report of `check --output json` also
// written into CLARINET_REPORTS, numbered in its order (v0.16, step 16f).
const recorder = join(temporary, 'clarinet-recording');
writeFileSync(recorder, `#!/bin/bash
if [[ \$1 == check && -n \$CLARINET_REPORTS ]]; then
  out=\$("\$REAL_CLARINET" "\$@"); status=\$?
  mkdir -p "\$CLARINET_REPORTS"
  n=\$(ls "\$CLARINET_REPORTS" | wc -l)
  printf '%s\\n' "\$out" > "\$CLARINET_REPORTS/\$n.json"
  printf '%s\\n' "\$out"
  exit \$status
fi
exec "\$REAL_CLARINET" "\$@"
`);
chmodSync(recorder, 0o755);

const bytes = readFileSync(wasm);
const started = performance.now();
const lucidc = await load(bytes);
const instantiation = performance.now() - started;
assert.deepEqual(WebAssembly.Module.imports(new WebAssembly.Module(bytes)), [], 'the module imports nothing');
assert.equal(typeof lucidc.import, 'function', 'the module has no import');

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
const AT_ID = 'SP3TAX4GA66VA6NJDYKC67TS1E5GZ66V2ZQDQVAHF.price-feed';
const FEED_AT_ID = `contract PriceFeed {\n    state price: uint = 100;\n\n    readonly fn get_price(): Result<uint, uint> {\n        return ok(price);\n    }\n\n    readonly fn me(): bool {\n        return contract.self == '${AT_ID};\n    }\n}\n`;
const OMICRON = `import feed from '${AT_ID};\n\ncontract Omicron {\n    readonly fn price(): Result<uint, uint> {\n        return feed.get_price();\n    }\n}\n`;
// Dependencies at an address of their own (v0.18): one whose code at deployment pays from its
// deployer, whom the chain of the check funds; one that does not deploy there.
const PAYER = 'SP2DP6AHTRJD4JGPYYRDGWCACN4D3EV6SHWA94XCQ';
const paying = (name, source, lucid) => ({
  'lucid.json': `{"contracts": [{"name": "reader", "source": "R.luc"}], "dependencies": [{"name": "${PAYER}.${name}", "source": "deps/${PAYER}.${name}.clar", "publish_height": 7}]}`,
  [`deps/${PAYER}.${name}.clar`]: source, [`deps/${PAYER}.${name}.json`]: '{"epoch":"Epoch33","clarity_version":"Clarity3"}', 'R.luc': lucid,
});
const PAYS = paying('vault', '(define-read-only (reserve) (stx-get-balance (as-contract tx-sender)))\n(try! (stx-transfer? u1000000 tx-sender (as-contract tx-sender)))\n',
  `import vault from '${PAYER}.vault;\n\ncontract Reader {\n    readonly fn reserve(): uint {\n        return vault.reserve();\n    }\n}\n`);
const CLOSED = paying('gate', "(define-read-only (open) true)\n(asserts! (is-eq tx-sender 'SPW4P7SBWTYR7Q1C0KSWX3DGQ5WVRGZYJ4D0KGXZ) (err u7))\n",
  `import gate from '${PAYER}.gate;\n\ncontract Reader {\n    readonly fn open(): bool {\n        return gate.open();\n    }\n}\n`);
// The project of a contract converted, its original kept because a dependency calls it back (v0.19):
// the original names as values two contracts published after it; `pool` calls it back and names
// `router` as a value; `router`, published in the same block, calls `pool`. Listed before `pool`,
// as a fetch may list it. The chain of the check publishes them by their height, each after what
// it calls.
const CALLED_BACK = {
  'lucid.json': `{"contracts": [{"name": "keeper", "source": "K.luc"}], "dependencies": [${[['keeper', 50], ['router', 51], ['pool', 51]].map(([name, height]) => `{"name": "${PAYER}.${name}", "source": "deps/${PAYER}.${name}.clar", "publish_height": ${height}}`).join(', ')}]}`,
  'K.luc': 'contract Keeper {\n    readonly fn kept(): bool {\n        return true;\n    }\n}\n',
  [`deps/${PAYER}.keeper.clar`]: '(define-map approved principal bool)\n(map-set approved .pool true)\n(map-set approved .router true)\n(define-read-only (is-approved (who principal)) (ok (default-to false (map-get? approved who))))\n',
  [`deps/${PAYER}.pool.clar`]: '(define-constant NEXT .router)\n(define-read-only (approved) (contract-call? .keeper is-approved NEXT))\n',
  [`deps/${PAYER}.router.clar`]: '(define-read-only (route) (contract-call? .pool approved))\n',
  ...Object.fromEntries(['keeper', 'pool', 'router'].map(name => [`deps/${PAYER}.${name}.json`, '{"epoch":"Epoch21","clarity_version":"Clarity2"}'])),
};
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
  // A contract written in Lucid deployed at the id of a deployed contract (v0.17, step 17j), which
  // another calls by that id; one that names a contract of its address as `.name`, refused; one at
  // an id that Clarinet deploys itself, refused.
  'a contract deployed at an id': {'lucid.json': `{"out_dir": "out", "contracts": [{"name": "omicron", "source": "O.luc"}, {"name": "${AT_ID}", "source": "Feed.luc"}]}`, 'O.luc': OMICRON, 'Feed.luc': FEED_AT_ID},
  'a contract deployed at an id that names .name': {'lucid.json': `{"contracts": [{"name": "${AT_ID}", "source": "Feed.luc"}]}`, 'Feed.luc': FEED_AT_ID.replace(`'${AT_ID}`, '.omicron')},
  'a contract at an id that Clarinet deploys': {'lucid.json': '{"contracts": [{"name": "SM3VDXK3WZZSA84XXFKAFAF15NNZX32CTSG82JFQ4.sbtc-token", "source": "Feed.luc"}]}', 'Feed.luc': FEED_AT_ID},
  'a dependency that pays at deployment': PAYS,
  'a dependency that calls the contract converted back': CALLED_BACK,
};
// Projects that only Clarinet judges (v0.16, step 16f), compared with Clarinet only: the lints of
// tests/warnings/clarinet relayed at their Lucid source, one silenced by `@allow` and one
// `@allow` that silences nothing; errors that only Clarinet finds, in the `clarity` blocks of two
// contracts, in a Lucid annotation that a `clarity` block contradicts, in a Clarity dependency,
// and in one that does not deploy (v0.18); and a lint that `deny_warnings` refuses.
const warned = file => text(join(root, 'tests/warnings/clarinet', file));
const KAPPA = 'contract Kappa {\n    readonly fn add(x: uint): uint {\n        return clarity<uint> { (+ x 1) };\n    }\n}\n';
const LAMBDA = 'contract Lambda {\n    readonly fn twice(x: uint): uint {\n        let y = x * 2;\n        return clarity<uint> { (* y -1) };\n    }\n}\n';
const MU = 'contract Mu {\n    public fn shout(x: uint): Result<bool, uint> {\n        let shown: int = clarity<int> { (+ x u0) };\n        print(shown);\n        return ok(true);\n    }\n}\n';
const NU = 'import broken from .broken;\ncontract Nu {\n    readonly fn price(): Result<uint, uint> {\n        return broken.price();\n    }\n}\n';
const XI = 'contract Xi {\n    const SPARE = 5u;\n    readonly fn one(): uint {\n        return 1;\n    }\n}\n';
const judged = {
  'the lints of Clarinet relayed': {'lucid.json': '{"contracts": [{"name": "relayed", "source": "Relayed.luc"}], "dependencies": [{"name": "traits", "source": "traits.clar"}]}', 'Relayed.luc': warned('Relayed.luc'), 'Shared.luc': warned('Shared.luc'), 'traits.clar': warned('traits.clar')},
  'the lints of Clarinet placed, one silenced': {'lucid.json': '{"contracts": [{"name": "placed", "source": "src/Placed.luc"}]}', 'src/Placed.luc': warned('Placed.luc'), 'src/Single.luc': warned('Single.luc')},
  'two contracts refused by Clarinet in clarity blocks': {'lucid.json': '{"contracts": [{"name": "kappa", "source": "K.luc"}, {"name": "lambda", "source": "L.luc"}]}', 'K.luc': KAPPA, 'L.luc': LAMBDA},
  'a Lucid annotation refused by Clarinet': {'lucid.json': '{"contracts": [{"name": "mu", "source": "M.luc"}]}', 'M.luc': MU},
  'a Clarity dependency refused by Clarinet': {'lucid.json': '{"contracts": [{"name": "nu", "source": "N.luc"}], "dependencies": [{"name": "broken", "source": "deps/broken.clar"}]}', 'N.luc': NU, 'deps/broken.clar': '(define-read-only (price)\n  (ok (+ u1 1)))\n'},
  'a lint of Clarinet under deny_warnings': {'lucid.json': '{"deny_warnings": true, "contracts": [{"name": "xi", "source": "X.luc"}]}', 'X.luc': XI},
  'a dependency that does not deploy': CLOSED,
};
for (const [where, given] of [...Object.entries(made), ...Object.entries(judged)]) {
  const top = projectFolder();
  mkdirSync(top);
  for (const [file, content] of Object.entries(given)) {
    mkdirSync(dirname(join(top, file)), {recursive: true});
    writeFileSync(join(top, file), content);
  }
  projects.push({where, top, dir: top, judged: where in judged});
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
// Clarinet's reports of each build are kept in `reports-N` of the temporary folder.
const reportsOf = p => join(temporary, `reports-${projects.indexOf(p)}`);
const built = p => new Promise(done => {
  const manifest = join(p.dir, 'lucid.json');
  const env = {...process.env, REAL_CLARINET: clarinet, CLARINET_REPORTS: reportsOf(p)};
  execFile(compiler, ['build', '--manifest', manifest, '--clarinet', recorder, '--message-format', 'json'], {cwd: p.dir, env, encoding: 'utf8', maxBuffer: 1 << 26}, (error, stdout, stderr) => {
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
const tally = {clarity: 0, contracts: 0, refused: 0, clarinet: 0, diagnostics: 0, published: 0, placed: 0, errors: 0};
const buildTimes = {};
for (const [i, p] of projects.entries()) {
  const before = performance.now();
  const out = lucidc.build(inputs[i]);
  buildTimes[p.where] = performance.now() - before;
  const native = builds[i];
  const problem = message => failures.push(`${p.where} (project): ${message}`);
  if (p.judged) continue;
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
    // The error catalogue of each contract, for the run panel (v0.21, step 21e): that of `lucidc
    // doc`, each error with its names, its value, whether it is a code, and its summary, each link
    // `[name]` as code.
    const doc = spawnSync(compiler, ['doc', '--manifest', join(p.dir, 'lucid.json'), '--message-format', 'json'], {cwd: p.dir, encoding: 'utf8', maxBuffer: 1 << 26});
    if (doc.status !== 0) problem(`lucidc doc fails: ${doc.stderr}`);
    const references = doc.status === 0 ? JSON.parse(doc.stdout).contracts : [];
    for (const contract of out.contracts) {
      const summary = text => (text?.trim() ? text.replace(/\[([\w.-]+)\]/g, '`$1`') : null);
      const expected = (references.find(r => r.name === contract.name)?.errors ?? [])
        .map(e => ({name: e.name, clarity: e.clarity, value: e.value, code: e.code, summary: summary(e.doc?.summary)}));
      tally.errors += expected.length;
      if (!isDeepStrictEqual(contract.errors, expected)) problem(`the errors of ${contract.name} are not those of lucidc doc:\n--- native:\n${JSON.stringify(expected)}\n--- wasm:\n${JSON.stringify(contract.errors)}`);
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
// A pool never deployed, given to a call in a tuple (step 17i): recorded, as a value is.
deploy('price-router', '(define-private (check (entry {pool: principal, fee: uint})) (ok (get pool entry)))\n(define-public (route) (check {pool: .price-pool, fee: u3}))\n',
  [{name: 'route', access: 'public', args: [], outputs: {type: {response: {ok: 'principal', error: 'none'}}}}], 45);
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
  ['a contract never deployed, given to a call, recorded', `${issuer}.price-router`, reader],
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
    // `deps/ID.clar: ID, published…`, or `ID: not deployed, …`.
    const fetchedIds = out.written.map(l => (/^[^ ]+: not deployed, /.test(l) ? l.split(':')[0] : l.split(': ')[1].split(',')[0]));
    if (JSON.stringify(fetchedIds) !== JSON.stringify(out.asked)) problem(`asked ${out.asked}, wrote ${fetchedIds}`);
  } else {
    fetchedTally.refused++;
    const [refusal] = added.stderr.trim().split('\n').map(l => JSON.parse(l));
    const expected = refusal.file === 'lucid.json' ? `lucid.json: ${refusal.message}` : refusal.message;
    if (out.error !== expected) problem(`the refusal differs:\n--- native: ${expected}\n--- wasm: ${out.error ?? JSON.stringify(out)}`);
    if (text(join(folder, 'lucid.json')) !== before || existsSync(join(folder, 'deps'))) problem('natively, a refusal wrote something');
  }
}

// With Clarinet (v0.16, step 16f): the reports of `clarinet check` that each native build kept,
// that of its contracts, then that of their annotated copies, by deployment name, given to the
// module as the page gives it what Clarinet's check found.
const reportsFound = p => {
  const folder = reportsOf(p);
  if (!existsSync(folder)) return [];
  return readdirSync(folder).sort((a, b) => parseInt(a) - parseInt(b)).map(f => {
    // Of the two reports of a project whose contract holds code for the simnet only (v0.20, its
    // test files), the first: the contracts as deployed, which the page checks.
    const report = JSON.parse(text(join(folder, f)).split('\n')[0]);
    return Object.fromEntries(Object.entries(report.diagnostics ?? {}).map(([file, found]) => [basename(file, '.clar'), found]));
  });
};
const differ = (problem, what, expected, found) => problem(`${what} differ:\n--- native:\n${expected.map(d => d.rendered).join('\n')}\n--- wasm:\n${found.map(d => d.rendered).join('\n')}`);
const fed = {projects: 0, validated: 0, judged: 0, annotated: 0, lints: 0, errors: 0, idle: 0};
for (const [i, p] of projects.entries()) {
  const [clarinet, clarinet_annotated] = reportsFound(p);
  if (!clarinet) continue;
  const native = builds[i];
  const problem = message => failures.push(`${p.where} (with Clarinet's report): ${message}`);
  const out = lucidc.build({...inputs[i], clarinet, ...(clarinet_annotated && {clarinet_annotated})});
  const expected = relativeTo(p, native.diagnostics);
  fed.projects++;
  if (p.judged) fed.judged++;
  if (clarinet_annotated) fed.annotated++;
  fed.lints += expected.filter(d => d.origin === 'clarinet' && d.severity === 'warning').length;
  fed.errors += expected.filter(d => d.origin === 'clarinet' && d.severity === 'error').length;
  fed.idle += expected.filter(d => d.name === 'unused-allow' && /clarinet:/.test(d.message)).length;
  try {
    assert.deepEqual(out.diagnostics, expected);
  } catch {
    differ(problem, 'the diagnostics', expected, out.diagnostics);
  }
  if (out.validated !== (native.status === 0)) problem(`\`validated\` is ${out.validated}, but the native build exits with ${native.status}`);
  if (native.status === 0) {
    fed.validated++;
    for (const contract of out.contracts) {
      if (contract.clarity !== native.clarity[contract.name]) problem(`the Clarity of ${contract.name} differs`);
    }
  } else if (expected.some(d => d.severity === 'error' && d.origin === 'clarinet') && !out.contracts.length) {
    problem('refused by Clarinet, but the module gives no contract');
  }
}

// Clarinet's check for the playground (wasm/clarinet), once built: each project that the native
// build gave Clarinet, checked as the page checks it (wasm/clarinet/clarinet.mjs), with the lints
// of a build (`linter`), gives the report of `clarinet check` for each contract and dependency
// (the SIP traits apart), then, given to the module, the diagnostics of `lucidc build`.
let checks = null;
if (existsSync(join(clarinetPkg, 'clarinet.js'))) {
  const glue = await import(pathToFileURL(join(clarinetPkg, 'clarinet.js')).href);
  const bytes = readFileSync(join(clarinetPkg, 'clarinet_bg.wasm'));
  let started = performance.now();
  glue.initSync({module: bytes});
  const instantiated = performance.now() - started;
  const traitDir = join(root, 'src/traits');
  const traits = readdirSync(traitDir).filter(f => f.endsWith('.clar')).map(f => {
    const id = f.replace(/\.clar$/, '');
    const meta = JSON.parse(text(join(traitDir, `${id}.json`)));
    return {id, source: text(join(traitDir, f)), version: Number(String(meta.clarity_version).replace(/^Clarity/, '')), epoch: epochOf(meta)};
  });
  const shipped = new Set(traits.map(t => t.id));
  const {lints} = lucidc.linter();
  // The session that the checks start from, prepared first as the page prepares it: the reports
  // below are those of checks that start from it.
  started = performance.now();
  prepare(glue.check, {traits, lints});
  const prepared = performance.now() - started;
  checks = {projects: 0, contracts: 0, diagnostics: 0, times: [], bytes: bytes.length, gzip: gzipSync(bytes, {level: 9}).length, instantiated, prepared};
  for (const [i, p] of projects.entries()) {
    const reports = reportsFound(p);
    if (!reports.length) continue;
    const problem = message => failures.push(`${p.where} (Clarinet's check): ${message}`);
    started = performance.now();
    let checked;
    try {
      checked = checkProject({lucidc, check: glue.check, files: inputs[i].files, traits, lints});
    } catch (e) {
      problem(String(e?.message ?? e));
      continue;
    }
    checks.times.push(performance.now() - started);
    if (!checked) {
      problem('lucidc refuses it, but natively Clarinet checked it');
      continue;
    }
    checks.projects++;
    for (const [index, field] of [[0, 'clarinet'], [1, 'clarinet_annotated']]) {
      const native = reports[index], found = checked.found[field];
      if (!native !== !found) problem(`${field}: ${native ? 'checked natively, not here' : 'checked here, not natively'}`);
      if (!native || !found) continue;
      for (const contract of new Set([...Object.keys(native), ...Object.keys(found)])) {
        // The SIP traits, and the warnings of Clarinet about its own Clarinet.toml.
        if (shipped.has(contract) || contract === 'Clarinet.toml') continue;
        checks.contracts++;
        checks.diagnostics += (native[contract] ?? []).length;
        try {
          assert.deepEqual(found[contract] ?? [], native[contract] ?? []);
        } catch {
          problem(`${field}, ${contract}: the diagnostics differ:\n--- clarinet check:\n${JSON.stringify(native[contract])}\n--- Clarinet's check:\n${JSON.stringify(found[contract])}`);
        }
      }
    }
    const out = checked.built;
    const expected = relativeTo(p, builds[i].diagnostics);
    try {
      assert.deepEqual(out.diagnostics, expected);
    } catch {
      differ(problem, 'given to the module, the diagnostics', expected, out.diagnostics);
    }
    if (out.validated !== (builds[i].status === 0)) problem(`given to the module, \`validated\` is ${out.validated}`);
  }
}

// The run panel (v0.16, step 16c). The values: each Lucid literal of the table, given to `value`
// with the type of a parameter, as the page gives it, against the native compiler and Clarinet's
// VM: its Clarity is what `lucidc` writes for `const VALUE: T = literal;`, which Clarinet validates;
// the Lucid that the module writes for it compiles natively to the same Clarity; the module reads
// that Clarity back to the same value; and the SDK, given the value as an argument of type T,
// accepts it and gives it back. Each refused literal is refused natively too, with the message and
// the range of the native diagnostic (the panel names the parameter, and leaves out an advice for
// a source); an expression that is not a literal compiles natively, and the module refuses it.
// A Clarity value that does not fit its type, refused by the module, is refused by the VM as an
// argument. The functions: each project that the native build validates, deployed in a simnet of
// the SDK as the page deploys it, has the public and read-only functions that `build` gives for
// it and its dependencies, with the same Clarity names, parameters and types.
const {getSDK} = await import('@stacks/clarinet-sdk');
const DEPLOYER = 'ST1PQHQKV0RJXZFY1DGX8MNSNYVE3VGZJSRTPGZGM';
const sdkTraits = readdirSync(join(root, 'src/traits')).filter(f => f.endsWith('.clar')).map(f => {
  const id = f.replace(/\.clar$/, '');
  const meta = JSON.parse(text(join(root, 'src/traits', `${id}.json`)));
  return {id, source: text(join(root, 'src/traits', f)), version: Number(String(meta.clarity_version).replace(/^Clarity/, '')), epoch: epochOf(meta)};
});
// A simnet with a plan deployed as the page deploys it (site/src/playground/main.js, `deploy`).
async function simnetOf(plan) {
  const simnet = await getSDK();
  await simnet.initEmptySession({enabled: false, api_url: '', initial_height: null});
  simnet.deployer = DEPLOYER;
  simnet.setLocalAccounts([DEPLOYER]);
  for (const a of new Set([DEPLOYER, ...plan.deployments.map(d => d.issuer)])) simnet.mintSTX(a, 100_000_000_000_000n);
  for (const t of plan.traits) {
    const [address, name] = t.id.split('.');
    simnet.deployContract(name, t.source, {clarityVersion: t.version}, address);
  }
  let epoch = '2.05';
  for (const d of plan.deployments) {
    if (EPOCHS.indexOf(d.epoch) > EPOCHS.indexOf(epoch)) simnet.setEpoch(epoch = d.epoch);
    simnet.deployContract(d.name, d.source, {clarityVersion: d.version}, d.issuer);
  }
  return simnet;
}
const valueCases = [
  ['uint', 'uint128', '100'], ['uint', 'uint128', '340_282_366_920_938_463_463_374_607_431_768_211_455'], ['uint', 'uint128', '7u'],
  ['int', 'int128', '-5'], ['int', 'int128', '-170141183460469231731687303715884105728'],
  ['bool', 'bool', 'true'], ['bool', 'bool', 'false'],
  ['principal', 'principal', "'ST2CY5V39NHDPWSXMW9QDT3HC3GD6Q6XX4CFRK9AG"], ['principal', 'principal', '.clarity_coin'],
  ['principal', 'principal', "'SP2QEZ06AGJ3RKJPBV14SY1V5BBFNAW33D96YPGZF.BNS-V2"],
  ['Buff<4>', {buffer: {length: 4}}, '0x0102ff'], ['Buff<4>', {buffer: {length: 4}}, '0x'],
  ['Ascii<16>', {'string-ascii': {length: 16}}, String.raw`"a \"b\" \\ c\n"`], ['Ascii<1>', {'string-ascii': {length: 1}}, '""'],
  ['Utf8<8>', {'string-utf8': {length: 8}}, String.raw`u"caf\u{e9} \u{1f600}"`],
  ['uint?', {optional: 'uint128'}, 'none'], ['uint?', {optional: 'uint128'}, 'some(1)'],
  ['Result<uint, Ascii<4>>', {response: {ok: 'uint128', error: {'string-ascii': {length: 4}}}}, 'ok(2)'],
  ['Result<uint, Ascii<4>>', {response: {ok: 'uint128', error: {'string-ascii': {length: 4}}}}, 'err("no")'],
  ['List<uint, 3>', {list: {type: 'uint128', length: 3}}, '[]'], ['List<uint, 3>', {list: {type: 'uint128', length: 3}}, '[1, 2, 3]'],
  ['List<List<int, 2>, 2>', {list: {type: {list: {type: 'int128', length: 2}}, length: 2}}, '[[1], [-1, 2]]'],
  ['{ amount_due: uint, who: principal, memo: Buff<2>? }', {tuple: [{name: 'amount-due', type: 'uint128'}, {name: 'memo', type: {optional: {buffer: {length: 2}}}}, {name: 'who', type: 'principal'}]},
    "{ who: 'ST1SJ3DTE5DN7X54YDH5D64R3BCB6A2AG2ZQ8YPD5, amount_due: 7, memo: none }"],
  ['{ `Raw_Field`: uint }', {tuple: [{name: 'Raw_Field', type: 'uint128'}]}, '{ `Raw_Field`: 1 }'],
];
// A contract of constants, compiled natively with Clarinet: the Clarity of each, by its name.
const constantsOf = (name, constants) => {
  const folder = join(temporary, `values-${name}`);
  mkdirSync(folder, {recursive: true});
  const source = `contract Values {\n${constants.map(([type, literal], i) => `    const V${i}: ${type} = ${literal};\n`).join('')}}\n`;
  writeFileSync(join(folder, 'Values.luc'), source);
  const run = spawnSync(compiler, ['Values.luc', '--clarinet', clarinet, '--message-format', 'json'], {cwd: folder, encoding: 'utf8'});
  return {status: run.status, stderr: run.stderr, written: Object.fromEntries([...run.stdout.matchAll(/^\(define-constant V(\d+) (.*)\)$/gm)].map(([, i, value]) => [i, value]))};
};
const valueFailures = message => failures.push(`values: ${message}`);
const converted = valueCases.map(([, abi, literal]) => lucidc.value({lucid: literal, type: abi, deployer: DEPLOYER}));
for (const [i, out] of converted.entries()) if (out.error) valueFailures(`${valueCases[i][2]}: refused, ${out.error}`);
// What the compiler writes, and Clarinet validates; the deployer's contract written `.name`.
const deployerRelative = clarity => clarity.replaceAll(`'${DEPLOYER}.`, '.');
const written = constantsOf('literals', valueCases.map(([type, , literal]) => [type, literal]));
const printed = constantsOf('printed', valueCases.map(([type], i) => [type, converted[i].lucid ?? '0']));
if (written.status !== 0 || printed.status !== 0) valueFailures(`refused natively:\n${written.stderr}${printed.stderr}`);
// The same Clarity, or, for a tuple written in another order than Clarity's, the same value.
const sameClarity = (mine, native) => deployerRelative(mine) === native
  || isDeepStrictEqual(lucidc.value({clarity: mine, deployer: DEPLOYER}).value, lucidc.value({clarity: native, deployer: DEPLOYER}).value);
for (const [i, [, abi, literal]] of valueCases.entries()) {
  const out = converted[i];
  if (out.error) continue;
  if (!sameClarity(out.clarity, written.written[i])) valueFailures(`${literal}: the Clarity is ${out.clarity}, natively ${written.written[i]}`);
  if (!sameClarity(printed.written[i], written.written[i])) valueFailures(`${literal}: written ${out.lucid} in Lucid, which compiles natively to ${printed.written[i]}, not ${written.written[i]}`);
  const read = lucidc.value({clarity: written.written[i], type: abi, deployer: DEPLOYER});
  if (!isDeepStrictEqual(read.value, out.value)) valueFailures(`${literal}: its Clarity reads back as ${JSON.stringify(read)}`);
}
// The VM: each value an argument of its type, given back as it is.
const echoes = `contract Echo {\n${valueCases.map(([type], i) => `    readonly fn echo_${i}(x: ${type}): ${type} {\n        return x;\n    }\n`).join('')}}\n`;
const echoProject = lucidc.build({files: {'lucid.json': '{"contracts": [{"name": "echo", "source": "Echo.luc"}]}', 'Echo.luc': echoes}});
if (echoProject.diagnostics.length) valueFailures(`the contract Echo: ${echoProject.diagnostics.map(d => d.rendered).join('\n')}`);
const echoSimnet = await simnetOf(deployments({manifest: '{}', files: {}, built: echoProject}));
const echoFunctions = echoProject.contracts[0].functions;
for (const [i, [, abi, literal]] of valueCases.entries()) {
  const out = converted[i];
  if (out.error) continue;
  const fn = echoFunctions[i];
  if (fn.clarity !== `echo-${i}` || !isDeepStrictEqual(fn.args[0].type.abi, abi)) valueFailures(`echo_${i}: ${JSON.stringify(fn)}`);
  try {
    const r = echoSimnet.callReadOnlyFn(`${DEPLOYER}.echo`, fn.clarity, [out.value], DEPLOYER);
    const back = lucidc.value({value: r.result, type: abi, deployer: DEPLOYER});
    if (back.lucid !== out.lucid || back.clarity !== out.clarity) valueFailures(`${literal}: the VM gives back ${back.lucid}, ${back.clarity}`);
  } catch (e) {
    valueFailures(`${literal}: the VM refuses it: ${String(e?.message ?? e).split('\n')[0]}`);
  }
}
// Refused: the native diagnostic, its message as the panel writes it, its range in the literal.
const refusedValues = [
  ['uint', 'uint128', '-1'], ['uint', 'uint128', '1u0'], ['uint', 'uint128', 'none'], ['int', 'int128', '170141183460469231731687303715884105728'],
  ['Ascii<2>', {'string-ascii': {length: 2}}, '"abc"'], ['Buff<2>', {buffer: {length: 2}}, '0x0'],
  ['uint?', {optional: 'uint128'}, 'some(nope)'], ['List<uint, 2>', {list: {type: 'uint128', length: 2}}, '[1, 2, 3]'],
  ['{ a: uint }', {tuple: [{name: 'a', type: 'uint128'}]}, '{ a: 1, b: 2 }'], ['bool', 'bool', 'tru'], ['principal', 'principal', "'"],
  ['Result<bool, uint>', {response: {ok: 'bool', error: 'uint128'}}, 'ok(1)'],
];
for (const [type, abi, literal] of refusedValues) {
  const out = lucidc.value({lucid: literal, type: abi, deployer: DEPLOYER});
  const folder = join(temporary, 'values-refused');
  mkdirSync(folder, {recursive: true});
  const head = `contract Value {\n    const VALUE: ${type} =\n`;
  writeFileSync(join(folder, 'Value.luc'), `${head}${literal}\n;\n}\n`);
  const run = spawnSync(compiler, ['Value.luc', '--clarinet', clarinet, '--message-format', 'json'], {cwd: folder, encoding: 'utf8'});
  const native = run.stderr.split('\n').filter(Boolean).map(l => JSON.parse(l)).find(d => d.severity === 'error');
  if (run.status === 0 || !native) { valueFailures(`${literal}: compiles natively`); continue; }
  let message = native.message.replace('constant `VALUE` is annotated ', 'the parameter is ');
  for (const advice of ['; the value is optional: ', '. To return to the declared bound']) if (message.includes(advice)) message = message.slice(0, message.indexOf(advice));
  const chars = offset => [...Buffer.from(literal).subarray(0, offset - Buffer.byteLength(head)).toString()].length;
  const at = native.range && native.range.start.line === 3 ? [chars(native.range.start.offset), chars(native.range.end.offset)] : [0, [...literal].length];
  if (out.error !== message || JSON.stringify(out.at) !== JSON.stringify(at)) valueFailures(`${literal} refused as ${JSON.stringify(out)}, natively ${message} at ${JSON.stringify(at)}`);
}
// A character outside ASCII in an ASCII string: natively, Clarinet refuses the Clarity; the panel,
// reading it.
const nonAscii = lucidc.value({lucid: '"café"', type: {'string-ascii': {length: 4}}, deployer: DEPLOYER});
const clarinetRefuses = constantsOf('non-ascii', [['Ascii<4>', '"café"']]);
if (clarinetRefuses.status === 0 || !/non-ASCII/.test(clarinetRefuses.stderr) || nonAscii.error !== 'a character outside ASCII: a string-ascii cannot hold it') valueFailures(`"café": ${JSON.stringify(nonAscii)}, natively ${clarinetRefuses.stderr}`);
// Expressions: natively, a constant; in the panel, no value.
for (const [type, abi, literal] of [['int', 'int128', '1 + 2'], ['uint', 'uint128', 'block.height'], ['principal', 'principal', 'tx.sender'], ['uint?', {optional: 'uint128'}, 'some(1 + 1)']]) {
  const out = lucidc.value({lucid: literal, type: abi, deployer: DEPLOYER});
  const native = constantsOf('expression', [[type, literal]]);
  if (native.status !== 0) valueFailures(`${literal}: refused natively`);
  if (!out.error?.startsWith('a literal is expected')) valueFailures(`${literal}: ${JSON.stringify(out)}`);
}
// A Clarity value that does not fit: refused by the module, and by the VM as an argument.
const unfit = [['int128', 'u5'], ['uint128', '-5'], [{buffer: {length: 4}}, '0x0102030405'], [{'string-ascii': {length: 16}}, 'u"a"'],
  [{list: {type: 'uint128', length: 3}}, '(list u1 u2 u3 u4)'], [{optional: 'uint128'}, '(some -1)'], [{tuple: [{name: 'amount-due', type: 'uint128'}, {name: 'memo', type: {optional: {buffer: {length: 2}}}}, {name: 'who', type: 'principal'}]}, '{ amount-due: u1, who: tx-sender }'],
  [{tuple: [{name: 'amount-due', type: 'uint128'}, {name: 'memo', type: {optional: {buffer: {length: 2}}}}, {name: 'who', type: 'principal'}]}, `{ amount-due: u1, memo: none, who: '${DEPLOYER}, extra: u2 }`]];
let unfitRefused = 0;
for (const [abi, clarity] of unfit) {
  const out = lucidc.value({clarity, type: abi, deployer: DEPLOYER});
  if (!out.error) { valueFailures(`${clarity}: not refused as ${JSON.stringify(abi)}`); continue; }
  const loose = lucidc.value({clarity, deployer: DEPLOYER});
  const i = valueCases.findIndex(c => JSON.stringify(c[1]) === JSON.stringify(abi));
  if (loose.error || i < 0) continue;  // not a value at all, which the VM is never given
  unfitRefused++;
  try {
    echoSimnet.callReadOnlyFn(`${DEPLOYER}.echo`, `echo-${i}`, [loose.value], DEPLOYER);
    valueFailures(`${clarity}: the VM takes it as ${JSON.stringify(abi)}`);
  } catch { /* refused by the VM too */ }
}
// The functions of each project that the native build validates, against its simnet.
const functionTally = {projects: 0, contracts: 0, functions: 0, unknown: 0};
for (const [i, p] of projects.entries()) {
  if (builds[i].status !== 0 || p.judged) continue;
  const out = lucidc.build(inputs[i]);
  const problem = message => failures.push(`${p.where} (functions): ${message}`);
  const plan = deployments({manifest: inputs[i].files['lucid.json'], files: Object.fromEntries(Object.entries(inputs[i].files).map(([path, t]) => [path.split(sep).join('/'), t])), built: out, traits: sdkTraits});
  let simnet;
  try {
    simnet = await simnetOf(plan);
  } catch (e) {
    problem(`not deployed: ${String(e?.message ?? e).split('\n')[0]}`);
    continue;
  }
  functionTally.projects++;
  const interfaces = simnet.getContractsInterfaces();
  const described = [...out.contracts.map(c => [c.name.includes('.') ? c.name : `${DEPLOYER}.${c.name}`, c.functions]),
    ...out.dependencies.map(d => [plan.deployments.find(e => !e.lucid && (e.issuer === DEPLOYER ? e.name : e.id) === d.name)?.id, d.functions])];
  for (const [id, functions] of described) {
    functionTally.contracts++;
    const deployedFns = interfaces.get(id)?.functions.filter(f => f.access !== 'private');
    if (!deployedFns) { problem(`${id} is not deployed`); continue; }
    if (!isDeepStrictEqual(functions.map(f => f.clarity).sort(), deployedFns.map(f => f.name).sort())) {
      problem(`${id}: the functions ${functions.map(f => f.clarity)}, deployed ${deployedFns.map(f => f.name)}`);
      continue;
    }
    for (const f of functions) {
      functionTally.functions++;
      const real = deployedFns.find(d => d.name === f.clarity);
      const known = abi => !JSON.stringify(abi).includes('"unknown"');
      if (f.access !== real.access) problem(`${id}.${f.clarity}: ${f.access}, deployed ${real.access}`);
      if (!isDeepStrictEqual(f.args.map(a => [a.clarity, a.type.abi]), real.args.map(a => [a.name, a.type]))) problem(`${id}.${f.clarity}: the parameters ${JSON.stringify(f.args)}, deployed ${JSON.stringify(real.args)}`);
      if (!known(f.result.abi)) functionTally.unknown++;
      else if (!isDeepStrictEqual(f.result.abi, real.outputs.type)) problem(`${id}.${f.clarity}: the result ${JSON.stringify(f.result.abi)}, deployed ${JSON.stringify(real.outputs.type)}`);
    }
  }
}

// Format (v0.16, step 16d): every `.luc` of the repository, the inputs of refusals and the
// reproductions included, then each with the indentation of its lines removed, each example cut at
// 60% of its text, the Lucid files of the programs of the documentation, and the `lucid
// unformatted` blocks of docs/formatting.md (a snippet inside `contract Snippet { … }`, as
// tests/docs.mjs formats it): each copied into a folder, formatted there by `lucidc fmt
// --message-format json`, all at once, and by `format`: the text that the command writes, byte for
// byte, or the diagnostics of its refusal, the same messages at the same ranges.
const lucFiles = folder => readdirSync(join(root, folder), {withFileTypes: true}).flatMap(e => e.isDirectory()
  ? (e.name.startsWith('.') || e.name === 'node_modules' ? [] : lucFiles(join(folder, e.name)))
  : e.name.endsWith('.luc') ? [join(folder, e.name).split(sep).join('/')] : []);
const formatFolder = join(temporary, 'format');
const toFormat = new Map();
const repository = ['examples', 'corpus', 'tests', 'editors'].flatMap(lucFiles);
for (const file of repository) {
  const source = text(join(root, file));
  toFormat.set(`repository/${file}`, source);
  toFormat.set(`unindented/${file}`, source.replace(/^[ \t]+/gm, ''));
  if (file.startsWith('examples/')) toFormat.set(`cut/${file}`, source.slice(0, Math.floor(source.length * 0.6)));
}
for (const [index, line] of listed.stdout.trim().split('\n').entries()) {
  for (const [file, content] of Object.entries(JSON.parse(line).files)) if (file.endsWith('.luc')) toFormat.set(`docs-${index}/${file}`, content);
}
const snippetWhole = t => /^(@\S+\s+)*contract\s/m.test(t) || /^import\s/m.test(t);
const unformattedBlocks = [...text(join(root, 'docs/formatting.md')).matchAll(/^```lucid unformatted\n([^]*?)^```$/gm)].map(m => m[1]);
for (const [i, block] of unformattedBlocks.entries()) toFormat.set(`unformatted-${i}.luc`, snippetWhole(block) ? block : `contract Snippet {\n${block}}\n`);
for (const [file, source] of toFormat) {
  mkdirSync(dirname(join(formatFolder, file)), {recursive: true});
  writeFileSync(join(formatFolder, file), source);
}
const formatRun = spawnSync(compiler, ['fmt', '--message-format', 'json', ...toFormat.keys()], {cwd: formatFolder, encoding: 'utf8'});
const refusedNatively = new Map();
for (const line of formatRun.stderr.split('\n').filter(Boolean)) {
  const d = JSON.parse(line);
  if (!toFormat.has(d.file)) failures.push(`format: a diagnostic of no file given: ${d.rendered}`);
  else refusedNatively.set(d.file, [...refusedNatively.get(d.file) ?? [], d]);
}
if (formatRun.status !== (refusedNatively.size ? 1 : 0)) failures.push(`format: lucidc fmt exits with ${formatRun.status}\n${formatRun.stderr}`);
const formatTally = {formatted: 0, changed: 0, refused: 0, diagnostics: 0};
for (const [file, source] of toFormat) {
  const out = lucidc.format({file, source});
  const problem = message => failures.push(`format: ${file}: ${message}`);
  const expected = refusedNatively.get(file);
  if (expected) {
    formatTally.refused++;
    formatTally.diagnostics += expected.length;
    if (!isDeepStrictEqual(out.diagnostics, expected)) differ(problem, 'the refusals', expected, out.diagnostics ?? []);
    if (out.formatted !== undefined) problem('formatted by the module, refused natively');
    continue;
  }
  const written = text(join(formatFolder, file));
  formatTally.formatted++;
  if (written !== source) formatTally.changed++;
  if (out.formatted !== written) problem(out.diagnostics ? `refused by the module:\n${out.diagnostics.map(d => d.rendered).join('\n')}` : 'not the text of lucidc fmt');
}
// The time of `format` on the largest example and on the largest source of the repository.
const formatTimes = Object.fromEntries(['examples/Collectible.luc', 'corpus/esbee-bond-staker/BondStaker.luc'].map(file => {
  const source = text(join(root, file));
  const runs = Array.from({length: 21}, () => {
    const started = performance.now();
    lucidc.format({file, source});
    return performance.now() - started;
  });
  const sorted = [...runs].sort((a, b) => a - b);
  return [file, {bytes: Buffer.byteLength(source), first: runs[0], median: sorted[10]}];
}));

// The import (v0.17, step 17g): the module, given what `lucidc import` reads, writes the
// same project. The 41 cases of tests/import, each as a file with its version, the contracts that
// it calls given (`--dep`, their interfaces beside them), once with its interface (`--interface`)
// and once without; then a node on disk (`--api file://…`), its answers given to the module as the
// page gives it those of Hiro's API: a contract and the feed of its deployer that it calls, a
// refusal at its line, an interface that differs, refused then written with `allow_abi_change`,
// a contract that gives one never deployed to a call, which is recorded (step 17i), one that writes
// the address of its deployer, noted (step 22d), and a contract that the node does not have. The
// same files, byte for byte, the same report (`--message-format json`, but its folder), or the
// same diagnostics.
const importCases = join(root, 'tests', 'import');
const importNode = join(temporary, 'import-node');
// The command without Clarinet, which the module does not have: Clarinet's check of the import
// (step 23d) is tests/import.mjs's.
const noClarinet = {...process.env, CLARINET: join(temporary, 'no-clarinet')};
const importTally = {runs: 0, written: 0, files: 0, refused: 0, fetched: 0, notes: 0};
const importTimes = [];
// The command in a folder of its own, `--out` the name that the module gives its project, and the
// module on the same input.
let importRuns = 0;
function importBoth(label, args, input, setup = () => {}) {
  importTally.runs++;
  const folder = join(temporary, `import-${++importRuns}`);
  mkdirSync(folder, {recursive: true});
  setup(folder);
  const native = spawnSync(compiler, ['import', ...args, '--message-format', 'json'], {cwd: folder, encoding: 'utf8', env: noClarinet});
  const startedAt = performance.now();
  let out;
  for (let step = 0; ; step++) {
    out = lucidc.import(input);
    if (!out.next) break;
    // A deployed contract: the answers of the node on disk, as the page gives those of Hiro's API.
    const [address, name] = out.next.id.split('.');
    const body = kind => (existsSync(join(importNode, 'v2/contracts', kind, address, name)) ? text(join(importNode, 'v2/contracts', kind, address, name)) : null);
    input = {...input, answers: {...input.answers, [out.next.id]: {interface: body('interface'), source: body('source')}}};
    importTally.fetched++;
    if (step > 20) throw new Error(`import (${label}): the module asks too many contracts`);
  }
  importTimes.push(performance.now() - startedAt);
  const problem = message => failures.push(`import (${label}): ${message}`);
  if (native.status === 0) {
    const report = JSON.parse(native.stdout);
    if (out.diagnostics) { problem(`refused by the module:\n${out.diagnostics.map(d => d.rendered).join('\n')}`); return; }
    const project = join(folder, report.out);
    const written = report.files.map(path => [path, text(join(project, path))]);
    if (!isDeepStrictEqual(out.files, written)) problem(`the files differ:\n--- native: ${report.files}\n--- wasm: ${out.files.map(([path]) => path)}`);
    const {out: _, files: __, ...expected} = report;
    const {files: ___, written: ____, ...found} = out;
    try { assert.deepEqual(found, expected); } catch (e) { problem(`the report differs:\n${e.message}`); }
    importTally.written++;
    importTally.files += written.length;
    importTally.notes += report.notes.length;
  } else {
    const expected = native.stderr.trim().split('\n').filter(Boolean).map(l => JSON.parse(l));
    if (!isDeepStrictEqual(out.diagnostics, expected)) problem(`the refusal differs:\n--- native:\n${expected.map(d => d.rendered).join('\n')}\n--- wasm:\n${out.diagnostics?.map(d => d.rendered).join('\n') ?? JSON.stringify(out)}`);
    if (existsSync(join(folder, args[args.indexOf('--out') + 1]))) problem('natively, a refusal wrote something');
    importTally.refused++;
  }
}
// The originals deployed in a simnet as tests/import.mjs deploys them, for their interfaces: the
// contracts that they call first, in Clarity 1, then each in the epoch of its version.
const versionEpochs = {1: '2.05', 2: '2.1', 3: '3.0', 4: '3.3', 5: '3.4', 6: '4.0', 7: '4.1'};
const caseFiles = readdirSync(importCases).filter(f => f.endsWith('.clar')).sort();
const caseHeader = source => ({
  version: Number(/^;; clarity: (\d)/m.exec(source)?.[1]),
  refused: /^;; expect: refused/m.test(source),
  deps: [...source.matchAll(/^;; dep: (\S+)/gm)].map(m => m[1]),
  keep: /^;; keep-names$/m.test(source),
});
const helperNames = readdirSync(join(importCases, 'deps')).filter(f => f.endsWith('.clar')).map(f => f.slice(0, -5)).sort();
const originals = await getSDK();
await originals.initEmptySession({enabled: false, api_url: '', initial_height: null});
originals.deployer = DEPLOYER;
originals.setLocalAccounts([DEPLOYER]);
// A helper after those that it names (import-target implements the trait of import-trait).
const helperOrder = [...helperNames].sort((a, b) => Number(text(join(importCases, 'deps', `${a}.clar`)).includes(`.${b}`)) - Number(text(join(importCases, 'deps', `${b}.clar`)).includes(`.${a}`)));
for (const n of helperOrder) originals.deployContract(n, text(join(importCases, 'deps', `${n}.clar`)), {clarityVersion: 1}, DEPLOYER);
let originalsEpoch = '2.05';
for (const file of [...caseFiles].sort((a, b) => caseHeader(text(join(importCases, a))).version - caseHeader(text(join(importCases, b))).version)) {
  const source = text(join(importCases, file));
  const h = caseHeader(source);
  if (h.refused) continue;
  const epoch = versionEpochs[h.version];
  if (EPOCHS.indexOf(epoch) > EPOCHS.indexOf(originalsEpoch)) originals.setEpoch(originalsEpoch = epoch);
  originals.deployContract(file.slice(0, -5), source, {clarityVersion: h.version}, DEPLOYER);
}
const caseInterfaces = originals.getContractsInterfaces();
const faceOf = name => caseInterfaces.get(`${DEPLOYER}.${name}`);
for (const file of caseFiles) {
  const source = text(join(importCases, file));
  const name = file.slice(0, -5);
  const h = caseHeader(source);
  const deps = h.deps.map(n => ({name: n, file: `deps/${n}.clar`}));
  const depFiles = Object.fromEntries(h.deps.flatMap(n => [[`deps/${n}.clar`, text(join(importCases, 'deps', `${n}.clar`))], [`deps/${n}.json`, JSON.stringify(faceOf(n))]]));
  for (const face of h.refused ? [undefined] : [faceOf(name), undefined]) {
    const setup = folder => {
      writeFileSync(join(folder, file), source);
      for (const [path, body] of Object.entries(depFiles)) {
        mkdirSync(dirname(join(folder, path)), {recursive: true});
        writeFileSync(join(folder, path), body);
      }
      if (face) writeFileSync(join(folder, `${name}.interface.json`), JSON.stringify(face));
    };
    const args = [file, '--clarity-version', String(h.version), '--out', name, ...deps.flatMap(d => ['--dep', `${d.name}=${d.file}`]), ...(h.keep ? ['--keep-names'] : []), ...(face ? ['--interface', `${name}.interface.json`] : [])];
    importBoth(`${file}${face ? '' : ', without its interface'}`, args, {file, source, clarity_version: h.version, dependencies: deps, files: depFiles, keep_names: h.keep, ...(face && {interface: face})}, setup);
  }
}
const importCasesTally = {...importTally};
// The node on disk: contracts written for this test, deployed at an address that nobody holds (the
// hash of a sentence), their interfaces those that the simnet gives of them.
const nodeIssuer = 'SP2Z399Y44NSPFCR3S9HK0Q6C8V8GJH9YMZMEXPYQ';
const nodeContracts = {
  feed: [40, ';; The price of the deployer of the vault (Clarity 2).\n(define-data-var price uint u100)\n(define-read-only (get-price) (ok (var-get price)))\n'],
  vault: [41, ';; A vault that reads the feed of its deployer (Clarity 2).\n(define-constant err-empty (err u100))\n(define-data-var total uint u0)\n(define-data-var opened uint u0)\n' +
    ';; Run at deployment.\n(var-set opened block-height)\n(define-public (deposit (amount uint))\n  (begin\n    (asserts! (> amount u0) err-empty)\n    (var-set total (+ (var-get total) amount))\n    (ok (var-get total))))\n' +
    '(define-read-only (price) (contract-call? .feed get-price))\n(define-read-only (is-pool (who principal)) (is-eq who .pool))\n(define-read-only (age) (- block-height (var-get opened)))\n'],
  old: [42, ';; Reads the past (Clarity 2).\n(define-data-var n uint u0)\n(define-read-only (then) (at-block 0x0101010101010101010101010101010101010101010101010101010101010101 (var-get n)))\n'],
  narrow: [43, ';; Its interface, served below, gives its variable another type (Clarity 2).\n(define-data-var size uint u1)\n(define-read-only (get-size) (var-get size))\n'],
  router: [44, ';; Gives the pool, never deployed, to a call (Clarity 2).\n(define-private (check (entry {pool: principal, fee: uint})) (ok (get pool entry)))\n(define-public (route) (check {pool: .pool, fee: u3}))\n'],
  owned: [45, `;; Writes the address of its deployer (Clarity 2).\n(define-constant owner '${nodeIssuer})\n(define-read-only (is-owner) (is-eq tx-sender owner))\n(define-read-only (price) (contract-call? '${nodeIssuer}.feed get-price))\n`],
};
const nodeSimnet = await getSDK();
await nodeSimnet.initEmptySession({enabled: false, api_url: '', initial_height: null});
nodeSimnet.setEpoch('2.1');
for (const [name, [, source]] of Object.entries(nodeContracts)) if (name !== 'old') nodeSimnet.deployContract(name, source, {clarityVersion: 2}, nodeIssuer);
const nodeFaces = nodeSimnet.getContractsInterfaces();
for (const [name, [height, source]] of Object.entries(nodeContracts)) {
  for (const kind of ['interface', 'source']) mkdirSync(join(importNode, 'v2/contracts', kind, nodeIssuer), {recursive: true});
  const face = nodeFaces.get(`${nodeIssuer}.${name}`) ?? {functions: [{name: 'then', access: 'read_only', args: [], outputs: {type: 'uint128'}}], variables: [{name: 'n', type: 'uint128', access: 'variable'}], maps: [], fungible_tokens: [], non_fungible_tokens: [], epoch: 'Epoch21', clarity_version: 'Clarity2'};
  // `narrow`: an interface whose variable is an int, which its source does not declare.
  const served = name === 'narrow' ? {...face, variables: face.variables.map(v => ({...v, type: 'int128'}))} : face;
  writeFileSync(join(importNode, 'v2/contracts/interface', nodeIssuer, name), JSON.stringify(served));
  writeFileSync(join(importNode, 'v2/contracts/source', nodeIssuer, name), JSON.stringify({source, publish_height: height, proof: ''}));
}
const nodeApi = pathToFileURL(importNode).href;
for (const [label, id, extra] of [
  ['a contract and the feed of its deployer', `${nodeIssuer}.vault`, []],
  ['the feed alone', `${nodeIssuer}.feed`, []],
  ['a contract and the feed, their constants keeping their names', `${nodeIssuer}.vault`, ['--keep-names']],
  ['at-block, refused at its line', `${nodeIssuer}.old`, []],
  ['an interface that differs, refused', `${nodeIssuer}.narrow`, []],
  ['an interface that differs, written', `${nodeIssuer}.narrow`, ['--allow-abi-change']],
  ['a contract that the node does not have', `${nodeIssuer}.nowhere`, []],
  ['a contract that gives one never deployed to a call (step 17i)', `${nodeIssuer}.router`, []],
  ['a contract that writes the address of its deployer, noted (step 22d)', `${nodeIssuer}.owned`, []],
  ['a contract that the compiler knows, which the node does not have', 'SP000000000000000000002Q6VF78.pox-4', []],
]) {
  const input = {import: id, api: nodeApi, ...(extra.includes('--keep-names') && {keep_names: true}), ...(extra.includes('--allow-abi-change') && {allow_abi_change: true})};
  importBoth(label, [id, '--api', nodeApi, '--out', id.split('.')[1], ...extra], input);
}
// Into a project (step 17j): `lucidc import … --into lucid.json` in a project's folder, and the
// module given its files (`into`), the same files after, byte for byte, the same removed and the
// same report, or the same refusal. A project that reads the vault, which `lucidc deps add` fetched
// with the feed: the feed refused, which the vault deployed in epoch 2.1 calls; the vault converted
// at its id; then the feed, the vault in Lucid; the two given together, the feed first (step 23b),
// the same files as the vault then the feed; a file of a project converted under its name, which
// reads a contract written in Lucid; a file whose version nothing gives, refused.
const intoTally = {runs: 0, converted: 0, files: 0, refused: 0};
// The files of a folder, by their path from it, `/` whatever the system.
const treeOf = folder => Object.fromEntries(readdirSync(folder, {recursive: true, withFileTypes: true}).filter(e => e.isFile())
  .map(e => [relative(folder, join(e.parentPath, e.name)).split(sep).join('/'), text(join(e.parentPath, e.name))]));
// The module's conversion into a project, each contract that it asks for answered from the node
// on disk.
function intoModule(label, input) {
  for (let step = 0; ; step++) {
    const out = lucidc.import(input);
    if (!out.next) return out;
    const [address, name] = out.next.id.split('.');
    const body = kind => (existsSync(join(importNode, 'v2/contracts', kind, address, name)) ? text(join(importNode, 'v2/contracts', kind, address, name)) : null);
    input = {...input, answers: {...input.answers, [out.next.id]: {interface: body('interface'), source: body('source')}}};
    if (step > 20) throw new Error(`into (${label}): the module asks too many contracts`);
  }
}
// Several ids (step 23b): `lucidc import ID… --into lucid.json`, and the module as *Convert all to
// Lucid* calls it, the order that it gives (`order`), then each id into the files that the one
// before it left: the same files after, byte for byte, and the same report for each.
function intoAllBoth(label, ids, files) {
  intoTally.runs++;
  const folder = join(temporary, `into-${intoTally.runs}`);
  for (const [path, body] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, path)), {recursive: true});
    writeFileSync(join(folder, path), body);
  }
  const native = spawnSync(compiler, ['import', ...ids, '--api', nodeApi, '--into', 'lucid.json', '--message-format', 'json'], {cwd: folder, encoding: 'utf8', env: noClarinet});
  const problem = message => failures.push(`into (${label}): ${message}`);
  if (native.status !== 0) { problem(`refused natively:\n${native.stderr}`); return null; }
  const report = JSON.parse(native.stdout);
  const {order} = lucidc.import({order: ids, into: files});
  if (!isDeepStrictEqual(order, report.imports.map(i => i.contract))) problem(`the order differs: ${order} against ${report.imports.map(i => i.contract)}`);
  const applied = {...files};
  for (const [i, id] of (order ?? []).entries()) {
    const out = intoModule(label, {import: id, api: nodeApi, into: {...applied}});
    if (out.diagnostics) { problem(`${id} refused by the module:\n${out.diagnostics.map(d => d.rendered).join('\n')}`); return null; }
    for (const path of out.removed) delete applied[path];
    for (const [path, body] of out.files) applied[path] = body;
    const {files: _, written: __, schema: ___, type: ____, compiler: _____, ...found} = out;
    const {files: paths, ...expected} = report.imports[i];
    try { assert.deepEqual(found, expected); } catch (e) { problem(`the report of ${id} differs:\n${e.message}`); }
    if (!isDeepStrictEqual(paths, out.files.map(([path]) => path))) problem(`the files written for ${id} differ`);
  }
  const after = treeOf(folder);
  if (!isDeepStrictEqual(applied, after)) problem(`the files differ:\n--- native: ${Object.keys(after).sort()}\n--- wasm: ${Object.keys(applied).sort()}`);
  intoTally.converted++;
  intoTally.files += report.files.length + report.removed.length;
  return after;
}
function intoBoth(label, args, files, input) {
  intoTally.runs++;
  const folder = join(temporary, `into-${intoTally.runs}`);
  for (const [path, body] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, path)), {recursive: true});
    writeFileSync(join(folder, path), body);
  }
  const native = spawnSync(compiler, ['import', ...args, '--into', 'lucid.json', '--message-format', 'json'], {cwd: folder, encoding: 'utf8', env: noClarinet});
  const out = intoModule(label, {...input, into: files});
  const problem = message => failures.push(`into (${label}): ${message}`);
  if (native.status === 0) {
    if (out.diagnostics) { problem(`refused by the module:\n${out.diagnostics.map(d => d.rendered).join('\n')}`); return null; }
    const after = treeOf(folder);
    const applied = {...files};
    for (const path of out.removed) delete applied[path];
    for (const [path, body] of out.files) applied[path] = body;
    if (!isDeepStrictEqual(applied, after)) problem(`the files differ:\n--- native: ${Object.keys(after).sort()}\n--- wasm: ${Object.keys(applied).sort()}`);
    const report = JSON.parse(native.stdout);
    const {into: _, files: __, ...expected} = report;
    const {files: ___, written: ____, ...found} = out;
    try { assert.deepEqual(found, expected); } catch (e) { problem(`the report differs:\n${e.message}`); }
    if (!isDeepStrictEqual(report.files, out.files.map(([path]) => path))) problem('the files written differ');
    intoTally.converted++;
    intoTally.files += out.files.length + out.removed.length;
    return after;
  }
  const expected = native.stderr.trim().split('\n').filter(Boolean).map(l => JSON.parse(l));
  if (!isDeepStrictEqual(out.diagnostics, expected)) problem(`the refusal differs:\n--- native:\n${expected.map(d => d.rendered).join('\n')}\n--- wasm:\n${out.diagnostics?.map(d => d.rendered).join('\n') ?? JSON.stringify(out)}`);
  if (!isDeepStrictEqual(treeOf(folder), files)) problem('natively, a refusal wrote something');
  intoTally.refused++;
  return null;
}
// Made yours (step 22e): `lucidc own` in a project's folder, and the module given its files
// (`own`): the same files after, byte for byte, the same removed and the same report, or the same
// refusal. The project where the vault and the feed were converted at their ids: the feed alone,
// a copy, its original kept for the vault at its id, which names it; both made yours; the feed
// once its copy is a contract of the project, the copy already; then the vault, whose original
// goes, and the feed's with it, which no contract left at an id names then.
const ownTally = {runs: 0, made: 0, refused: 0};
function ownBoth(label, ids, files) {
  ownTally.runs++;
  const folder = join(temporary, `own-${ownTally.runs}`);
  for (const [path, body] of Object.entries(files)) {
    mkdirSync(dirname(join(folder, path)), {recursive: true});
    writeFileSync(join(folder, path), body);
  }
  const native = spawnSync(compiler, ['own', ...ids, '--message-format', 'json'], {cwd: folder, encoding: 'utf8'});
  const out = lucidc.own({own: ids, files});
  const problem = message => failures.push(`own (${label}): ${message}`);
  if (native.status === 0) {
    if (out.diagnostics) {
      problem(`refused by the module:\n${out.diagnostics.map(d => d.rendered).join('\n')}`);
      return null;
    }
    const applied = {...files};
    for (const path of out.removed) delete applied[path];
    for (const [path, body] of out.files) applied[path] = body;
    if (!isDeepStrictEqual(applied, treeOf(folder))) problem('the files differ');
    const {files: paths, ...expected} = JSON.parse(native.stdout);
    const {files: written, ...found} = out;
    try { assert.deepEqual(found, expected); } catch (e) { problem(`the report differs:\n${e.message}`); }
    if (!isDeepStrictEqual(paths, written.map(([path]) => path))) problem('the files written differ');
    ownTally.made++;
    return treeOf(folder);
  }
  const expected = native.stderr.trim().split('\n').filter(Boolean).map(l => JSON.parse(l));
  if (!isDeepStrictEqual(out.diagnostics, expected)) problem(`the refusal differs:\n--- native:\n${expected.map(d => d.rendered).join('\n')}\n--- wasm:\n${out.diagnostics?.map(d => d.rendered).join('\n') ?? JSON.stringify(out)}`);
  if (!isDeepStrictEqual(treeOf(folder), files)) problem('natively, a refusal wrote something');
  ownTally.refused++;
  return null;
}
{
  const nodeVersion = spawnSync(compiler, ['--version'], {encoding: 'utf8'}).stdout.trim().replace(/^lucidc /, '');
  const reader = join(temporary, 'into-reader');
  mkdirSync(join(reader, 'src'), {recursive: true});
  writeFileSync(join(reader, 'lucid.json'), `{\n  "lucidc": "${nodeVersion}",\n  "contracts": [\n    { "name": "main", "source": "src/Main.luc" }\n  ]\n}\n`);
  writeFileSync(join(reader, 'src', 'Main.luc'), `import vault from '${nodeIssuer}.vault;\n\ncontract Main {\n    readonly fn age(): uint {\n        return vault.age();\n    }\n}\n`);
  const added = spawnSync(compiler, ['deps', 'add', `${nodeIssuer}.vault`, '--api', nodeApi], {cwd: reader, encoding: 'utf8'});
  assert.equal(added.status, 0, added.stderr);
  const fetched = treeOf(reader);
  intoBoth('the feed, before the vault that calls it', [`${nodeIssuer}.feed`, '--api', nodeApi], fetched, {import: `${nodeIssuer}.feed`, api: nodeApi});
  const vaultIn = intoBoth('the vault, at its id', [`${nodeIssuer}.vault`, '--api', nodeApi], fetched, {import: `${nodeIssuer}.vault`, api: nodeApi});
  const feedIn = vaultIn && intoBoth('then the feed', [`${nodeIssuer}.feed`, '--api', nodeApi], vaultIn, {import: `${nodeIssuer}.feed`, api: nodeApi});
  const together = intoAllBoth('the feed and the vault together, the vault first', [`${nodeIssuer}.feed`, `${nodeIssuer}.vault`], fetched);
  if (together && feedIn && !isDeepStrictEqual(together, feedIn)) failures.push('into (the feed and the vault together): not the files of the vault then the feed');
  if (feedIn) {
    const feedMine = ownBoth('the feed alone, which the vault names', [`${nodeIssuer}.feed`], feedIn);
    ownBoth('the vault and the feed', [`${nodeIssuer}.vault`, `${nodeIssuer}.feed`], feedIn);
    if (feedMine) ownBoth('the feed again, its copy already', [`${nodeIssuer}.feed`], feedMine);
    if (feedMine) ownBoth('then the vault, both originals removed', [`${nodeIssuer}.vault`], feedMine);
  }
  const counter = {
    'lucid.json': `{\n  "lucidc": "${nodeVersion}",\n  "contracts": [\n    { "name": "main", "source": "src/Main.luc" }\n  ],\n  "dependencies": [\n    { "name": "tally", "source": "clarity/counter.clar" }\n  ]\n}\n`,
    'src/Main.luc': 'contract Main {\n    readonly fn base(): uint {\n        return 40;\n    }\n}\n',
    'clarity/counter.clar': ';; Counts from the base of main (Clarity 2).\n(define-data-var count uint u0)\n(define-public (bump) (begin (var-set count (+ (var-get count) u1)) (ok (var-get count))))\n(define-read-only (total) (+ (var-get count) (contract-call? .main base)))\n',
    'clarity/counter.json': '{"epoch":"Epoch21","clarity_version":"Clarity2"}\n',
  };
  intoBoth('a file of a project, under its name', ['clarity/counter.clar'], counter, {file: 'clarity/counter.clar'});
  const {['clarity/counter.json']: _, ...unversioned} = counter;
  intoBoth('a file whose version nothing gives', ['clarity/counter.clar'], unversioned, {file: 'clarity/counter.clar'});
  intoBoth('the same, its version given', ['clarity/counter.clar', '--clarity-version', '2'], unversioned, {file: 'clarity/counter.clar', clarity_version: 2});
}
const importSorted = [...importTimes].sort((a, b) => a - b);

// Hover and completion (v0.21, step 21c): `hover` and `complete`, which answer from the last build,
// against the real `lucidc lsp`, spoken to over its standard input and output as an editor speaks to
// it, on the examples, Esbee and the project of the functions of a module (v0.23, step 23i): each
// file of the project open in the server, as the page shows it;
// at every name, the same Markdown and the same range (the server's in UTF-16, the module's in
// characters); at every name and after every `.`, the same items, label, kind and detail. Each
// project is built in the module first. A contract that its manifest does not list, which the
// server analyses alone and the page leaves out of the build, is left out.
// A client of the protocol over the standard input and output of `lucidc lsp`, in `cwd`.
function lspClient(cwd) {
  const child = spawn(compiler, ['lsp'], {cwd, stdio: ['pipe', 'pipe', 'inherit']});
  let buffer = Buffer.alloc(0), id = 0;
  const waiting = new Map(), published = new Map();
  child.stdout.on('data', chunk => {
    buffer = Buffer.concat([buffer, chunk]);
    for (;;) {
      const head = buffer.indexOf('\r\n\r\n');
      if (head < 0) return;
      const length = Number(/Content-Length: (\d+)/i.exec(buffer.subarray(0, head).toString())[1]);
      if (buffer.length < head + 4 + length) return;
      const message = JSON.parse(buffer.subarray(head + 4, head + 4 + length).toString());
      buffer = buffer.subarray(head + 4 + length);
      if (message.id !== undefined && waiting.has(message.id)) {
        waiting.get(message.id)(message.result);
        waiting.delete(message.id);
      } else if (message.method === 'textDocument/publishDiagnostics') {
        published.get(message.params.uri)?.();
        published.delete(message.params.uri);
      }
    }
  });
  const send = message => {
    const body = Buffer.from(JSON.stringify({jsonrpc: '2.0', ...message}));
    child.stdin.write(`Content-Length: ${body.length}\r\n\r\n`);
    child.stdin.write(body);
  };
  const request = (method, params) => new Promise(done => { waiting.set(++id, done); send({id, method, params}); });
  return {
    request,
    // A document opened, once the server has published its diagnostics, its scope analysed.
    open: (uri, text) => new Promise(done => {
      published.set(uri, done);
      send({method: 'textDocument/didOpen', params: {textDocument: {uri, languageId: 'lucid', version: 1, text}}});
    }),
    initialize: () => request('initialize', {processId: null, rootUri: pathToFileURL(cwd).href, capabilities: {}}).then(() => send({method: 'initialized', params: {}})),
    stop: async () => {
      await request('shutdown', null);
      send({method: 'exit'});
      await new Promise(done => child.on('exit', done));
    },
  };
}
// A place of a text, from a UTF-16 index: the server's position, and the module's line and column.
const placeOf = (text, at) => {
  const line = text.slice(0, at).split('\n').length - 1;
  const character = at - (text.lastIndexOf('\n', at - 1) + 1);
  const row = text.split('\n')[line];
  return {lsp: {line, character}, line: line + 1, column: [...row.slice(0, character)].length + 1};
};
// A range of the module, in the server's positions.
const lspRange = (text, {start, end}) => {
  const at = ({line, column}) => ({line: line - 1, character: [...text.split('\n')[line - 1] ?? ''].slice(0, column - 1).join('').length});
  return {start: at(start), end: at(end)};
};
const KINDS = {1: 'text', 3: 'function', 2: 'method', 5: 'field', 6: 'variable', 9: 'module', 10: 'property', 14: 'keyword', 21: 'constant', 22: 'struct'};
const itemsOf = items => items ? items.map(i => [i.label, typeof i.kind === 'string' ? i.kind : KINDS[i.kind], i.detail ?? '']) : null;
const hoverTally = {projects: 0, files: 0, names: 0, hovers: 0, completions: 0, items: 0};
const hoverTimes = [], completeTimes = [];
for (const where of ['lucid.json', join('corpus', 'esbee-bond-staker', 'lucid.json'), join('tests', 'modules', 'functions', 'lucid.json')]) {
  const i = projects.findIndex(p => p.where === where);
  const p = projects[i], input = inputs[i];
  const problem = message => failures.push(`${where} (hover and completion): ${message}`);
  lucidc.build(input);
  const setup = JSON.parse(input.files['lucid.json']);
  const listed = new Set(setup.contracts.flatMap(c => [c.source, ...(c.tests ?? [])]).map(s => relative(p.dir, join(p.dir, s))));
  const server = lspClient(p.dir);
  await server.initialize();
  hoverTally.projects++;
  for (const [file, text] of Object.entries(input.files)) {
    const module = !text.split('\n').some(l => l.trimStart().startsWith('contract '));
    if (!file.endsWith('.luc') || !(module || listed.has(file))) continue;
    hoverTally.files++;
    const uri = pathToFileURL(join(p.dir, file)).href;
    await server.open(uri, text);
    const names = [...text.matchAll(/[A-Za-z_][A-Za-z0-9_]*/g)].map(m => [m.index, false]);
    const dots = [...text.matchAll(/\./g)].map(m => [m.index + 1, true]);
    for (const [at, dot] of [...names, ...dots]) {
      const place = placeOf(text, at);
      const position = {textDocument: {uri}, position: place.lsp};
      const asked = {file, line: place.line, column: place.column};
      if (!dot) {
        hoverTally.names++;
        const theirs = await server.request('textDocument/hover', position);
        const started = performance.now();
        const ours = lucidc.hover(asked);
        hoverTimes.push(performance.now() - started);
        const expected = theirs && {markdown: theirs.contents.value, range: theirs.range};
        const found = ours.markdown === undefined ? null : {markdown: ours.markdown, range: lspRange(text, ours.range)};
        if (!isDeepStrictEqual(found, expected)) problem(`the hover of ${file}:${place.line}:${place.column} differs:\n--- lucidc lsp:\n${JSON.stringify(expected)}\n--- wasm:\n${JSON.stringify(found)}`);
        if (found) hoverTally.hovers++;
      }
      const theirs = await server.request('textDocument/completion', position);
      const started = performance.now();
      const ours = lucidc.complete({...asked, text});
      completeTimes.push(performance.now() - started);
      const expected = itemsOf(theirs), found = itemsOf(ours.items);
      if (!isDeepStrictEqual(found, expected)) problem(`the completion of ${file}:${place.line}:${place.column} differs:\n--- lucidc lsp:\n${JSON.stringify(expected)}\n--- wasm:\n${JSON.stringify(found)}`);
      if (found) {
        hoverTally.completions++;
        hoverTally.items += found.length;
      }
    }
  }
  await server.stop();
}
const hoverSorted = [...hoverTimes].sort((a, b) => a - b), completeSorted = [...completeTimes].sort((a, b) => a - b);

// The documentation (v0.22, step 22g): the module does not hold it; given the JSON of `lucidc docs
// export`, its pages and groups, as the site gives it, `docsSearch` and `docsRead` give the JSON of
// `lucidc docs`. Before, they say so; another version is refused.
const docsTally = {queries: 0, top5: 0, reads: 0};
let docsIndex;
{
  const native = ([command, ...args]) => JSON.parse(spawnSync(compiler, ['docs', command, '--message-format', 'json', ...args], {encoding: 'utf8', maxBuffer: 1 << 26}).stdout);
  const exportJson = JSON.parse(spawnSync(compiler, ['docs', 'export'], {encoding: 'utf8', maxBuffer: 1 << 26}).stdout);
  docsIndex = {...exportJson, sections: undefined};
  assert.match(lucidc.docsSearch({query: 'map'}).error, /not loaded/);
  assert.match(lucidc.docsRead({id: 'storage'}).error, /not loaded/);
  assert.match(lucidc.docsLoad({...docsIndex, version: '0.0.0'}).error, /the documentation of Lucid 0\.0\.0/);
  assert.equal(lucidc.docsLoad(docsIndex).loaded, true);
  docsTally.bytes = JSON.stringify(docsIndex).length;
  docsTally.gzip = gzipSync(JSON.stringify(docsIndex), {level: 9}).length;
  const {queries} = evaluation();
  for (const scope of ['user', 'all']) {
    for (const q of scope === 'user' ? queries : queries.filter(q => q.kind === 'written')) {
      const theirs = native(['search', '--limit', '15', '--scope', scope, '--', q.query]);
      const ours = lucidc.docsSearch({query: q.query, limit: 15, scope});
      if (!isDeepStrictEqual(ours.results.slice(0, 5).map(r => r.id), theirs.results.slice(0, 5).map(r => r.id))) failures.push(`docs: "${q.query}" (${scope}): the module ranks ${ours.results.slice(0, 5).map(r => r.id)}, lucidc docs search ${theirs.results.slice(0, 5).map(r => r.id)}`);
      else docsTally.top5++;
      if (!isDeepStrictEqual(ours, theirs)) failures.push(`docs: "${q.query}" (${scope}): the module gives another JSON than lucidc docs search`);
      docsTally.queries++;
    }
  }
  const long = native(['read', 'testing']);
  for (const [id, offset] of [[undefined, 0], ['storage', 0], ['storage#maps', 0], ['testing', 0], ['testing', long.next_offset]]) {
    const ours = lucidc.docsRead({id, offset});
    const theirs = native(['read', ...(id ? [id] : []), '--offset', String(offset)]);
    if (!isDeepStrictEqual(ours, theirs)) failures.push(`docs: read ${id} at ${offset}: the module gives another JSON than lucidc docs read`);
    docsTally.reads++;
  }
  assert.match(lucidc.docsRead({id: 'storage#nothing'}).error, /the page `storage` has no section `#nothing`/);
  assert.match(lucidc.docsSearch({query: 'x', scope: 'some'}).error, /unknown scope/);
}

// The tools of an agent (v0.22, step 22h): `tools` gives the tools of `lucidc mcp` that run in a
// page, with the same names, titles, descriptions, schemas (but the properties of `lucidc mcp`
// only, and for WebMCP the output as the result or a refusal; step 22i) and read-only hint, then
// the tools that the playground's page runs itself; and `call` gives, for each of the former, on
// the same inputs, what `lucidc mcp` gives in `tools/call`: its `structuredContent` as `result`,
// or its error text as `error`; `lucidc mcp` run without Clarinet, as the module. A call keeps
// nothing for `hover`.
const toolsTally = {calls: 0, refusals: 0};
{
  const counter = '(define-data-var n uint u0)\n(define-public (bump) (begin (var-set n (+ (var-get n) u1)) (ok (var-get n))))\n';
  const coin = readFileSync(join(root, 'examples/Token.luc'), 'utf8');
  const project = {'lucid.json': '{"contracts": [{"name": "token", "source": "src/Token.luc"}]}', 'src/Token.luc': coin};
  const cases = [
    ['lucid_docs_search', {query: 'unwrap!'}], ['lucid_docs_search', {query: 'map insert', limit: 3, scope: 'all'}],
    ['lucid_docs_search', {query: 'x', limit: 99}], ['lucid_docs_search', {}],
    ['lucid_docs_read', {id: 'storage#maps'}], ['lucid_docs_read', {}], ['lucid_docs_read', {id: 'testing', offset: 24000}],
    ['lucid_docs_read', {id: 'https://bertho-zero.github.io/lucid/docs/warnings/#unused-binding'}], ['lucid_docs_read', {id: 'nowhere'}],
    ['lucid_check', {files: {'Token.luc': coin}}], ['lucid_check', {files: project, clarity: true}],
    ['lucid_check', {files: {...project, 'src/Token.luc': coin.replace('return ok(', 'return okk(')}}],
    ['lucid_check', {files: {'A.luc': coin, 'B.luc': coin}}], ['lucid_check', {files: {'A.luc': 3}}],
    ['lucid_format', {source: coin}], ['lucid_format', {source: coin.replace(/\n {4}/g, '\n')}], ['lucid_format', {source: 'contract A {'}], ['lucid_format', {source: 3}],
    ['lucid_from_clarity', {source: counter, name: 'counter', clarity_version: 2}], ['lucid_from_clarity', {source: '(define-public (f)', name: 'f', clarity_version: 2}],
    ['lucid_from_clarity', {source: counter, name: 'counter', clarity_version: 9}], ['lucid_from_clarity', {source: counter, name: 'counter'}],
    ['lucid_from_clarity', {source: counter, name: 'counter', clarity_version: 2, keep_names: true, allow_abi_change: true}],
    ['lucid_new', {name: 'vault'}], ['lucid_new', {name: 'dao', template: 'dao'}], ['lucid_new', {name: 'x', template: 'nope'}], ['lucid_new', {}],
  ];
  const requests = [
    {jsonrpc: '2.0', id: 0, method: 'initialize', params: {protocolVersion: '2025-11-25', capabilities: {}, clientInfo: {name: 'tests/wasm.mjs', version: '1'}}},
    {jsonrpc: '2.0', id: 1, method: 'tools/list'},
    ...cases.map(([name, args], i) => ({jsonrpc: '2.0', id: i + 2, method: 'tools/call', params: {name, arguments: args}})),
  ];
  const served = spawnSync(compiler, ['mcp'], {input: requests.map(r => JSON.stringify(r)).join('\n') + '\n', encoding: 'utf8', maxBuffer: 1 << 26,
    env: {...process.env, CLARINET: join(temporary, 'no-clarinet')}});
  assert.equal(served.status, 0, served.stderr);
  const answers = new Map(served.stdout.trim().split('\n').map(l => JSON.parse(l)).map(m => [m.id, m.result]));
  const listed = lucidc.tools();
  const mcpTools = answers.get(1).tools;
  assert.deepEqual(listed.page, ['lucid_playground_link', ...listed.playground.map(t => t.name)]);
  assert.deepEqual(listed.playground.map(t => t.name), ['lucid_playground_read', 'lucid_playground_open', 'lucid_playground_import', 'lucid_playground_own', 'lucid_playground_write_file', 'lucid_playground_call', 'lucid_playground_chain']);
  assert.equal(listed.instructions, answers.get(0).instructions);
  for (const tool of listed.tools.filter(t => !listed.page.includes(t.name))) {
    const theirs = mcpTools.find(t => t.name === tool.name);
    assert.ok(theirs, `${tool.name} is not a tool of lucidc mcp`);
    for (const key of ['title', 'description']) assert.deepEqual(tool[key], theirs[key], `${tool.name}: ${key}`);
    // For WebMCP, the result of lucidc mcp, or a refusal, `{error}`.
    const {$defs, ...result} = theirs.outputSchema;
    assert.deepEqual(tool.outputSchema.anyOf[0], result, `${tool.name}: outputSchema`);
    assert.deepEqual(tool.outputSchema.$defs, $defs, `${tool.name}: outputSchema`);
    assert.deepEqual(tool.outputSchema.anyOf[1].required, ['error'], `${tool.name}: outputSchema`);
    const properties = Object.fromEntries(Object.entries(theirs.inputSchema.properties).filter(([k]) => k in tool.inputSchema.properties));
    assert.deepEqual(tool.inputSchema, {...theirs.inputSchema, properties}, `${tool.name}: inputSchema`);
    assert.equal(tool.annotations.readOnlyHint, theirs.annotations.readOnlyHint);
    assert.equal(typeof tool.annotations.untrustedContentHint, 'boolean');
  }
  const hoverProject = {files: {'lucid.json': project['lucid.json'], 'src/Token.luc': coin}};
  lucidc.build(hoverProject);
  const at = {file: 'src/Token.luc', line: coin.split('\n').findIndex(l => l.includes('fn ')) + 1, column: coin.split('\n').find(l => l.includes('fn ')).indexOf('fn ') + 4};
  const hovered = lucidc.hover(at);
  for (const [i, [name, args]] of cases.entries()) {
    const theirs = answers.get(i + 2);
    const ours = lucidc.call({name, arguments: args});
    const expected = theirs.isError ? {error: theirs.content[0].text} : {result: theirs.structuredContent};
    if (!isDeepStrictEqual(ours, expected)) failures.push(`tools: ${name} ${JSON.stringify(args).slice(0, 80)}: the module gives ${JSON.stringify(ours).slice(0, 300)}, lucidc mcp ${JSON.stringify(expected).slice(0, 300)}`);
    if (theirs.isError) toolsTally.refusals++;
    toolsTally.calls++;
  }
  assert.ok(Object.keys(hovered).length, 'no hover in the project of the tools');
  assert.deepEqual(lucidc.hover(at), hovered, 'a call of a tool changed the hover of the last build');
  // An argument of `lucidc mcp` only is one that the module does not take.
  assert.match(lucidc.call({name: 'lucid_check', arguments: {dir: '.'}}).error, /takes no `dir`: its arguments are `clarity`, `file`, `files`/);
  assert.match(lucidc.call({name: 'lucid_test', arguments: {dir: '.'}}).error, /runs no tool `lucid_test`/);
  assert.match(lucidc.call({name: 'lucid_playground_link', arguments: {files: {}}}).error, /runs no tool/);
  // A deployed contract, which `lucidc mcp` fetches, is the playground's own tool's in a page.
  assert.match(lucidc.call({name: 'lucid_from_clarity', arguments: {id: 'SP000000000000000000002Q6VF78.pox-4'}}).error, /lucid_playground_import converts one by its id/);
  assert.match(lucidc.call({name: 'lucid_from_clarity', arguments: {source: counter, name: 'c', clarity_version: 2, api: 'https://x'}}).error, /takes no `api`/);
  toolsTally.refusals += 2;
  toolsTally.bytes = JSON.stringify(listed).length;
}

// A trap (v0.17): a fault of the compiler that traps in a call leaves its instance in no known
// state; the call gives the fault as its entry gives its failures, `linter` throws it, and the
// next call runs in a new instance of the module that `load` compiled (wasm/lucidc.mjs). The trap
// is a real one, in the instance: through the exports that each instance gives `load`, wrapped
// here only (`WebAssembly.Instance.prototype.exports`, put back after), the entry armed is called
// once with an input out of its memory. Each entry traps in turn; the same call then gives what
// it gave before, and so does a build.
const exportsDescriptor = Object.getOwnPropertyDescriptor(WebAssembly.Instance.prototype, 'exports');
let trapping = null, instances = 0;
Object.defineProperty(WebAssembly.Instance.prototype, 'exports', {...exportsDescriptor, get() {
  const exports = exportsDescriptor.get.call(this);
  if (!exports.lucid_import) return exports;
  instances++;
  return Object.fromEntries(Object.entries(exports).map(([name, value]) => [name, typeof value !== 'function' ? value : (...args) => {
    if (trapping !== name) return value(...args);
    trapping = null;
    return value(0xffff0000, 64);
  }]));
}});
const trapTally = {entries: 0};
try {
  const recovering = await load(bytes);
  recovering.docsLoad(docsIndex);
  const echoBuild = {files: {'lucid.json': '{"contracts": [{"name": "echo", "source": "Echo.luc"}]}', 'Echo.luc': echoes}};
  const built = recovering.build(echoBuild);
  assert.equal(built.contracts.length, 1, 'the project of the trap does not build');
  const asDiagnostic = out => out.diagnostics?.[0]?.message;
  for (const [entry, input, failure] of [
    ['compile', {file: 'Echo.luc', source: echoes}, asDiagnostic],
    ['build', echoBuild, asDiagnostic],
    ['format', {file: 'Echo.luc', source: echoes}, asDiagnostic],
    ['import', {file: 'counter.clar', source: '(define-data-var n uint u0)\n(define-read-only (get-n) (var-get n))\n', clarity_version: 2}, asDiagnostic],
    ['edit', {manifest: echoBuild.files['lucid.json'], add: ['contracts', {name: 'vault', source: 'Vault.luc'}]}, out => out.error],
    ['deps', {add: `${nodeIssuer}.feed`, manifest: echoBuild.files['lucid.json'], answers: {}, api: nodeApi}, out => out.error],
    ['value', {lucid: '100', type: 'uint128', deployer: DEPLOYER}, out => out.error],
    ['docsSearch', {query: 'unwrap!'}, out => out.error],
    ['docsRead', {id: 'storage#maps'}, out => out.error],
    ['call', {name: 'lucid_format', arguments: {source: echoes}}, out => out.error],
    ['linter', undefined, null],
    ['tools', undefined, null],
  ]) {
    const before = recovering[entry](input);
    const made = instances;
    trapping = `lucid_${entry.replace(/[A-Z]/g, c => '_' + c.toLowerCase())}`;
    if (failure) {
      const out = recovering[entry](input);
      assert.match(failure(out) ?? JSON.stringify(out), new RegExp(`^lucidc ${entry.replace(/[A-Z]/g, c => '_' + c.toLowerCase())} failed: memory access out of bounds`), `a trap in ${entry} is not given as its failure`);
      if (out.diagnostics) assert.deepEqual(out.contracts ?? [], [], `a trap in ${entry} gives contracts`);
    } else {
      assert.throws(() => recovering[entry](input), WebAssembly.RuntimeError, `a trap in ${entry} is not thrown`);
    }
    assert.equal(trapping, null, `${entry} did not reach the module`);
    assert.equal(instances, made + 1, `a trap in ${entry} leaves the instance in use`);
    assert.deepEqual(recovering[entry](input), before, `${entry} after its trap gives another output`);
    assert.deepEqual(recovering.build(echoBuild), built, `a build after a trap in ${entry} gives another output`);
    trapTally.entries++;
  }
  // Hover and completion (v0.21, step 21c): a trap gives `{}`, and the new instance, which has not
  // kept the last build, answers `{}` until the next one.
  for (const [entry, input] of [['hover', {file: 'Echo.luc', line: 2, column: 17}], ['complete', {file: 'Echo.luc', text: echoes, line: 3, column: 16}]]) {
    recovering.build(echoBuild);
    const before = recovering[entry](input);
    assert.ok(Object.keys(before).length, `${entry} gives nothing after a build`);
    const made = instances;
    trapping = `lucid_${entry}`;
    assert.deepEqual(recovering[entry](input), {}, `a trap in ${entry} is not given as {}`);
    assert.equal(trapping, null, `${entry} did not reach the module`);
    assert.equal(instances, made + 1, `a trap in ${entry} leaves the instance in use`);
    assert.deepEqual(recovering[entry](input), {}, `${entry} answers in a new instance before its first build`);
    assert.deepEqual(recovering.build(echoBuild), built, `a build after a trap in ${entry} gives another output`);
    assert.deepEqual(recovering[entry](input), before, `${entry} after the next build gives another output`);
    trapTally.entries++;
  }
} finally {
  Object.defineProperty(WebAssembly.Instance.prototype, 'exports', exportsDescriptor);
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
  `${Object.keys(made).length} made here, and ${Object.keys(judged).length} made for Clarinet, compared below), the diagnostics of lucidc build, Clarinet apart, ${tally.diagnostics} in all, ` +
  `${tally.placed} errors of a manifest at their place in it · ` +
  `${tally.clarity} built, ${tally.contracts} contracts with the same Clarity (${tally.published} published in the repository) and the error catalogue of lucidc doc (${tally.errors} errors), ` +
  `${tally.refused} refused, ${tally.clarinet} refused by Clarinet only · build: lucid.json ${ms(buildTimes['lucid.json'])}, ` +
  `Esbee ${ms(buildTimes[join('corpus', 'esbee-bond-staker', 'lucid.json')])} · ${edits} edits of the manifests of lucidc new, their layout kept · ` +
  `${fetchedCases} dependencies asked of a node on disk as lucidc deps add asks them: ${fetchedTally.added} added (${fetchedTally.contracts} contracts fetched), ` +
  `the same files, lucid.json and lines, and ${fetchedTally.refused} refusals with the same message`);
console.log(`wasm: with Clarinet, ${fed.projects} projects given the report of clarinet check (${fed.judged} that only Clarinet judges, ${fed.annotated} with the report of their annotated copies): ` +
  `every diagnostic of lucidc build, ${fed.lints} lints of Clarinet relayed at their Lucid source, ${fed.idle} @allow of a lint that silences nothing, ${fed.errors} errors of Clarinet at their place; ` +
  `${fed.validated} validated`);
console.log(`wasm: the run panel, ${valueCases.length} Lucid literals of every type converted by value as lucidc compiles them in a constant that Clarinet validates, written back in Lucid to the same Clarity, read back from it, and given back by the VM as an argument of their type; ` +
  `${refusedValues.length} literals refused with the native message at its range, one with a character that only Clarinet refuses natively, 4 expressions refused, ${unfit.length} Clarity values that do not fit refused (${unfitRefused} by the VM too) · ` +
  `${functionTally.projects} projects deployed in a simnet as the page deploys them: ${functionTally.functions} functions of ${functionTally.contracts} contracts and dependencies with the names, access, parameters and types deployed (${functionTally.unknown} results left unknown)`);
const formatTime = file => `${basename(file)} (${formatTimes[file].bytes.toLocaleString('en')} bytes) ${ms(formatTimes[file].median)}, the first ${ms(formatTimes[file].first)}`;
const formatKinds = prefix => [...toFormat.keys()].filter(f => f.startsWith(prefix)).length;
console.log(`wasm: format, ${toFormat.size} sources (${repository.length} .luc of the repository, the same unindented, ${formatKinds('cut/')} examples cut, ${formatKinds('docs-')} Lucid files of the programs of the documentation, ` +
  `${unformattedBlocks.length} unformatted blocks of docs/formatting.md): ${formatTally.formatted} formatted as lucidc fmt formats them, byte for byte (${formatTally.changed} changed), ` +
  `${formatTally.refused} refused with the same ${formatTally.diagnostics} diagnostics · format: ${formatTime('examples/Collectible.luc')}; ${formatTime('corpus/esbee-bond-staker/BondStaker.luc')} (median of 21)`);
console.log(`wasm: the import, ${importCasesTally.runs} imports of the ${caseFiles.length} cases of tests/import (with their interfaces and without) and ${importTally.runs - importCasesTally.runs} of a node on disk (${importTally.fetched} contracts given as fetched), by lucidc import and by the module: ` +
  `${importTally.written} projects written, the same ${importTally.files} files byte for byte and the same report (${importTally.notes} notes), ${importTally.refused} refusals with the same diagnostics · ` +
  `import: median ${importSorted[importSorted.length >> 1].toFixed(1)} ms, max ${importSorted.at(-1).toFixed(1)} ms`);
console.log(`wasm: made yours, ${ownTally.runs} runs of lucidc own and of the module: ${ownTally.made} made yours, the same files after and the same report, ${ownTally.refused} refused with the same diagnostics`);
console.log(`wasm: into a project, ${intoTally.runs} conversions by lucidc import --into and by the module: ${intoTally.converted} converted, the same files after (${intoTally.files} written or removed) and the same report, ${intoTally.refused} refused with the same diagnostics`);
console.log(`wasm: hover and completion, ${hoverTally.projects} projects (the examples, Esbee and the functions of a module), ${hoverTally.files} files open in lucidc lsp: at ${hoverTally.names} names, the same ${hoverTally.hovers} hovers, Markdown and range, and none elsewhere; ` +
  `at those names and after each \`.\`, the same ${hoverTally.completions} completions (${hoverTally.items} items) · ` +
  `hover: median ${ms(hoverSorted[hoverSorted.length >> 1])}, max ${ms(hoverSorted.at(-1))}; complete: median ${ms(completeSorted[completeSorted.length >> 1])}, max ${ms(completeSorted.at(-1))}`);
console.log(`wasm: the documentation, given to the module from lucidc docs export (${docsTally.bytes} bytes, ${docsTally.gzip} gzip): ${docsTally.queries} searches of the evaluation (every query in the default scope, those written by hand in all), the same JSON as lucidc docs search and the same first five sections (${docsTally.top5}); ${docsTally.reads} reads, the same JSON as lucidc docs read`);
console.log(`wasm: the tools of an agent, ${toolsTally.calls} calls of the 6 that run in the module, the same result or error as lucidc mcp without Clarinet (${toolsTally.refusals} errors); the same names, descriptions and schemas, ${toolsTally.bytes} bytes; the hover of the last build kept`);
console.log(`wasm: a trap in each of the ${trapTally.entries} entries, in the instance: given as the entry gives its failures (linter and tools thrown, {} for hover and complete), the instance replaced by a new one of the module compiled once (${instances} instances), then the same call and a build as before it, hover and complete after the build`);
if (checks) {
  const sorted = [...checks.times].sort((a, b) => a - b);
  console.log(`wasm: Clarinet's check for the playground, ${checks.bytes} bytes, ${checks.gzip} gzip, instantiation ${ms(checks.instantiated)}, its session prepared in ${ms(checks.prepared)} · ${checks.projects} projects checked as the page checks them: ` +
    `the report of clarinet check for ${checks.contracts} contracts and dependencies (${checks.diagnostics} diagnostics), and, given to the module, the diagnostics of lucidc build · ` +
    `check: first ${ms(checks.times[0])}, median ${ms(sorted[Math.floor(sorted.length / 2)])}, max ${ms(sorted.at(-1))}`);
} else {
  console.log(`wasm: Clarinet's check for the playground is not built (${clarinetPkg}): wasm/clarinet/build.sh builds it`);
}
